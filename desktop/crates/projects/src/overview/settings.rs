//! What SDI may do with the project, what the repository's own `.sdi.yml` says, and the way out.

use gpui::{
    AnyElement, App, ClipboardItem, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Project, ProjectConfig, ProjectMode, Role, SetProjectModeRequest};
use sdi_ui::parts::{
    Confirm, Facts, Frame, Off as _, Shape, Tone, button, code_block, confirm, ghost, link, note, region, switch_row,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Route, Working as _, go_instead, icons, needs, toast, touch, words};

use super::OverviewView;
use crate::project;

/// The smallest useful file (CONTRACT.md §12), for a repository that has none.
const EXAMPLE: &str = r#"version: 1
deploy:
  target: kubernetes          # vm | azure | aws | gcp | kubernetes | fly | render | none
  environments: [staging, production]
  region: westeurope
budget:
  monthly_usd: 20
test:
  command: "cargo test"
  health_path: "/health"
  port: 8080
scan:
  exclude: ["docs/legacy/**", "vendor/**"]
"#;

impl OverviewView {
    pub(super) fn settings(&self, project: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut frames = vec![self.mode(project, cx)];
        if project.last_scanned_at.is_some() {
            frames.push(self.config_frame(project, cx));
        }
        frames.push(self.delete(project, cx));
        frames
    }

    fn mode(&self, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let why = needs(Role::Member, cx);
        let what = "On (execute mode), a plan that somebody accepted can run against this project; every step still \
                    passes permissions, policies and approvals. Off (observe mode), SDI only reads and proposes.";
        let text = match &why {
            Some(why) => format!("{what} {why} to change this."),
            None => what.into(),
        };
        let view = cx.entity();
        let name = project::name(project);
        let ask = move |on: bool, window: &mut Window, cx: &mut App| {
            if !on {
                // The safe way needs no question.
                return view.update(cx, |this, cx| this.set_mode(ProjectMode::Observe, window, cx));
            }
            let view = view.clone();
            let question = Confirm::new(
                format!("Let plans run against {name}?"),
                "Accepted plans can then change this project. Every step still passes permissions, policies and \
                 approvals, and you can switch it off at any time.",
                "Let plans run",
            );
            confirm(
                question,
                move |window, cx| view.update(cx, |this, cx| this.set_mode(ProjectMode::Execute, window, cx)),
                window,
                cx,
            );
        };
        let off = why.is_some() || self.work.is("mode");
        let on = project::may_act(project);
        Frame::new("What SDI may do")
            .flush()
            .child(switch_row("mode", "Run accepted plans", text, on, off, ask, cx))
            .into_any_element()
    }

    fn set_mode(&mut self, mode: ProjectMode, window: &mut Window, cx: &mut Context<Self>) {
        let (id, body) = (self.id.clone(), SetProjectModeRequest { mode });
        self.act(
            "mode",
            move |api| api.set_project_mode(&id, &body),
            |_, project, window, cx| {
                let done = if project::may_act(&project) {
                    "Accepted plans can run now"
                } else {
                    "SDI only reads and proposes now"
                };
                toast::ok(done, window, cx);
                touch([Family::Projects], cx);
            },
            window,
            cx,
        );
    }

    fn config_frame(&self, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let frame = Frame::new("Declared in .sdi.yml");
        let Some(query) = self.config.query() else {
            return frame.into_any_element();
        };
        let present = self.config.value(cx).is_some_and(|config| config.present);
        let content = region(query, Shape::Text(4), cx, |config, cx| {
            if config.present {
                declared(config, project, cx)
            } else {
                self.no_config(cx)
            }
        });
        let frame = if present {
            frame.hint("These answer the questions they are about and count for every proposal")
        } else {
            frame
        };
        frame.child(content).into_any_element()
    }

