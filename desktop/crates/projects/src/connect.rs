//! Connect a repository: pick one that GitHub lets SDI see, or type its name.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{h_flex, v_flex};
use sdi_client::ListReposQuery;
use sdi_client::models::{ConnectProjectRequest, GithubAccount, GithubRepo, Project, Role, Workspace, WorkspaceKind};
use sdi_ui::parts::{
    Avatar, Frame, ListRow, Off as _, Page, Shape, Tag, Tone, Width, button, cell, empty, ghost, icon_button,
    more_rows, note, open_url, placeholder, primary, region, region_of, search_box, skeleton,
};
use sdi_ui::theme;
use sdi_ui::{Family, Fetch, ProjectTab, Query, Work, Working, app, go, icons, needs, toast, touch, words};

use crate::project::{self, Projects};

/// Rows before "Show more".
const SHOWN: usize = 40;
const CONNECT: &str = "connect";

pub struct ConnectView {
    repos: Entity<Query<Vec<GithubRepo>>>,
    projects: Projects,
    /// Whose token it is. An organization has the app's installation instead.
    account: Option<Entity<Query<GithubAccount>>>,
    search: Entity<InputState>,
    shown: usize,
    /// The repository that is being connected.
    connecting: SharedString,
    refused: Option<SharedString>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ConnectView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl ConnectView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let personal = workspace(cx).is_none_or(|w| w.kind != WorkspaceKind::Organization);
        // The server filters the same list by name, so one answer serves everything that is typed.
        let repos = Query::new(
            Fetch::new("github/repos", |api| api.list_repos(&ListReposQuery::default())),
            cx,
        );
        let projects = project::all(cx);
        let account = personal.then(|| Query::new(Fetch::new("github/account", |api| api.get_account()), cx));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find, or type owner/name"));
        search.update(cx, |input, cx| input.focus(window, cx));
        let mut subscriptions = vec![
            cx.observe(&repos, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&app(cx), |_, _, cx| cx.notify()),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    (this.shown, this.refused) = (SHOWN, None);
                    cx.notify();
                }
            }),
        ];
        if let Some(account) = &account {
            subscriptions.push(cx.observe(account, |_, _, cx| cx.notify()));
        }
        Self {
            repos,
            projects,
            account,
            search,
            shown: SHOWN,
            connecting: SharedString::default(),
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn connect(&mut self, repo: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        (self.connecting, self.refused) = (repo.clone(), None);
        let body = ConnectProjectRequest {
            repo_full_name: repo.to_string(),
        };
        self.act_or(
            CONNECT,
            move |api| api.connect_project(&body),
            |_, project: Project, window, cx| {
                toast::ok(
                    format!("{} is connected. Its first scan starts now.", project.repo_full_name),
                    window,
                    cx,
                );
                touch([Family::Projects], cx);
                go(ProjectTab::Understanding.of(project.id), cx);
            },
            move |this, error, _, _| this.refused = Some(format!("{repo} was not connected. {error}").into()),
            window,
            cx,
        );
    }

    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.act(
            "install",
            |api| api.install_url(),
            |_, answer, _, cx| cx.open_url(&answer.url),
            window,
            cx,
        );
    }

    /// GitHub tells nobody that repositories were picked, so there is a way to ask it again.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        // The installation of the app is a part of the workspace.
        app(cx).update(cx, |state, cx| state.reload_me(cx));
        self.repos.update(cx, |repos, cx| repos.refetch(cx));
        if let Some(account) = &self.account {
            account.update(cx, |account, cx| account.refetch(cx));
        }
    }

    fn look_again_button(&self, cx: &mut Context<Self>) -> AnyElement {
        button("again", "Look again")
            .loading(self.repos.read(cx).is_loading())
            .on_click(cx.listener(|this, _, _, cx| this.look_again(cx)))
            .into_any_element()
    }

    fn connect_button(&self, repo: &str, archived: bool, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.work.is(CONNECT);
        let this_one = busy && self.connecting == repo;
        let off = needs(Role::Member, cx)
            .or_else(|| archived.then(|| "Archived repositories cannot be connected".into()))
            .or_else(|| (busy && !this_one).then(|| "Another repository is being connected".into()));
        let name = SharedString::from(repo.to_owned());
        button(SharedString::from(format!("connect-{repo}")), "Connect")
            .loading(this_one)
            .on_click(cx.listener(move |this, _, window, cx| this.connect(name.clone(), window, cx)))
            .off(off)
    }

    fn row(&self, repo: &GithubRepo, project: Option<String>, cx: &mut Context<Self>) -> ListRow {
        let title = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(div().min_w_0().truncate().child(repo.full_name.clone()))
            .when(!repo.is_private, |s| s.child(Tag::new("Public")))
            .when(repo.fork, |s| s.child(Tag::new("Fork")))
            .when(repo.archived, |s| s.child(Tag::new("Archived")));
        let mut row = ListRow::with(SharedString::from(format!("repo-{}", repo.full_name)), title);
        if !repo.language.is_empty() {
            row = row.meta(repo.language.clone());
        }
        if let Some(at) = repo.pushed_at {
            row = row.meta(h_flex().gap(theme::XS).child("pushed").child(cell::ago(at, cx)));
        }
        if !repo.description.is_empty() {
            row = row.detail(repo.description.clone());
        }
        match project {
            Some(id) => {
                let route = ProjectTab::Understanding.of(id);
                let to = route.clone();
                let open = ghost(SharedString::from(format!("open-{}", repo.full_name)), "Open")
                    .on_click(move |_, _, cx| go(to.clone(), cx));
                row.trail(open).to(route)
            }
            None => row.trail(self.connect_button(&repo.full_name, repo.archived, cx)),
        }
    }

    fn list(&self, repos: &[GithubRepo], cx: &mut Context<Self>) -> AnyElement {
        let typed = self.search.read(cx).value();
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let found = found(repos, &projects, &typed);
        let by_name = repo_name(&typed).filter(|name| !repos.iter().any(|r| r.full_name.eq_ignore_ascii_case(name)));
        if found.is_empty() && by_name.is_none() {
            let text = "Type the whole name, such as acme/web, for a repository that is not in the list.";
            return empty(icons::search(), "No repository matches", text, None, cx);
        }
        let mut rows: Vec<ListRow> = Vec::new();
        if let Some(name) = by_name {
            rows.push(
                ListRow::new("by-name", name.clone())
                    .detail("Not in the list. GitHub is asked for it by this name.")
                    .trail(self.connect_button(&name, false, cx)),
            );
        }
        let hidden = found.len().saturating_sub(self.shown);
        rows.extend(
            found
                .into_iter()
                .take(self.shown)
                .map(|(repo, project)| self.row(repo, project, cx)),
        );
        let more = (hidden > 0).then(|| {
            let show = cx.listener(|this, _, _, cx| {
                this.shown = usize::MAX;
                cx.notify();
            });
            more_rows("more-repos", format!("Show {hidden} more"), show, cx)
        });
        v_flex()
            .w_full()
            .child(ListRow::list(rows))
            .children(more)
            .into_any_element()
    }

    /// Why there is no list at all, when the way to GitHub is missing.
    fn no_way(&self, workspace: Option<&Workspace>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(account) = &self.account {
            let account = account.read(cx).value()?;
            if account.token_configured {
                return None;
            }
            let text = "The knowledge service has no GitHub token. Set GITHUB_TOKEN to one with the repo scope and \
                        start the service again. scripts/dev.sh does it when the GitHub CLI is signed in.";
            let again = self.look_again_button(cx);
            return Some(empty(
                icons::secrets(),
                "GitHub is not connected",
                text,
                Some(again),
                cx,
            ));
        }
        if workspace.is_none_or(|w| w.installation_id.is_some()) {
            return None;
        }
        let install = primary("install", "Install on GitHub")
            .loading(self.work.is("install"))
            .on_click(cx.listener(|this, _, window, cx| this.install(window, cx)));
        // The installation is made in the browser: this window learns of it when it asks.
        let actions = h_flex()
            .gap(theme::SM)
            .child(install)
            .child(self.look_again_button(cx))
            .into_any_element();
        let text = "SDI sees the repositories of an organization through its GitHub App. An owner of the organization \
                    installs it and picks the repositories.";
        let title = "The GitHub App is not installed";
        Some(empty(icons::connect(), title, text, Some(actions), cx))
    }

    /// Through whom GitHub is asked, and what that lets SDI see.
    fn access(&self, workspace: Option<&Workspace>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(account) = &self.account {
            let Some(account) = account.read(cx).value().filter(|a| a.token_configured) else {
                return Vec::new();
            };
            let who = h_flex()
                .gap(theme::ICON_GAP)
                .child(Avatar::new(account.login.clone()).size(theme::LG))
                .child(account.login.clone());
            let sees = format!(
                "{} private and {} public repositories",
                words::number(account.private_repos),
                words::number(account.public_repos)
            );
            return vec![
                who.into_any_element(),
                div().child(sees).into_any_element(),
                open_url(account.html_url.clone(), "Profile", cx),
            ];
        }
        let Some((workspace, installation)) = workspace.and_then(|w| Some((w, w.installation_id?))) else {
            return Vec::new();
        };
        let sees = match workspace.repository_selection.as_deref() {
            Some("all") => "SDI may see every repository of the organization",
            _ => "SDI may see the repositories picked on GitHub",
        };
        let who = h_flex()
            .gap(theme::ICON_GAP)
            .child(Avatar::new(workspace.name.clone()).size(theme::LG).square())
            .child(workspace.name.clone());
        vec![
            who.into_any_element(),
            div().child(sees).into_any_element(),
            open_url(installation_url(workspace, installation), "Change on GitHub", cx),
        ]
    }

    /// What the token cannot do, when GitHub says so.
    fn token_trouble(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let account = self.account.as_ref()?.read(cx).value()?;
        if let Some(error) = &account.error {
            let words = format!("GitHub refused the token: {error}");
            return Some(note(Tone::Bad, words, None, cx));
        }
        let narrow = !account.scopes.is_empty() && !account.scopes.iter().any(|scope| scope == "repo");
        narrow.then(|| {
            let words = "The token has no repo scope, so private repositories are missing here.";
            note(Tone::Warn, words, None, cx)
        })
    }
}

