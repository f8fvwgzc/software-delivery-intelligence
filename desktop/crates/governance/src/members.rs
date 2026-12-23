//! Members: who may do what here. The role comes from GitHub; here it can only be made smaller.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Member, MembersResponse, Role, UpdateMemberRoleRequest, WorkspaceKind};
use sdi_ui::parts::{
    Avatar, Col, Confirm, Facts, Frame, Off as _, Page, Pick, Shape, Table, TableRow, button, cell, confirm, does,
    empty, line, more_rows, open_dialog, region, search_box,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Fetch, Query, Work, Working, app, icons, needs, toast, words};

use crate::rows::{foot, pick_quiet};
use crate::workspace;

/// People that are shown at first, and that a click adds.
const STEP: usize = 40;
/// From here on there is a search box.
const MANY: usize = 10;

/// The roles from the most to the least, and what each adds to the one below it.
const ROLES: [(Role, &str); 5] = [
    (Role::Owner, "Deletes the workspace."),
    (
        Role::Admin,
        "Changes settings, policies, members, registries, environments, clusters and secrets, reads the audit trail and exports the data.",
    ),
    (
        Role::Approver,
        "Decides approvals, starts real executions and deployments, merges, publishes reviews, and gives permissions for a time.",
    ),
    (
        Role::Member,
        "Connects projects, scans, asks for proposals, negotiates and starts dry runs.",
    ),
    (
        Role::Viewer,
        "Reads everything except the secrets' names and the audit trail.",
    ),
];

/// What a role from GitHub may be narrowed to, the highest first.
fn smaller(derived: Role) -> Vec<Role> {
    let below = |role: &Role| derived != Role::Unrecognized && *role < derived;
    ROLES.iter().map(|(role, _)| *role).filter(below).collect()
}

/// What on GitHub the role comes from.
fn reason(member: &Member) -> String {
    let team = |name: &str| member.teams.iter().any(|team| team == name);
    match member.derived_role {
        Role::Owner => "Owner of the organization".into(),
        Role::Admin if team("sdi-admins") => "In the team sdi-admins".into(),
        Role::Approver if team("sdi-approvers") => "In the team sdi-approvers".into(),
        Role::Viewer if member.github_role == "outside_collaborator" => "Outside collaborator".into(),
        _ if member.teams.is_empty() => "Member of the organization".into(),
        _ => format!("Member of the organization, in {}", member.teams.join(", ")),
    }
}

/// Whether the words somebody typed are about this person.
fn matches(member: &Member, typed: &str) -> bool {
    let typed = typed.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&typed);
    typed.is_empty()
        || has(&member.user.login)
        || has(&member.user.name)
        || has(member.effective_role.as_str())
        || member.teams.iter().any(|team| has(team))
}

/// The most rights first, then by name.
fn sorted(members: &[Member]) -> Vec<Member> {
    let mut members = members.to_vec();
    members.sort_by_cached_key(|m| (std::cmp::Reverse(m.effective_role), m.user.login.to_lowercase()));
    members
}

pub struct MembersView {
    members: Entity<Query<MembersResponse>>,
    search: Entity<InputState>,
    shown: usize,
    work: Work,
    _typed: Subscription,
}

