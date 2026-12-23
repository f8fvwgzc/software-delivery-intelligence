//! The sidebar. The workspace is on top, then the parts of the app and the projects, and the user
//! with the settings at the bottom. A project and the settings have a menu of their own, which takes
//! the place of the main one and has the way back over it.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{Icon, h_flex, v_flex};
use sdi_client::ListApprovalsQuery;
use sdi_client::models::{Approval, ApprovalStatus, Project, Role};
use sdi_ui::parts::{Avatar, icon_button, moves_window, window_buttons};
use sdi_ui::state::{AppState, Live};
use sdi_ui::theme::{self, Appearance, dp, palette};
use sdi_ui::{Family, Fetch, Menu, ProjectTab, Query, Route, app, can, go, icons, words};

use crate::{search, window};

pub struct Sidebar {
    state: Entity<AppState>,
    projects: Entity<Query<Vec<Project>>>,
    approvals: Entity<Query<Vec<Approval>>>,
    _subscriptions: Vec<Subscription>,
}

/// Every project of the workspace; the overview, the list and this menu share the answer.
pub fn all_projects(cx: &mut App) -> Entity<Query<Vec<Project>>> {
    Query::new(
        Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
        cx,
    )
}

/// What waits for somebody's decision.
fn pending_approvals(cx: &mut App) -> Entity<Query<Vec<Approval>>> {
    let query = ListApprovalsQuery {
        status: Some(ApprovalStatus::Pending),
        ..Default::default()
    };
    let fetch = Fetch::new("approvals/pending", move |api| api.list_approvals(&query)).on([Family::Approvals]);
    Query::new(fetch, cx)
}

/// `acme/web` is `web` in a menu.
pub fn short_name(project: &Project) -> SharedString {
    let name = if project.name.is_empty() {
        &project.repo_full_name
    } else {
        &project.name
    };
    name.rsplit('/').next().unwrap_or(name).to_owned().into()
}

fn tab_icon(tab: ProjectTab) -> Icon {
    match tab {
        ProjectTab::Understanding => icons::understanding(),
        ProjectTab::Architecture => icons::architecture(),
        ProjectTab::Code => icons::code(),
        ProjectTab::Dependencies => icons::dependencies(),
        ProjectTab::Diagrams => icons::diagrams(),
        ProjectTab::Documents => icons::documents(),
        ProjectTab::Delivery => icons::delivery_stats(),
        ProjectTab::Pipeline => icons::pipeline(),
        ProjectTab::Applications => icons::applications(),
        ProjectTab::Executions => icons::executions(),
        ProjectTab::Proposals => icons::proposals(),
        ProjectTab::PullRequests => icons::pull_request(),
        ProjectTab::Security => icons::security(),
    }
}

/// The icon of a page, here and in the search.
pub fn icon_of(route: &Route) -> Icon {
    match route {
        Route::Project { tab, .. } => tab_icon(*tab),
        Route::Code { .. } => icons::code(),
        Route::Diagram { .. } => icons::diagrams(),
        Route::Application { .. } => icons::applications(),
        Route::Overview => icons::home(),
        Route::Activity => icons::activity(),
        Route::System => icons::system(),
        Route::Projects => icons::projects(),
        Route::Connect => icons::connect(),
        Route::Proposals | Route::Proposal { .. } => icons::proposals(),
        Route::Executions | Route::Execution { .. } => icons::executions(),
        Route::Approvals => icons::approvals(),
        Route::Reviews { .. } | Route::Review { .. } => icons::reviews(),
        Route::Patterns => icons::knowledge(),
        Route::Decisions => icons::decisions(),
        Route::Search { .. } => icons::search(),
        Route::Settings => icons::settings(),
        Route::Members => icons::members(),
        Route::DataPrivacy => icons::privacy(),
        Route::Policies => icons::policies(),
        Route::Registries => icons::registries(),
        Route::Clusters => icons::clusters(),
        Route::Secrets => icons::secrets(),
        Route::Audit => icons::audit(),
        Route::Trust => icons::trust(),
    }
}

/// The menu of the settings, with a line between its groups. What the server refuses below an admin
/// is not offered either.
pub fn settings_menu(admin: bool) -> Vec<Vec<Route>> {
    let mut workspace = vec![Route::Settings, Route::Members, Route::DataPrivacy];
    let mut delivery = vec![Route::Policies, Route::Registries, Route::Clusters];
    if admin {
        workspace.push(Route::Audit);
        delivery.push(Route::Secrets);
    }
    vec![workspace, delivery, vec![Route::Trust]]
}