fn workspace(cx: &gpui::App) -> Option<Workspace> {
    app(cx).read(cx).workspace().cloned()
}

/// GitHub's page of an installation, where its repositories are picked.
fn installation_url(workspace: &Workspace, installation: i64) -> String {
    let host = match workspace.github_host.as_str() {
        "" => "github.com",
        host => host,
    };
    format!(
        "https://{host}/organizations/{}/settings/installations/{installation}",
        workspace.slug
    )
}

/// `owner/name` out of what was typed or pasted: the name itself, or the address of the repository.
fn repo_name(typed: &str) -> Option<String> {
    let text = typed.trim().trim_end_matches('/');
    let path = match text.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => text
            .split_once("git@")
            .and_then(|(_, rest)| Some(rest.split_once(':')?.1))
            .unwrap_or(text),
    };
    let mut parts = path.trim_end_matches(".git").split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name) && parts.next().is_none()).then(|| format!("{owner}/{name}"))
}

/// The repositories that match, each with its project when it has one. Those that can still be
/// connected come first; otherwise GitHub's order stays, the last pushed on top.
fn found<'a>(repos: &'a [GithubRepo], projects: &[Project], typed: &str) -> Vec<(&'a GithubRepo, Option<String>)> {
    let typed = repo_name(typed)
        .unwrap_or_else(|| typed.trim().to_owned())
        .to_lowercase();
    let mut found: Vec<_> = repos
        .iter()
        .filter(|repo| repo.full_name.to_lowercase().contains(&typed))
        .map(|repo| {
            let project = projects
                .iter()
                .find(|p| p.repo_full_name.eq_ignore_ascii_case(&repo.full_name))
                .map(|p| p.id.clone())
                .or_else(|| repo.project_id.clone().filter(|id| !id.is_empty()));
            (repo, project)
        })
        .collect();
    found.sort_by_key(|(_, project)| project.is_some());
    found
}