impl Working for MembersView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl MembersView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = workspace(cx);
        let members = Query::new(
            Fetch::new(format!("members/{id}"), move |api| api.list_members(&id)),
            cx,
        );
        cx.observe(&members, |_, _, cx| cx.notify()).detach();
        cx.observe(&app(cx), |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Name, team or role"));
        let typed = cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.shown = STEP;
                cx.notify();
            }
        });
        Self {
            members,
            search,
            shown: STEP,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = workspace(cx);
        self.act(
            "sync",
            move |api| api.sync_members(&id),
            |this, members, window, cx| {
                let count = words::counted(members.members.len() as i64, "member");
                this.members.update(cx, |query, cx| query.put(members, cx));
                // The own role may be another one now.
                app(cx).update(cx, |state, cx| state.reload_me(cx));
                toast::ok(format!("{count} read from GitHub"), window, cx);
            },
            window,
            cx,
        );
    }

    /// `role` narrows; `None` gives back what GitHub says.
    fn set(&mut self, member: &Member, role: Option<Role>, window: &mut Window, cx: &mut Context<Self>) {
        let (id, user) = (workspace(cx), member.user.id.clone());
        let mine = app(cx).read(cx).me.as_ref().is_some_and(|me| me.user.id == user);
        self.act(
            format!("role/{user}"),
            move |api| api.update_member_role(&id, &user, &UpdateMemberRoleRequest { override_role: role }),
            move |this, member, window, cx| {
                let words = format!("{} is {} here now", member.user.login, member.effective_role);
                this.members.update(cx, |query, cx| {
                    let Some(mut all) = query.value().map(|all| (**all).clone()) else {
                        return;
                    };
                    if let Some(old) = all.members.iter_mut().find(|m| m.user.id == member.user.id) {
                        *old = member;
                    }
                    query.put(all, cx);
                });
                if mine {
                    app(cx).update(cx, |state, cx| state.reload_me(cx));
                }
                toast::ok(words, window, cx);
            },
            window,
            cx,
        );
    }

    /// The role as a menu for those who may change it.
    fn role(&self, member: &Member, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let below = smaller(member.derived_role);
        let label = member.effective_role.label();
        if below.is_empty() || needs(Role::Admin, cx).is_some() || self.is_personal(cx) {
            return cell::text(label);
        }
        let view = cx.entity();
        let me = app(cx).read(cx).me.as_ref().map(|me| me.user.id.clone());
        let mine = me.as_deref() == Some(member.user.id.as_str());
        let pick = |words: String, role: Option<Role>| {
            let (view, member) = (view.clone(), member.clone());
            let chosen = member.override_role == role;
            Pick::new(words, move |window, cx| {
                let (view, member) = (view.clone(), member.clone());
                let set = {
                    let member = member.clone();
                    move |window: &mut Window, cx: &mut App| {
                        view.update(cx, |this, cx| this.set(&member, role, window, cx));
                    }
                };
                // Whoever stops being an admin cannot take it back.
                if mine && role.is_some_and(|role| role < Role::Admin) && member.effective_role >= Role::Admin {
                    let role = role.map(Role::label).unwrap_or_default();
                    let ask = Confirm::new(
                        format!("Make yourself {role}?"),
                        "You can then not change it back: another admin has to.",
                        "Change my role",
                    );
                    return confirm(ask.danger(), set, window, cx);
                }
                set(window, cx);
            })
            .chosen(chosen)
        };
        let mut picks = vec![pick(format!("{}, as on GitHub", member.derived_role.label()), None)];
        picks.extend(below.into_iter().map(|role| pick(role.label(), Some(role))));
        let saving = self.work.is(&format!("role/{}", member.user.id));
        pick_quiet(("role", ix), label, picks, saving.then(|| "Saving…".into()))
    }

    fn is_personal(&self, cx: &App) -> bool {
        app(cx)
            .read(cx)
            .workspace()
            .is_some_and(|w| w.kind == WorkspaceKind::Personal)
    }

    fn table(&self, all: &MembersResponse, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 4] = [
            Col::flex("Person", 1.1),
            Col::flex("On GitHub", 1.3),
            Col::fixed("Role from GitHub", 110.),
            Col::fixed("Role here", 110.),
        ];
        let p = palette(cx);
        let personal = self.is_personal(cx);
        let typed = self.search.read(cx).value();
        let mut members = sorted(&all.members);
        members.retain(|member| matches(member, &typed));
        let found = members.len();
        let me = app(cx).read(cx).me.as_ref().map(|me| me.user.id.clone());
        let rows: Vec<TableRow> = members
            .iter()
            .take(self.shown)
            .enumerate()
            .map(|(ix, member)| {
                let user = &member.user;
                let mut name = user.name.trim().to_owned();
                if name.eq_ignore_ascii_case(&user.login) {
                    name.clear();
                }
                if me.as_deref() == Some(user.id.as_str()) {
                    name = if name.is_empty() {
                        "you".into()
                    } else {
                        format!("{name}, you")
                    };
                }
                let person = h_flex()
                    .min_w_0()
                    .gap(theme::SM)
                    .child(Avatar::new(user.login.clone()))
                    .child(div().flex_none().text_size(theme::BODY).child(user.login.clone()))
                    .child(div().min_w_0().truncate().text_color(p.dim).child(name));
                let given = member.derived_role.label();
                TableRow::new([
                    person.into_any_element(),
                    div()
                        .min_w_0()
                        .text_color(p.dim)
                        .child(line(if personal {
                            "Their own account".into()
                        } else {
                            reason(member)
                        }))
                        .into_any_element(),
                    if member.override_role.is_some() {
                        cell::text(given)
                    } else {
                        cell::dim(given, cx)
                    },
                    self.role(member, ix, cx),
                ])
            })
            .collect();
        let mut foot_row = None;
        if all.members.is_empty() {
            let text = "They are read from the organization on GitHub.";
            return empty(icons::members(), "Nobody here yet", text, None, cx);
        }
        if found == 0 {
            return empty(
                icons::search(),
                "Nobody matches",
                "Try a login, a name, a team or a role.",
                None,
                cx,
            );
        }
        if found > self.shown {
            let words = format!("Show {} more", (found - self.shown).min(STEP));
            let more = cx.listener(|this, _, _, cx| {
                this.shown += STEP;
                cx.notify();
            });
            foot_row = Some(more_rows("more-members", words, more, cx));
        }
        let words = if personal {
            "A personal workspace has one owner and nobody else.".to_owned()
        } else {
            let read = all
                .synced_at
                .map_or(String::new(), |at| format!("Read from GitHub {}. ", words::ago(at)));
            format!("{read}Admins can give a smaller role here than the one from GitHub.")
        };
        let roles = does(
            "roles",
            "What roles may do",
            |_, window, cx| {
                let view = cx.new(|_| Roles);
                open_dialog("What roles may do", dp(520.), view, window, cx);
            },
            cx,
        );
        let below = h_flex()
            .flex_wrap()
            .px(theme::SM)
            .pt(theme::MD)
            .gap(theme::SM)
            .text_size(theme::CAPTION)
            .child(foot(words, cx))
            .child(roles);
        Frame::new("")
            .flush()
            .child(Table::new("members", COLS).rows(rows))
            .children(foot_row)
            .child(below)
            .into_any_element()
    }
}

