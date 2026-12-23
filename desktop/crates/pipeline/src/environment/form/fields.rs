//! The fields of the form, by its parts.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_ui::parts::{Field, Pick, choice, switch_row, text_area, text_input};
use sdi_ui::theme;

use super::super::deployers::{self, CHECKS, Config, Control, DEPLOYERS, Setting, TIMEOUT};
use super::super::draft::field;
use super::{EnvironmentForm, is_typed};
use crate::labels::registry_path;
use crate::secret;
use crate::sheet::outdent;

/// Two fields beside each other.
fn pair(left: AnyElement, right: AnyElement) -> AnyElement {
    h_flex()
        .w_full()
        .items_start()
        .gap(theme::LG)
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
        .into_any_element()
}

/// Fields in two columns; what needs the width of both is `wide`.
fn grid(fields: Vec<(bool, AnyElement)>) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    let mut waiting: Option<AnyElement> = None;
    for (wide, field) in fields {
        match (waiting.take(), wide) {
            (Some(left), false) => rows.push(pair(left, field)),
            (left, true) => {
                rows.extend(left.map(|left| pair(left, div().into_any_element())));
                rows.push(field);
            }
            (None, false) => waiting = Some(field),
        }
    }
    rows.extend(waiting.map(|left| pair(left, div().into_any_element())));
    rows
}

impl EnvironmentForm {
    fn setting(&self, setting: &'static Setting, config: &Config, cx: &mut Context<Self>) -> (bool, AnyElement) {
        let key = setting.key;
        let value = config.get(key).map(String::as_str).unwrap_or_default();
        let required = (setting.required)(config);
        let mut hint: SharedString = setting.hint.into();
        let control = match &setting.control {
            Control::Text | Control::Number => match self.typed.get(key) {
                Some(input) => text_input(input).into_any_element(),
                None => div().into_any_element(),
            },
            Control::Json => text_area(&self.json).into_any_element(),
            Control::Secret => secret::secret_choice(
                key,
                value,
                !required,
                &self.secrets,
                move |this: &mut Self, name, cx| this.set(key, &name, cx),
                cx,
            ),
            Control::Choice(choices) => {
                let current = choices.iter().find(|c| c.value == value).unwrap_or(&choices[0]);
                hint = current.hint.into();
                let picks = choices
                    .iter()
                    .map(|c| {
                        let view = cx.entity();
                        Pick::new(c.label, move |_, cx| {
                            view.update(cx, |this, cx| this.set(key, c.value, cx));
                        })
                        .chosen(c.value == current.value)
                    })
                    .collect();
                choice(key, current.label, picks, false)
            }
            Control::Application => self.application(key, value, &mut hint, cx),
        };
        let wide = matches!(setting.control, Control::Json | Control::Secret | Control::Application)
            || matches!(key, "path" | "url" | "inspect_ignore");
        let mut field_view = Field::new(setting.label, control).error(self.error(&field(key), cx));
        if !required && is_typed(setting) {
            field_view = field_view.optional();
        }
        if !hint.is_empty() {
            field_view = field_view.hint(hint);
        }
        (wide, field_view.into_any_element())
    }

    fn application(
        &self,
        key: &'static str,
        chosen: &str,
        hint: &mut SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let known = self.applications.read(cx).value().cloned().unwrap_or_default();
        if known.is_empty() {
            *hint = "This project has no application yet. Add one under Applications.".into();
        }
        let name = known.iter().find(|a| a.id == chosen).map(|a| a.name.clone());
        let words = match (name, chosen.is_empty()) {
            (Some(name), _) => name,
            (None, true) => "Choose an application".into(),
            (None, false) => "An application that is gone".into(),
        };
        let picks = known
            .iter()
            .map(|a| {
                let (view, id) = (cx.entity(), a.id.clone());
                Pick::new(format!("{} on {}", a.name, a.cluster_name), move |_, cx| {
                    view.update(cx, |this, cx| this.set(key, &id, cx));
                })
                .chosen(a.id == chosen)
            })
            .collect();
        choice(key, words, picks, known.is_empty())
    }