/// What is at the right of an entry.
#[derive(Clone, Copy)]
enum Count {
    None,
    Quiet(i64),
    /// It waits for the user.
    Calls(i64),
}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state = app(cx);
        let (projects, approvals) = (all_projects(cx), pending_approvals(cx));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&approvals, |_, _, cx| cx.notify()),
        ];
        Self {
            state,
            projects,
            approvals,
            _subscriptions: subscriptions,
        }
    }

    fn entry(&self, lead: AnyElement, label: SharedString, route: Route, count: Count, cx: &App) -> AnyElement {
        let p = palette(cx);
        let on = self.state.read(cx).route.menu_entry() == route;
        let number = |n: i64| {
            div()
                .flex_none()
                .text_size(theme::LABEL)
                .font_features(theme::tabular())
                .child(words::number(n))
        };
        h_flex()
            .id(SharedString::from(format!("to-{}", route.path())))
            .w_full()
            .flex_none()
            .h(dp(28.))
            .px(theme::SM)
            .gap(theme::SM)
            .rounded(theme::RADIUS_ROW)
            .cursor_pointer()
            .map(|s| {
                if on {
                    s.bg(p.selected)
                } else {
                    s.hover(move |s| s.bg(p.hover))
                }
            })
            .child(div().flex_none().text_color(if on { p.ink } else { p.dim }).child(lead))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .map(|s| match count {
                Count::Quiet(n) if n > 0 => s.child(number(n).text_color(p.dim)),
                Count::Calls(n) if n > 0 => s.child(
                    number(n)
                        .px(dp(5.))
                        .rounded_full()
                        .bg(p.primary)
                        .text_color(p.on_primary),
                ),
                _ => s,
            })
            .on_click(move |_, _, cx| go(route.clone(), cx))
            .into_any_element()
    }

    fn page(&self, route: Route, count: Count, cx: &App) -> AnyElement {
        let icon = icon_of(&route).size(theme::ICON).into_any_element();
        self.entry(icon, route.menu_label(), route, count, cx)
    }

    fn main(&self, cx: &App) -> Vec<AnyElement> {
        let p = palette(cx);
        let waiting = self.approvals.read(cx).value().map_or(0, |a| a.len() as i64);
        let parts = Route::MAIN.map(|route| {
            let count = if route == Route::Approvals {
                Count::Calls(waiting)
            } else {
                Count::None
            };
            self.page(route, count, cx)
        });
        let mut projects = self
            .projects
            .read(cx)
            .value()
            .map(|all| all.to_vec())
            .unwrap_or_default();
        projects.sort_by_key(|p| short_name(p).to_lowercase());
        let on = self.state.read(cx).route.menu_entry() == Route::Projects;
        let title = h_flex()
            .w_full()
            .flex_none()
            .h(dp(26.))
            .pl(theme::SM)
            .text_size(theme::CAPTION)
            .text_color(if on { p.ink } else { p.dim })
            .child(
                div()
                    .id("projects")
                    .flex_1()
                    .cursor_pointer()
                    .hover(move |s| s.text_color(p.ink))
                    .child("Projects")
                    .on_click(|_, _, cx| go(Route::Projects, cx)),
            )
            .when(can(Role::Member, cx), |s| {
                s.child(
                    icon_button("connect", icons::add().text_color(p.dim), "Connect a repository")
                        .size(dp(22.))
                        .on_click(|_, _, cx| go(Route::Connect, cx)),
                )
            });
        let projects = projects.iter().map(|project| {
            let name = short_name(project);
            let lead = Avatar::new(name.clone()).square().size(dp(15.)).into_any_element();
            self.entry(
                lead,
                name,
                ProjectTab::Understanding.of(project.id.clone()),
                Count::None,
                cx,
            )
        });
        let mut rows: Vec<AnyElement> = parts.into();
        rows.push(div().flex_none().h(dp(14.)).into_any_element());
        rows.push(title.into_any_element());
        rows.extend(projects);
        rows
    }

    fn project(&self, id: &SharedString, cx: &App) -> Vec<AnyElement> {
        let open = self
            .projects
            .read(cx)
            .value()
            .and_then(|all| all.iter().find(|p| p.id == id.as_ref()).map(|p| p.open_questions));
        let groups = ProjectTab::MENU.map(|tabs| {
            tabs.iter()
                .map(|tab| {
                    let count = open
                        .filter(|_| *tab == ProjectTab::Understanding)
                        .map_or(Count::None, Count::Quiet);
                    self.entry(
                        tab_icon(*tab).size(theme::ICON).into_any_element(),
                        tab.label().into(),
                        tab.of(id.clone()),
                        count,
                        cx,
                    )
                })
                .collect()
        });
        lined(groups, cx)
    }

    fn settings(&self, cx: &App) -> Vec<AnyElement> {
        let groups = settings_menu(can(Role::Admin, cx)).into_iter();
        lined(
            groups.map(|routes| {
                routes
                    .into_iter()
                    .map(|route| self.page(route, Count::None, cx))
                    .collect()
            }),
            cx,
        )
    }

    /// Over the menu of a project or the settings: the way back, and what it is the menu of.
    fn way_back(&self, to: Route, words: &'static str, name: AnyElement) -> AnyElement {
        h_flex()
            .w_full()
            .min_w_0()
            .gap(dp(2.))
            .child(icon_button("up", icons::back(), words).on_click(move |_, _, cx| go(to.clone(), cx)))
            .child(div().flex_1().min_w_0().child(name))
            .into_any_element()
    }

    /// The workspace, and a menu with the others.
    fn workspace(&self, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        let Some(current) = state.workspace() else {
            return div().into_any_element();
        };
        let id = current.id.clone();
        let others: Vec<_> = state
            .me
            .iter()
            .flat_map(|me| &me.workspaces)
            .map(|w| (w.id.clone(), w.name.clone(), w.my_role))
            .collect();
        let name = SharedString::from(current.name.clone());
        let entity = self.state.clone();
        let lead = Avatar::new(name.clone()).strong().size(dp(18.));
        switch("workspace", Some(lead.into_any_element()), name, cx)
            .dropdown_menu(move |menu, _, cx| {
                let menu = wide(menu, cx);
                let menu = others.iter().fold(menu, |menu, (other, name, role)| {
                    let (entity, to) = (entity.clone(), other.clone());
                    let words = if *role == Role::Unrecognized {
                        name.clone()
                    } else {
                        format!("{name} · {role}")
                    };
                    menu.item(
                        PopupMenuItem::new(words)
                            .checked(*other == id)
                            .on_click(move |_, _, cx| {
                                let to = to.clone();
                                entity.update(cx, |state, cx| state.open_workspace(&to, cx));
                            }),
                    )
                });
                menu.separator()
                    .menu("Search…", Box::new(search::Open))
                    .item(PopupMenuItem::new("Members").on_click(|_, _, cx| go(Route::Members, cx)))
            })
            .into_any_element()
    }

    /// The name of the project, and a menu with the others: the same page of another project.
    fn project_switch(&self, id: &SharedString, cx: &App) -> AnyElement {
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let name = projects
            .iter()
            .find(|p| p.id == id.as_ref())
            .map(short_name)
            .unwrap_or_else(|| "Project".into());
        let tab = self
            .state
            .read(cx)
            .route
            .in_project()
            .map_or(ProjectTab::Understanding, |(_, tab)| tab);
        let picks: Vec<(SharedString, SharedString)> =
            projects.iter().map(|p| (p.id.clone().into(), short_name(p))).collect();
        let id = id.clone();
        switch("project", None, name, cx)
            .dropdown_menu(move |menu, _, cx| {
                let menu = wide(menu, cx)
                    .max_h(theme::to_px(dp(360.), cx))
                    .scrollable(picks.len() > 12);
                picks.iter().fold(menu, |menu, (other, name)| {
                    let to = tab.of(other.clone());
                    menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(*other == id)
                            .on_click(move |_, _, cx| go(to.clone(), cx)),
                    )
                })
            })
            .into_any_element()
    }

    /// Who is signed in, with how the app looks and signing out; beside it the settings.
    fn user(&self, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        let Some(me) = state.me.clone() else {
            return div().into_any_element();
        };
        let (login, server) = (
            SharedString::from(me.user.login.clone()),
            state.client().server().to_owned(),
        );
        let (entity, look) = (self.state.clone(), state.prefs.appearance);
        let lead = Avatar::new(login.clone()).size(dp(18.)).into_any_element();
        let user = switch("user", Some(lead), login, cx).dropdown_menu(move |menu, _, cx| {
            let host = server
                .split_once("://")
                .map_or(server.as_str(), |(_, host)| host)
                .to_owned();
            let menu = wide(menu, cx).label(host);
            let menu = [Appearance::Light, Appearance::Dark, Appearance::System]
                .into_iter()
                .fold(menu, |menu, a| {
                    let entity = entity.clone();
                    menu.item(
                        PopupMenuItem::new(a.label())
                            .checked(a == look)
                            .on_click(move |_, _, cx| entity.update(cx, |state, cx| state.set_appearance(a, cx))),
                    )
                });
            menu.separator()
                .label(format!("Zoom {:.0} %", theme::zoom(cx) * 100.))
                .menu("Zoom in", Box::new(window::ZoomIn))
                .menu("Zoom out", Box::new(window::ZoomOut))
                .menu("Actual size", Box::new(window::ZoomReset))
                .separator()
                .menu("Sign out", Box::new(window::SignOut))
        });
        h_flex()
            .w_full()
            .min_w_0()
            .gap(theme::XS)
            .child(div().flex_1().min_w_0().child(user))
            .child(
                icon_button("settings", icons::settings(), "Settings (⌘,)")
                    .on_click(|_, _, cx| go(Route::Settings, cx)),
            )
            .into_any_element()
    }
}