    /// Why such a file is worth it, and one to start from.
    fn no_config(&self, cx: &mut Context<Self>) -> AnyElement {
        let key = "config-example";
        let open = self.open.contains(key);
        let show = ghost("example", if open { "Hide the example" } else { "Show an example" })
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(key, cx)));
        let copy = button("copy-example", "Copy")
            .icon(icons::copy())
            .on_click(|_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(EXAMPLE.into()));
                toast::ok("Copied", window, cx);
            });
        let text = "The repository has no .sdi.yml. What it declares answers questions by itself, and its budget and \
                    test command count for every proposal.";
        let head = h_flex()
            .w_full()
            .items_start()
            .gap(theme::LG)
            .child(div().flex_1().min_w_0().child(text))
            .child(show);
        let example = open.then(|| {
            v_flex()
                .w_full()
                .items_start()
                .gap(theme::SM)
                .child(code_block("example-yml", EXAMPLE, "yaml", cx))
                .child(copy)
        });
        v_flex()
            .w_full()
            .gap(theme::MD)
            .child(head)
            .children(example)
            .into_any_element()
    }

    fn delete(&self, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let (name, repo) = (project::name(project), project.repo_full_name.clone());
        let ask = cx.listener(move |_, _, window, cx| {
            let view = cx.entity();
            let question = Confirm::new(
                format!("Delete {name}?"),
                format!(
                    "Its facts, map, questions, proposals and execution history are deleted for good. The repository \
                     {repo} on GitHub is not touched."
                ),
                "Delete project",
            );
            confirm(
                question.danger(),
                move |window, cx| view.update(cx, |this, cx| this.delete_now(window, cx)),
                window,
                cx,
            );
        });
        let delete = button("delete", "Delete…")
            .loading(self.work.is("delete"))
            .on_click(ask)
            .off(needs(Role::Member, cx));
        let words = v_flex()
            .flex_1()
            .min_w_0()
            .gap(theme::XS)
            .child(div().font_weight(FontWeight::MEDIUM).child("Delete the project"))
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .child("Everything SDI knows of it is lost. The repository on GitHub is not touched."),
            );
        let row = h_flex()
            .w_full()
            .px(theme::SM)
            .py(theme::SM)
            .gap(theme::LG)
            .border_t_1()
            .border_color(p.hairline)
            .child(words)
            .child(delete);
        Frame::new("").flush().child(row).into_any_element()
    }

    fn delete_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id.clone();
        self.act(
            "delete",
            move |api| api.delete_project(&id),
            |_, (), window, cx| {
                toast::ok("The project is deleted", window, cx);
                touch([Family::Projects], cx);
                go_instead(Route::Projects, cx);
            },
            window,
            cx,
        );
    }
}

fn declared(config: &ProjectConfig, project: &Project, cx: &App) -> AnyElement {
    let dim = palette(cx).dim;
    let mut facts = Facts::new();
    for (name, value) in entries(config) {
        let value = match value {
            Some(value) => div().child(value),
            None => div().text_color(dim).child("Not set"),
        };
        facts = facts.fact(name, value);
    }
    if let Some(path) = config.path.clone().filter(|path| !path.is_empty()) {
        facts = facts.fact("File", link(Route::code(project.id.clone(), path.clone()), path, cx));
    }
    let wrong = (!config.errors.is_empty()).then(|| {
        let words = format!(
            "The file is ignored until this is put right: {}",
            config.errors.join("; ")
        );
        note(Tone::Warn, words, None, cx)
    });
    v_flex()
        .w_full()
        .gap(theme::MD)
        .children(wrong)
        .child(facts)
        .into_any_element()
}

/// What the file can say, in its order; `None` for what it leaves open.
fn entries(config: &ProjectConfig) -> [(&'static str, Option<String>); 8] {
    let list = |words: &[String]| (!words.is_empty()).then(|| words.join(", "));
    let budget = config.budget_monthly_usd;
    [
        ("Deploys to", config.deploy_target.clone()),
        ("Environments", list(&config.environments)),
        ("Region", config.region.clone()),
        ("Budget", budget.map(|usd| format!("{} a month", words::dollars(usd)))),
        ("Test command", config.test_command.clone()),
        ("Health path", config.health_path.clone()),
        ("Port", config.port.map(|port| port.to_string())),
        ("Not scanned", list(&config.scan_exclude)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_file_leaves_open_is_none() {
        let config = ProjectConfig {
            environments: vec!["staging".into(), "production".into()],
            budget_monthly_usd: Some(40.),
            ..Default::default()
        };
        let entries = entries(&config);
        assert_eq!(entries[0], ("Deploys to", None));
        assert_eq!(entries[1].1.as_deref(), Some("staging, production"));
        assert_eq!(entries[3].1.as_deref(), Some("$40 a month"));
    }
}