impl Render for MembersView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all = self.members.read(cx).value().cloned();
        let count = all.as_ref().map_or(0, |all| all.members.len());
        let content = region(&self.members, Shape::Rows(8), cx, |all, cx| self.table(all, cx));
        let sync = button("sync", "Read again from GitHub")
            .loading(self.work.is("sync"))
            .on_click(cx.listener(|this, _, window, cx| this.sync(window, cx)))
            .off(needs(Role::Admin, cx));
        let mut page = Page::new("Members");
        if count >= MANY {
            page = page.action(search_box(&self.search, cx));
        }
        if !self.is_personal(cx) {
            page = page.action(sync);
        }
        page.child(content)
    }
}

/// The five roles, in words.
struct Roles;

impl Render for Roles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let facts = ROLES
            .iter()
            .fold(Facts::new().label_width(dp(80.)), |facts, (role, may)| {
                facts.fact(
                    SharedString::from(role.label()),
                    div().min_w_0().line_height(gpui::relative(1.45)).child(*may),
                )
            });
        gpui_component::v_flex()
            .pt(theme::SM)
            .gap(theme::LG)
            .child(facts)
            .child(foot(
                "Each role may also do what the ones under it may. GitHub decides who has which: owners of the \
                 organization are Owner, the team sdi-admins is Admin, sdi-approvers is Approver, everybody else is \
                 Member, and outside collaborators are Viewer.",
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(login: &str, github: &str, teams: &[&str], role: Role) -> Member {
        let mut member = Member {
            derived_role: role,
            effective_role: role,
            github_role: github.into(),
            teams: teams.iter().map(|team| (*team).into()).collect(),
            ..Default::default()
        };
        member.user.login = login.into();
        member
    }

    #[test]
    fn a_role_can_only_get_smaller() {
        assert_eq!(smaller(Role::Approver), [Role::Member, Role::Viewer]);
        assert_eq!(smaller(Role::Owner).len(), 4);
        assert!(smaller(Role::Viewer).is_empty());
        assert!(smaller(Role::Unrecognized).is_empty());
    }

    #[test]
    fn the_role_says_where_it_comes_from() {
        let admin = member("a", "member", &["platform", "sdi-admins"], Role::Admin);
        assert_eq!(reason(&admin), "In the team sdi-admins");
        let plain = member("b", "member", &["web"], Role::Member);
        assert_eq!(reason(&plain), "Member of the organization, in web");
        assert_eq!(
            reason(&member("c", "outside_collaborator", &[], Role::Viewer)),
            "Outside collaborator"
        );
    }

    #[test]
    fn the_most_rights_stand_first() {
        let all = [
            member("zoe", "member", &[], Role::Member),
            member("Amy", "member", &[], Role::Member),
            member("max", "owner", &[], Role::Owner),
        ];
        let logins: Vec<_> = sorted(&all).into_iter().map(|m| m.user.login).collect();
        assert_eq!(logins, ["max", "Amy", "zoe"]);
    }

    #[test]
    fn people_are_found_by_team_and_role() {
        let amy = member("amy", "member", &["platform"], Role::Approver);
        assert!(matches(&amy, " PLAT ") && matches(&amy, "approver") && matches(&amy, ""));
        assert!(!matches(&amy, "web"));
    }
}
