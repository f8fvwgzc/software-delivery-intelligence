//! The files that wire a repository to its pipeline: the build and deploy workflows, manifests, a
//! Jenkinsfile, only for the deployers in use. They are made when somebody asks for them, read here,
//! and taken as a pull request or into a folder.

mod plan;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{DeliveryArtifacts, Execution, Project, Role, SecretInfo};
use sdi_ui::parts::{
    CodeView, Confirm, ListRow, Off as _, Shape, Status, Tag, Tone, button, close_dialog, confirm, dialog_body, empty,
    language_of, mono, note, open_dialog, primary, region, section,
};
use sdi_ui::refusal::Refusal;
use sdi_ui::secret::secrets;
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Query, Route, Work, Working, can, go, icons, needs, toast, touch, words};

use crate::fetch;
use crate::sheet::nothing;
use plan::Place;

/// As high as a dialog can be in the smallest window.
const HEIGHT: f32 = 400.;

pub fn open(project: &SharedString, window: &mut Window, cx: &mut App) {
    let project = project.clone();
    let view = cx.new(|cx| Setup::new(project, window, cx));
    open_dialog("Setup files", dp(860.), view, window, cx);
}

struct Setup {
    project: SharedString,
    files: Entity<Query<DeliveryArtifacts>>,
    projects: Entity<Query<Vec<Project>>>,
    /// Only an admin may read which secrets there are.
    secrets: Option<Entity<Query<Vec<SecretInfo>>>>,
    chosen: usize,
    code: Option<Entity<CodeView>>,
    writing: bool,
    /// Why the last step did not work: said here, since the dialog lies over a toast.
    refused: Option<SharedString>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Setup {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Setup {
    fn new(project: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let files = Query::new(fetch::artifacts(&project), cx);
        let projects = Query::new(fetch::projects(), cx);
        let secrets = can(Role::Admin, cx).then(|| Query::new(secrets(cx), cx));
        let mut subscriptions = vec![
            cx.observe_in(&files, window, |this, _, window, cx| this.show(this.chosen, window, cx)),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        subscriptions.extend(secrets.as_ref().map(|s| cx.observe(s, |_, _, cx| cx.notify())));
        let mut setup = Self {
            project,
            files,
            projects,
            secrets,
            chosen: 0,
            code: None,
            writing: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        setup.show(0, window, cx);
        setup
    }

    /// Shows one of the files.
    fn show(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = ix;
        let files = self.files.read(cx).value().cloned();
        if let Some(file) = files.as_ref().and_then(|files| files.artifacts.get(ix)) {
            let (text, language) = (SharedString::from(file.content.clone()), language_of(&file.path));
            match &self.code {
                Some(code) => code.update(cx, |code, cx| code.show(text, language, window, cx)),
                None => self.code = Some(CodeView::new(text, language, window, cx)),
            }
        }
        cx.notify();
    }

    fn open_pull_request(&mut self, project: &Project, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.read(cx).value().cloned() else {
            return;
        };
        let plan = plan::pull_request(project, &files);
        self.refused = None;
        self.act_or(
            "pull-request",
            move |api| api.create_execution(&plan),
            |_, execution: Execution, window, cx| {
                touch([Family::Executions], cx);
                close_dialog(window, cx);
                toast::ok("Start this execution to open the pull request", window, cx);
                go(Route::execution(execution.id), cx);
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[]).message),
            window,
            cx,
        );
    }

    fn save_to_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.read(cx).value().cloned() else {
            return;
        };
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Save here".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(folders))) = asked.await else { return };
            let Some(folder) = folders.into_iter().next() else {
                return;
            };
            this.update_in(cx, |this, window, cx| match plan::places(&folder, &files.artifacts) {
                Ok(places) => this.write_or_ask(places, window, cx),
                Err(why) => {
                    this.refused = Some(why.into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Never replaces a file without a word.
    fn write_or_ask(&mut self, places: Vec<Place>, window: &mut Window, cx: &mut Context<Self>) {
        let there = places.iter().filter(|(path, _)| path.exists()).count();
        if there == 0 {
            return self.write(places, window, cx);
        }
        let ask = Confirm::new(
            format!("Replace {}?", words::counted(there as i64, "file")),
            "The folder has files of the same names. What is in them now is lost.",
            "Replace",
        );
        let view = cx.weak_entity();
        confirm(
            ask.danger(),
            move |window, cx| {
                view.update(cx, |view, cx| view.write(places.clone(), window, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn write(&mut self, places: Vec<Place>, window: &mut Window, cx: &mut Context<Self>) {
        (self.writing, self.refused) = (true, None);
        cx.notify();
        let written = cx.background_spawn(async move { plan::write(&places) });
        cx.spawn_in(window, async move |this, cx| {
            let written = written.await;
            this.update_in(cx, |this, window, cx| {
                this.writing = false;
                cx.notify();
                match written {
                    Ok(count) => toast::ok(format!("{} saved", words::counted(count as i64, "file")), window, cx),
                    Err(error) => this.refused = Some(format!("Not all files were saved: {error}").into()),
                }
            })
            .ok();
        })
        .detach();
    }

    fn secret_rows(&self, names: &[String], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let known = self.secrets.as_ref().and_then(|s| s.read(cx).value().cloned());
        names
            .iter()
            .map(|name| {
                let state = known.as_ref().map(|known| {
                    if known.iter().any(|s| s.name == *name) {
                        Status::new("Stored", Tone::Good)
                    } else {
                        Status::new("Missing", Tone::Warn)
                    }
                });
                h_flex()
                    .w_full()
                    .h(dp(24.))
                    .px(theme::SM)
                    .gap(theme::SM)
                    .child(mono(name.clone(), cx).flex_1().min_w_0().truncate())
                    .children(state)
                    .into_any_element()
            })
            .collect()
    }

    /// The files, and under them what has to be done by hand.
    fn side(&self, files: &DeliveryArtifacts, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let rows = files.artifacts.iter().enumerate().map(|(ix, file)| {
            let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
            let mut row = ListRow::new(("file", ix), name.to_owned())
                .first(ix == 0)
                .selected(ix == self.chosen)
                .on_click(cx.listener(move |this, _, window, cx| this.show(ix, window, cx)));
            if file.replaces_existing {
                let words = "The repository has a file of this name already; this one takes its place.";
                row = row.trail(Tag::new("replaces").tip(words));
            }
            if !folder.is_empty() {
                row = row.detail(folder.to_owned());
            }
            row
        });
        let list = ListRow::list(rows.collect::<Vec<_>>());
        let secrets = self.secret_rows(&files.required_secrets, cx);
        let part =
            |title: &'static str, cx: &Context<Self>| v_flex().w_full().gap(theme::XS).child(section(title, None, cx));
        v_flex()
            .id("setup-side")
            .flex_none()
            // The rows stand out by their padding, so that their words start under the title.
            .ml(dp(-8.))
            .w(dp(278.))
            .h_full()
            .gap(theme::LG)
            .overflow_y_scroll()
            .child(list)
            .when(!files.notes.is_empty(), |s| {
                let notes = files.notes.iter().map(|text| nothing(text.clone(), cx));
                s.child(part("Before they work", cx).gap(theme::SM).children(notes))
            })
            .when(!secrets.is_empty(), |s| {
                s.child(
                    part("Secrets they use", cx).children(secrets).child(
                        div()
                            .px(theme::SM)
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child("An admin stores them in the settings, under Secrets."),
                    ),
                )
            })
            .into_any_element()
    }

    fn body(&self, files: &DeliveryArtifacts, cx: &mut Context<Self>) -> AnyElement {
        if files.artifacts.is_empty() {
            let text = "Files are made for the deployers a project uses. Add an environment first.";
            return empty(icons::file(), "Nothing to make yet", text, None, cx);
        }
        let p = palette(cx);
        let purpose = files.artifacts.get(self.chosen).map(|f| f.purpose.clone());
        h_flex()
            .w_full()
            .h(dp(HEIGHT))
            .items_stretch()
            .gap(theme::LG)
            .child(self.side(files, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(theme::SM)
                    .child(div().text_color(p.dim).children(purpose))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .rounded(theme::RADIUS_ROW)
                            .border_1()
                            .border_color(p.hairline)
                            .overflow_hidden()
                            .children(self.code.clone()),
                    ),
            )
            .into_any_element()
    }
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let known = self.files.read(cx).value();
        let has_files = known.is_some_and(|files| !files.artifacts.is_empty());
        let content = region(&self.files, Shape::Block(dp(HEIGHT)), cx, |files, cx| {
            self.body(files, cx)
        });
        let refused = self.refused.clone().map(|why| note(Tone::Bad, why, None, cx));
        let content = v_flex().w_full().gap(theme::MD).children(refused).child(content);
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let project = projects.iter().find(|p| p.id == self.project.as_ref()).cloned();
        let off = needs(Role::Approver, cx).or_else(|| {
            let why = || "The project did not load, so its repository is not known.".into();
            project.is_none().then(why)
        });
        let mut buttons = vec![
            button("close", "Close")
                .ghost()
                .on_click(|_, window, cx| close_dialog(window, cx))
                .into_any_element(),
        ];
        if has_files {
            buttons.push(
                button("save-files", "Save to a folder")
                    .loading(self.writing)
                    .on_click(cx.listener(|this, _, window, cx| this.save_to_folder(window, cx)))
                    .into_any_element(),
            );
            buttons.push(
                primary("pull-request", "Open a pull request")
                    .loading(self.work.is("pull-request"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(project) = &project {
                            this.open_pull_request(project, window, cx);
                        }
                    }))
                    .off(off),
            );
        }
        dialog_body(content, buttons)
    }
}
