//! Approvals: the steps the policy will not run without somebody, and what was decided before.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::TextareaState;
use gpui_component::{h_flex, v_flex};
use sdi_client::ListApprovalsQuery;
use sdi_client::models::{Approval, ApprovalStatus, DecideApprovalRequest, RiskLevel, Role};
use sdi_ui::parts::{
    Col, Field, Frame, ListRow, Off as _, Page, Person, Status, Table, TableRow, Tag, Tone, button, cell, close_dialog,
    danger, dialog_body, empty, open_dialog, primary, region_of, text_area,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, icons, needs, toast, words};

/// Decided ones that are listed.
const DECIDED: usize = 25;

pub struct ApprovalsView {
    waiting: Entity<Query<Vec<Approval>>>,
    all: Entity<Query<Vec<Approval>>>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ApprovalsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn fetch(key: &'static str, status: Option<ApprovalStatus>) -> Fetch<Vec<Approval>> {
    let query = ListApprovalsQuery {
        status,
        ..Default::default()
    };
    Fetch::new(key, move |api| api.list_approvals(&query)).on([Family::Approvals])
}

/// What waits for somebody. The sidebar counts the same.
pub fn waiting() -> Fetch<Vec<Approval>> {
    fetch("approvals/pending", Some(ApprovalStatus::Pending))
}

pub fn risk_tone(risk: RiskLevel) -> Tone {
    match risk {
        RiskLevel::High => Tone::Bad,
        RiskLevel::Medium => Tone::Warn,
        _ => Tone::Quiet,
    }
}

fn status_tone(status: ApprovalStatus) -> Tone {
    match status {
        ApprovalStatus::Approved => Tone::Good,
        ApprovalStatus::Rejected => Tone::Bad,
        ApprovalStatus::Pending => Tone::Warn,
        _ => Tone::Quiet,
    }
}

impl ApprovalsView {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let waiting = Query::new(waiting(), cx);
        let all = Query::new(fetch("approvals", None), cx);
        let subscriptions = vec![
            cx.observe(&waiting, |_, _, cx| cx.notify()),
            cx.observe(&all, |_, _, cx| cx.notify()),
        ];
        Self {
            waiting,
            all,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn row(&self, approval: &Approval, cx: &mut Context<Self>) -> ListRow {
        let id = approval.id.clone();
        let off = needs(Role::Approver, cx);
        let (yes, no) = (approval.clone(), approval.clone());
        let reject = button(SharedString::from(format!("reject-{id}")), "Reject")
            .on_click(cx.listener(move |_, _, window, cx| {
                cx.stop_propagation();
                ask_to_reject(no.clone(), window, cx);
            }))
            .off(off.clone());
        let approve = primary(SharedString::from(format!("approve-{id}")), "Approve")
            .loading(self.work.is(&format!("approve-{id}")))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                approve(this, yes.clone(), window, cx);
            }))
            .off(off);
        let title = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(div().min_w_0().truncate().child(approval.step_title.clone()))
            .child(Tag::new(format!("{} risk", approval.risk.label())).tone(risk_tone(approval.risk)));
        ListRow::with(SharedString::from(format!("waiting-{id}")), title)
            .meta(format!("{} #{}", approval.project_name, approval.execution_number))
            .detail(approval.reason.clone())
            .meta(cell::ago(approval.requested_at, cx))
            .trail(h_flex().gap(theme::SM).child(reject).child(approve))
            .to(Route::execution(approval.execution_id.clone()))
    }

    fn decided(&self, approvals: &[Approval], cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Step", 2.),
            Col::flex("Project", 1.),
            Col::fixed("Decision", 100.),
            Col::fixed("By", 130.),
            Col::flex("Note", 1.6),
            Col::fixed("When", 90.).right(),
        ];
        let decided = approvals
            .iter()
            .filter(|a| a.status != ApprovalStatus::Pending)
            .take(DECIDED);
        let rows: Vec<TableRow> = decided
            .map(|a| {
                TableRow::new([
                    cell::name(a.step_title.clone()),
                    cell::dim(format!("{} #{}", a.project_name, a.execution_number), cx),
                    Status::new(a.status.label(), status_tone(a.status)).into_any_element(),
                    a.decided_by
                        .clone()
                        .map_or_else(|| cell::dim(words::NONE, cx), |by| Person::new(by).into_any_element()),
                    cell::dim(words::or_none(a.note.as_deref().unwrap_or_default()), cx),
                    cell::maybe_ago(a.decided_at, cx),
                ])
                .to(Route::execution(a.execution_id.clone()))
            })
            .collect();
        if rows.is_empty() {
            let text = "Approvals and rejections are listed here with who decided and why.";
            return empty(icons::history(), "Nothing was decided yet", text, None, cx);
        }
        Table::new("decided", COLS).rows(rows).into_any_element()
    }
}

