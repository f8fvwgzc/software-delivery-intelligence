//! What the selected thing of a diagram is, where its code is, and what it is joined with.

use gpui::{AnyElement, ClickEvent, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_ui::Route;
use sdi_ui::parts::{Facts, link};
use sdi_ui::theme::{self, dp, palette};

use super::chart::{Chart, Join, Role, Way};
use super::columns::Column;
use super::view::DiagramView;
use crate::side::{part, quiet, rest, side, touching};

/// So many are shown of a list at first.
const SHOWN: usize = 8;

/// What the wires that come and those that go are called.
fn directions(way: Way) -> (&'static str, &'static str) {
    match way {
        Way::Down | Way::Right => ("From", "To"),
        Way::Tables => ("Referenced by", "References"),
        Way::Steps => ("Is told", "Tells"),
    }
}

/// The other end of every wire at a thing: what comes and what goes.
fn touched(chart: &Chart, thing: usize) -> (Vec<(usize, &Join)>, Vec<(usize, &Join)>) {
    let real = || chart.joins.iter().filter(|j| j.role != Role::Note);
    (
        real().filter(|j| j.to == thing).map(|j| (j.from, j)).collect(),
        real().filter(|j| j.from == thing).map(|j| (j.to, j)).collect(),
    )
}

/// In small words behind the other end: what the wire says, and that nobody saw it.
fn how(chart: &Chart, join: &Join) -> String {
    let inferred = chart.is_inferred(join).then_some("inferred");
    let label = Some(join.label.as_str()).filter(|l| !l.is_empty());
    let role = (join.role != Role::Call).then(|| join.role.label());
    let words: Vec<&str> = label.or(role).into_iter().chain(inferred).collect();
    words.join(", ")
}

/// "uuid, required"
fn about_column(column: &Column) -> String {
    let marks = [
        (column.key, "key"),
        (column.unique, "unique"),
        (column.required && !column.key, "required"),
    ];
    let marks = marks.into_iter().filter(|(is, _)| *is).map(|(_, word)| word);
    let kind = Some(column.kind.as_str()).filter(|k| !k.is_empty());
    kind.into_iter().chain(marks).collect::<Vec<_>>().join(", ")
}

impl DiagramView {
    pub(super) fn panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ix = self.chosen()?;
        let thing = self.chart.things.get(ix)?;
        let mut parts: Vec<AnyElement> = Vec::new();
        if !thing.about.is_empty() {
            parts.push(quiet(thing.about.clone(), cx));
        }
        let group = thing.group.and_then(|g| self.chart.groups.get(g));
        if !thing.path.is_empty() || group.is_some() {
            let route = Route::code(self.project.clone(), thing.path.clone());
            let code = (!thing.path.is_empty()).then(|| link(route, thing.path.clone(), cx));
            let facts = Facts::new()
                .label_width(dp(64.))
                .maybe("Code", code)
                .maybe("Group", group.map(|g| div().min_w_0().child(g.name.clone())));
            parts.push(facts.into_any_element());
        }
        if !thing.columns.list.is_empty() {
            parts.push(self.columns(&thing.columns.list, cx));
        }
        let (come, go) = touched(&self.chart, ix);
        let (from, to) = directions(self.chart.way);
        for (name, list) in [(from, come), (to, go)] {
            if !list.is_empty() {
                parts.push(self.joined(name, &list, cx));
            }
        }
        let close = cx.listener(|this, _: &ClickEvent, _, cx| this.choose(None, cx));
        let kind = match thing.caption.as_str() {
            "" => thing.sort.label().to_owned(),
            caption => format!("{} · {caption}", thing.sort.label()),
        };
        Some(side(&thing.id, thing.name.clone(), kind, close, parts, cx))
    }

    fn shown(&self, key: &str) -> usize {
        if self.whole.contains(key) { usize::MAX } else { SHOWN }
    }

    fn rest_of(&self, key: &'static str, count: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let more = count.checked_sub(self.shown(key)).filter(|more| *more > 0)?;
        let show = cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.whole.insert(key.into());
            cx.notify();
        });
        Some(rest(format!("rest-{key}"), more, show, cx))
    }

    fn joined(&self, name: &'static str, list: &[(usize, &Join)], cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        for (at, (other, join)) in list.iter().take(self.shown(name)).enumerate() {
            let other = *other;
            let to = cx.listener(move |this, _: &ClickEvent, _, cx| this.go_to(other, cx));
            let of = self.chart.things[other].name.clone();
            rows.push(touching(format!("{name}-{at}"), of, how(&self.chart, join), to, cx));
        }
        rows.extend(self.rest_of(name, list.len(), cx));
        part(name, Some(list.len()), rows, cx)
    }

    fn columns(&self, columns: &[Column], cx: &mut Context<Self>) -> AnyElement {
        const NAME: &str = "Columns";
        let p = palette(cx);
        let mono = theme::mono(cx);
        let mut rows: Vec<AnyElement> = columns
            .iter()
            .take(self.shown(NAME))
            .map(|column| {
                let points = column.points.as_deref().filter(|p| !p.is_empty()).map(|to| {
                    let to = SharedString::from(format!("→ {to}"));
                    div().text_size(theme::CAPTION).text_color(p.dim).truncate().child(to)
                });
                let name = div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(theme::CAPTION)
                    .child(column.name.clone());
                let about = div()
                    .flex_none()
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .child(about_column(column));
                v_flex()
                    .w_full()
                    .py(dp(3.))
                    .child(h_flex().w_full().gap(theme::SM).child(name).child(about))
                    .children(points)
                    .into_any_element()
            })
            .collect();
        rows.extend(self.rest_of(NAME, columns.len(), cx));
        part(NAME, Some(columns.len()), rows, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_says_that_it_was_inferred() {
        let chart = Chart {
            proven: true,
            ..Chart::default()
        };
        let mut join = Join {
            label: "insert".into(),
            ..Join::default()
        };
        assert_eq!(how(&chart, &join), "insert, inferred");
        join.evidence = Some("main.rs".into());
        assert_eq!(how(&chart, &join), "insert");
        join.label.clear();
        assert_eq!(how(&chart, &join), "");
        join.role = Role::Async;
        assert_eq!(how(&chart, &join), "async");
        assert_eq!(how(&Chart::default(), &Join::default()), "");
    }

    #[test]
    fn a_column_says_what_it_holds() {
        let column = Column {
            kind: "uuid".into(),
            required: true,
            ..Column::default()
        };
        assert_eq!(about_column(&column), "uuid, required");
        let key = Column { key: true, ..column };
        assert_eq!(about_column(&key), "uuid, key");
    }
}
