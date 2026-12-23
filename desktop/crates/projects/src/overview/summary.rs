//! The first look at a project: the questions it has for a person, what it is, and what is like it.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Project, SimilarProject, Understanding, UnderstandingSection};
use sdi_ui::parts::{Frame, ListRow, Shape, Tag, cell, columns, markdown, region, skeleton, stack};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{ProjectTab, icons, words};

use super::OverviewView;
use crate::project;

impl OverviewView {
    pub(super) fn summary(&self, project: &Project, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let questions = self.questions_frame(cx);
        let Some(query) = self.understanding.query() else {
            return skeleton(Shape::Text(6));
        };
        let about = region(query, Shape::Text(6), cx, |understanding, cx| {
            self.about(understanding, cx)
        });
        let main = stack(questions.into_iter().chain([about]));
        match self.aside(project, cx) {
            Some(aside) => columns(main, aside, window, cx),
            None => main.into_any_element(),
        }
    }

    fn about(&self, understanding: &Arc<Understanding>, cx: &mut Context<Self>) -> AnyElement {
        let tldr = match understanding.tldr.trim() {
            "" => "The scan wrote no summary for this commit.",
            text => text,
        };
        let mut what = Frame::new("What it is").child(div().line_height(relative(1.6)).child(tldr.to_owned()));
        if !understanding.architecture.trim().is_empty() {
            what = what.child(markdown("architecture", understanding.architecture.clone(), cx));
        }
        if !understanding.request_flow.is_empty() {
            what = what.child(flow(&understanding.request_flow, cx));
        }
        let sections: Vec<AnyElement> = understanding
            .sections
            .iter()
            .map(|section| self.section(section, cx))
            .collect();
        let detail =
            (!sections.is_empty()).then(|| Frame::new("In detail").flush().children(sections).into_any_element());
        stack([what.into_any_element()].into_iter().chain(detail)).into_any_element()
    }

    /// A line on one part of the system, and what is known of it behind a click.
    fn section(&self, section: &UnderstandingSection, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let key = format!("section-{}", section.key);
        let open = self.open.contains(&key);
        let opens = !section.items.is_empty();
        let toggled = key.clone();
        let line = h_flex()
            .id(SharedString::from(key))
            .w_full()
            .min_w_0()
            .min_h(theme::ROW_HEIGHT)
            .px(theme::SM)
            .gap(theme::MD)
            .when(opens, |s| {
                s.cursor_pointer()
                    .hover(move |s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(&toggled, cx)))
            })
            .child(
                div()
                    .flex_none()
                    .w(dp(130.))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(section.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(p.dim)
                    .child(cell::text(section.summary.clone())),
            )
            .when(opens, |s| {
                s.child(chevron(open).size(theme::ICON_INLINE).text_color(p.dim))
            });
        let items = open.then(|| {
            v_flex()
                .w_full()
                .pl(dp(150.))
                .pr(theme::SM)
                .pb(theme::MD)
                .gap(theme::XS)
                .line_height(relative(1.5))
                .children(section.items.iter().map(|item| div().w_full().child(item.clone())))
        });
        v_flex()
            .w_full()
            .border_t_1()
            .border_color(p.hairline)
            .child(line)
            .children(items)
            .into_any_element()
    }

    fn aside(&self, project: &Project, cx: &mut Context<Self>) -> Option<AnyElement> {
        let understanding = self.understanding.value(cx);
        let stack_of = understanding.as_ref().map_or(&project.stack, |u| &u.stack);
        let built = (!stack_of.is_empty()).then(|| {
            let tags = stack_of.iter().map(|name| Tag::new(name.clone()));
            Frame::new("Built with")
                .child(h_flex().w_full().flex_wrap().gap(dp(6.)).children(tags))
                .into_any_element()
        });
        let similar = self
            .similar
            .value(cx)
            .filter(|similar| !similar.is_empty())
            .map(|similar| {
                let rows = similar.iter().filter_map(similar_row);
                Frame::new("Similar projects")
                    .flush()
                    .child(ListRow::list(rows))
                    .into_any_element()
            });
        let aside: Vec<AnyElement> = built.into_iter().chain(similar).collect();
        (!aside.is_empty()).then(|| stack(aside).into_any_element())
    }
}

/// The way a request takes, one hop after the other.
fn flow(hops: &[String], cx: &gpui::App) -> AnyElement {
    let p = palette(cx);
    h_flex()
        .w_full()
        .flex_wrap()
        .gap_x(theme::SM)
        .gap_y(theme::XS)
        .text_color(p.dim)
        .children(hops.iter().enumerate().map(|(ix, hop)| {
            h_flex()
                .gap(theme::SM)
                .when(ix > 0, |s| {
                    s.child(icons::arrow_right().size(theme::ICON_INLINE).text_color(p.dim))
                })
                .child(div().text_color(p.ink).child(hop.clone()))
        }))
        .into_any_element()
}

fn similar_row(similar: &SimilarProject) -> Option<ListRow> {
    let project = similar.project.as_ref()?;
    let row = ListRow::new(
        SharedString::from(format!("similar-{}", project.id)),
        project::name(project),
    )
    .to(ProjectTab::Understanding.of(project.id.clone()));
    let row = match similar.shared_technologies.as_slice() {
        [] => row,
        shared => row.detail(shared.join(", ")),
    };
    Some(match &similar.similarity {
        Some(similarity) => row.trail(format!("{} alike", words::percent(similarity.overall))),
        None => row,
    })
}

/// The arrow of a row that opens.
pub(super) fn chevron(open: bool) -> gpui_component::Icon {
    if open { icons::down() } else { icons::forward() }
}