    pub(super) fn stage(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let known = self.registries.read(cx).value().cloned().unwrap_or_default();
        let default = known.iter().find(|r| r.is_default).map(registry_path);
        let default = default.map_or_else(
            || "The workspace's default".into(),
            |path| format!("The default, {path}"),
        );
        let pick = |label: String, id: Option<String>, cx: &mut Context<Self>| {
            let (view, chosen) = (cx.entity(), self.chosen.registry_id == id);
            Pick::new(label, move |_, cx| {
                view.update(cx, |this, cx| {
                    this.chosen.registry_id = id.clone();
                    this.refused = None;
                    cx.notify();
                });
            })
            .chosen(chosen)
        };
        let mut picks = vec![pick(default.clone(), None, cx)];
        picks.extend(
            known
                .iter()
                .map(|r| pick(format!("{}, {}", r.name, registry_path(r)), Some(r.id.clone()), cx)),
        );
        let current = match &self.chosen.registry_id {
            None => default,
            Some(id) => known
                .iter()
                .find(|r| r.id == *id)
                .map_or_else(|| "Another registry".into(), |r| r.name.clone()),
        };
        vec![
            Field::new("Name", text_input(&self.name))
                .error(self.error("name", cx))
                .into_any_element(),
            Field::new("Address", text_input(&self.url))
                .optional()
                .hint("Where the environment answers.")
                .error(self.error("url", cx))
                .into_any_element(),
            Field::new("Images come from", choice("registry", current, picks, false))
                .error(self.error("registryId", cx))
                .into_any_element(),
        ]
    }

    pub(super) fn deployer(&self, config: &Config, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let kind = self.chosen.kind.as_str();
        let picks = DEPLOYERS
            .iter()
            .map(|d| {
                let view = cx.entity();
                Pick::new(d.label, move |window, cx| {
                    view.update(cx, |this, cx| this.set_kind(d.kind, window, cx));
                })
                .chosen(d.kind == kind)
            })
            .collect();
        let hint = deployers::deployer(kind).map_or("This app does not know this deployer.", |d| d.hint);
        let own = deployers::deployer(kind).map_or(&[][..], |d| d.settings);
        let mut fields = vec![
            Field::new("Deployer", choice("kind", deployers::label(kind), picks, false))
                .hint(hint)
                .error(self.error("kind", cx))
                .into_any_element(),
        ];
        let settings = own.iter().chain([&TIMEOUT]).filter(|s| (s.when)(config));
        fields.extend(grid(settings.map(|s| self.setting(s, config, cx)).collect()));
        fields
    }

    pub(super) fn checks(&self, config: &Config, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (protect, promote) = (cx.entity(), cx.entity());
        let switches = v_flex()
            .w_full()
            .child(switch_row(
                "protected",
                "Protected",
                "Every deployment here waits for an approval, whatever the other policies say.",
                self.chosen.protected,
                false,
                move |on, _, cx| {
                    protect.update(cx, |this, cx| {
                        this.chosen.protected = on;
                        cx.notify();
                    })
                },
                cx,
            ))
            .child(switch_row(
                "auto-promote",
                "Promote by itself",
                "A release goes here when the stage before succeeded. Approvals still hold.",
                self.chosen.auto_promote,
                false,
                move |on, _, cx| {
                    promote.update(cx, |this, cx| {
                        this.chosen.auto_promote = on;
                        cx.notify();
                    })
                },
                cx,
            ))
            .into_any_element();
        let (health, before): (Vec<_>, Vec<_>) = CHECKS
            .iter()
            .filter(|s| (s.when)(config))
            .partition(|s| s.key == "health_timeout_seconds");
        let mut fields = grid(before.into_iter().map(|s| self.setting(s, config, cx)).collect());
        let mut after = vec![(
            false,
            Field::new("Health check", text_input(&self.health_path))
                .optional()
                .hint("Asked after each deploy until it answers 2xx.")
                .error(self.error("healthPath", cx))
                .into_any_element(),
        )];
        after.extend(health.into_iter().map(|s| self.setting(s, config, cx)));
        fields.extend(grid(after));
        // Last, so that the line over the first switch parts them from the fields.
        fields.push(outdent(switches).into_any_element());
        fields
    }
}