impl Render for ConnectView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = workspace(cx);
        let page = Page::new("Connect a repository").width(Width::Reading);
        if let Some(account) = &self.account
            && account.read(cx).value().is_none()
        {
            let account = account.clone();
            let waiting = region(&account, Shape::Rows(8), cx, |_, _| skeleton(Shape::Rows(8)));
            return page.child(Frame::new("Repositories").flush().child(waiting));
        }
        if let Some(why) = self.no_way(workspace.as_ref(), cx) {
            return page.fill().child(placeholder(why));
        }
        let list = region_of(
            &self.repos,
            8,
            |cx| {
                let text = match self.account {
                    Some(_) => "Sign in with an account that owns or works on repositories.",
                    None => "Pick repositories for the SDI app on GitHub, then look again.",
                };
                let again = self.look_again_button(cx);
                empty(icons::projects(), "SDI can see no repository", text, Some(again), cx)
            },
            cx,
            |repos, cx| self.list(repos, cx),
        );
        let count = self.repos.read(cx).value().map(|r| r.len() as i64);
        let mut frame = Frame::new("Repositories").flush();
        if let Some(count) = count.filter(|n| *n > 0) {
            frame = frame.count(count).action(
                h_flex().gap(theme::SM).child(search_box(&self.search, cx)).child(
                    icon_button("again", icons::refresh(), "Look again on GitHub")
                        .loading(self.repos.read(cx).is_loading())
                        .on_click(cx.listener(|this, _, _, cx| this.look_again(cx))),
                ),
            );
        }
        let refused = self.refused.clone().map(|why| note(Tone::Bad, why, None, cx));
        page.facts(self.access(workspace.as_ref(), cx))
            .children(self.token_trouble(cx))
            .children(refused)
            .child(frame.child(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_read_from_what_people_paste() {
        for typed in [
            "acme/web",
            " acme/web/ ",
            "https://github.com/acme/web",
            "https://ghe.acme.com/acme/web.git",
            "git@github.com:acme/web.git",
        ] {
            assert_eq!(repo_name(typed).as_deref(), Some("acme/web"), "{typed}");
        }
        for typed in [
            "",
            "web",
            "acme/",
            "acme/web/issues",
            "a b/c",
            "https://github.com/acme",
        ] {
            assert_eq!(repo_name(typed), None, "{typed}");
        }
    }

    #[test]
    fn those_that_can_be_connected_come_first() {
        let repo = |name: &str| GithubRepo {
            full_name: format!("acme/{name}"),
            ..Default::default()
        };
        let repos = [repo("web"), repo("checkout"), repo("ledger")];
        let projects = [Project {
            id: "p1".into(),
            repo_full_name: "Acme/web".into(),
            ..Default::default()
        }];
        let names = |typed: &str| -> Vec<(String, bool)> {
            found(&repos, &projects, typed)
                .into_iter()
                .map(|(r, p)| (r.full_name.clone(), p.is_some()))
                .collect()
        };
        assert_eq!(
            names(""),
            [
                ("acme/checkout".into(), false),
                ("acme/ledger".into(), false),
                ("acme/web".into(), true)
            ]
        );
        assert_eq!(names("https://github.com/acme/web"), [("acme/web".into(), true)]);
    }

    #[test]
    fn the_installation_is_on_the_host_of_the_workspace() {
        let mut workspace = Workspace {
            slug: "acme".into(),
            ..Default::default()
        };
        assert_eq!(
            installation_url(&workspace, 42),
            "https://github.com/organizations/acme/settings/installations/42"
        );
        workspace.github_host = "ghe.acme.com".into();
        assert!(installation_url(&workspace, 42).starts_with("https://ghe.acme.com/"));
    }
}