/// A menu as wide as the sidebar's entries.
fn wide(menu: PopupMenu, cx: &App) -> PopupMenu {
    menu.min_w(theme::to_px(dp(200.), cx))
}

/// Groups of entries with a thin line between them.
fn lined(groups: impl IntoIterator<Item = Vec<AnyElement>>, cx: &App) -> Vec<AnyElement> {
    let line = palette(cx).hairline;
    let mut rows = Vec::new();
    for (ix, group) in groups.into_iter().enumerate() {
        if ix > 0 {
            rows.push(
                div()
                    .flex_none()
                    .h(gpui::px(1.))
                    .mx(theme::SM)
                    .my(theme::SM)
                    .bg(line)
                    .into_any_element(),
            );
        }
        rows.extend(group);
    }
    rows
}

/// A name that opens a menu.
fn switch(id: &'static str, lead: Option<AnyElement>, name: SharedString, cx: &App) -> Button {
    let p = palette(cx);
    Button::new(id).ghost().w_full().h(dp(28.)).px(theme::SM).child(
        h_flex()
            .w_full()
            .min_w_0()
            .gap(theme::SM)
            .text_size(theme::BODY)
            .text_color(p.ink)
            .children(lead)
            .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(name))
            .child(icons::expand().size(dp(11.)).flex_none().text_color(p.dim)),
    )
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (route, lost) = {
            let state = self.state.read(cx);
            (state.route.clone(), state.live == Live::Lost)
        };
        let menu = route.menu();
        let (name, head, rows) = match &menu {
            Menu::Main => ("main".into(), self.workspace(cx), self.main(cx)),
            Menu::Project(id) => {
                let name = self.project_switch(id, cx);
                (
                    id.clone(),
                    self.way_back(Route::Projects, "All projects", name),
                    self.project(id, cx),
                )
            }
            Menu::Settings => {
                let name = div()
                    .px(theme::SM)
                    .font_weight(FontWeight::MEDIUM)
                    .child("Settings")
                    .into_any_element();
                (
                    "settings".into(),
                    self.way_back(Route::Overview, "Back to Home", name),
                    self.settings(cx),
                )
            }
        };
        v_flex()
            .flex_none()
            .w(theme::SIDEBAR)
            .h_full()
            .border_r_1()
            .border_color(p.hairline)
            .text_size(theme::BODY)
            .text_color(p.ink)
            .child(
                moves_window(h_flex())
                    .w_full()
                    .flex_none()
                    .h(theme::BAR)
                    .pr(theme::SM)
                    .child(window_buttons(window, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .px(theme::SM)
                    .pt(theme::XS)
                    .pb(theme::MD)
                    .child(head),
            )
            .child(
                v_flex()
                    .id(SharedString::from(format!("menu-{name}")))
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(theme::SM)
                    .pb(theme::SM)
                    .gap(gpui::px(1.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .when(lost, |s| {
                s.child(
                    h_flex()
                        .flex_none()
                        .px(theme::LG)
                        .py(dp(6.))
                        .gap(theme::ICON_GAP)
                        .text_size(theme::CAPTION)
                        .text_color(p.dim)
                        .child(icons::offline().size(theme::ICON_INLINE).text_color(p.warn))
                        .child("Reconnecting…"),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .p(theme::SM)
                    .border_t_1()
                    .border_color(p.hairline)
                    .child(self.user(cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_only_an_admin_may_open_is_not_offered_to_others() {
        let has = |admin, route: &Route| settings_menu(admin).iter().flatten().any(|r| r == route);
        for route in [Route::Audit, Route::Secrets] {
            assert!(has(true, &route) && !has(false, &route), "{}", route.path());
        }
    }
}