/// Approves in the name of a view, which shows `approve-{id}` as loading.
pub fn approve<V: Working>(view: &mut V, approval: Approval, window: &mut Window, cx: &mut Context<V>) {
    let (id, title) = (approval.id, approval.step_title);
    let body = DecideApprovalRequest {
        approve: true,
        ..Default::default()
    };
    view.act(
        format!("approve-{id}"),
        move |api| api.decide_approval(&id, &body),
        move |_, _, window, cx| toast::ok(format!("Approved: {title}"), window, cx),
        window,
        cx,
    );
}

/// Rejecting cancels the whole execution, so it is asked for once more and with a note.
pub fn ask_to_reject(approval: Approval, window: &mut Window, cx: &mut App) {
    let title = format!("Reject “{}”?", approval.step_title);
    let view = cx.new(|cx| Reject::new(approval, window, cx));
    open_dialog(title, dp(420.), view, window, cx);
}

impl Render for ApprovalsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let waiting = region_of(
            &self.waiting,
            3,
            |cx| {
                let text = "A step that the policy wants a person for stops here until somebody decides.";
                empty(icons::approvals(), "Nothing waits for you", text, None, cx)
            },
            cx,
            |approvals, cx| ListRow::list(approvals.iter().map(|a| self.row(a, cx)).collect::<Vec<_>>()),
        );
        let count = self.waiting.read(cx).value().map_or(0, |a| a.len());
        let decided = region_of(
            &self.all,
            5,
            |cx| {
                let text = "Approvals and rejections are listed here with who decided and why.";
                empty(icons::history(), "Nothing was decided yet", text, None, cx)
            },
            cx,
            |all, cx| self.decided(all, cx),
        );
        Page::new("Approvals")
            .subtitle("Approving resumes the execution. Rejecting cancels it.")
            .child(
                Frame::new("Waiting for a decision")
                    .count(count as i64)
                    .flush()
                    .child(waiting),
            )
            .child(Frame::new("Decided").flush().child(decided))
    }
}

/// Asks why: the note is what the person who asked gets to read.
struct Reject {
    approval: Approval,
    note: Entity<TextareaState>,
    error: Option<SharedString>,
    work: Work,
}

impl Working for Reject {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Reject {
    fn new(approval: Approval, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let note = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("What has to change first")
        });
        Self {
            approval,
            note,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let note = Some(self.note.read(cx).value().trim().to_owned()).filter(|n| !n.is_empty());
        let (id, body) = (
            self.approval.id.clone(),
            DecideApprovalRequest {
                approve: false,
                note,
                ..Default::default()
            },
        );
        self.act_or(
            "reject",
            move |api| api.decide_approval(&id, &body),
            |_, _, window, cx| {
                close_dialog(window, cx);
                toast::ok("Rejected. The execution is cancelled.", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for Reject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(format!(
                "Execution #{} of {} is cancelled. Steps that already ran stay as they are.",
                self.approval.execution_number, self.approval.project_name
            )))
            .child(
                Field::new("Note", text_area(&self.note))
                    .optional()
                    .error(self.error.clone()),
            );
        dialog_body(
            content,
            [
                button("keep", "Keep waiting")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                danger("reject", "Reject")
                    .loading(self.work.is("reject"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
