//! An environment as it is typed: what is wrong with it, and what is sent.

use sdi_client::models::{Environment, UpsertEnvironmentRequest};

use super::deployers::{Config, Control, Setting, in_use, settings};
use crate::labels::web_url;
use sdi_ui::refusal::{Errors, Names};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub kind: String,
    pub config: Config,
    pub url: String,
    pub health_path: String,
    /// `None` is the workspace's default.
    pub registry_id: Option<String>,
    pub protected: bool,
    pub auto_promote: bool,
}

/// The part of the form a field is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Stage,
    Deployer,
    Checks,
}

impl Part {
    pub const ALL: [Part; 3] = [Part::Stage, Part::Deployer, Part::Checks];

    pub fn of(field: &str) -> Self {
        match field {
            "name" | "url" | "registryId" => Self::Stage,
            "protected" | "autoPromote" | "healthPath" => Self::Checks,
            _ if field.starts_with("config.inspect") || field == "config.health_timeout_seconds" => Self::Checks,
            _ => Self::Deployer,
        }
    }
}

/// The form's name of a setting, and the server's.
pub fn field(key: &str) -> String {
    format!("config.{key}")
}

/// A rule such as `binary.no_pie`, or a family such as `binary.*`.
fn is_rule(rule: &str) -> bool {
    let word = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    rule.len() <= 66 && rule.strip_suffix(".*").unwrap_or(rule).split('.').all(word)
}

fn wrong_with(setting: &Setting, config: &Config) -> Option<String> {
    let value = config.get(setting.key).map(|v| v.trim()).unwrap_or_default();
    let label = setting.label;
    if value.is_empty() {
        return (setting.required)(config).then(|| match setting.control {
            Control::Secret => "Choose the secret.".into(),
            Control::Application => "Choose the application.".into(),
            _ => format!("{label} is needed."),
        });
    }
    match (&setting.control, setting.key) {
        (Control::Number, _) if !value.bytes().all(|b| b.is_ascii_digit()) => Some("Enter a whole number.".into()),
        (Control::Json, _) if !serde_json::from_str::<serde_json::Value>(value).is_ok_and(|v| v.is_object()) => {
            Some("This is no JSON object.".into())
        }
        (_, "url") if web_url(Some(value)).is_none() => Some("It starts with https:// or http://.".into()),
        (_, "inspect_ignore") => {
            let bad = value
                .split(',')
                .map(str::trim)
                .find(|rule| !rule.is_empty() && !is_rule(rule))?;
            Some(format!(
                "{bad} is neither a rule (binary.no_pie) nor a family (binary.*)."
            ))
        }
        _ => None,
    }
}

impl Draft {
    pub fn of(environment: &Environment) -> Self {
        Self {
            name: environment.name.clone(),
            kind: environment.kind.clone(),
            config: environment.config.clone(),
            url: environment.url.clone().unwrap_or_default(),
            health_path: environment.health_path.clone().unwrap_or_default(),
            registry_id: environment.registry_id.clone(),
            protected: environment.protected,
            auto_promote: environment.auto_promote,
        }
    }

    /// What can be known before asking the server, which has the last word.
    pub fn errors(&self) -> Errors {
        let mut errors = Errors::new();
        let mut say = |field: String, words: String| {
            errors.entry(field).or_insert(words.into());
        };
        if self.name.trim().is_empty() {
            say("name".into(), "Give it a name.".into());
        }
        let (url, health) = (self.url.trim(), self.health_path.trim());
        if !url.is_empty() && web_url(Some(url)).is_none() {
            say("url".into(), "It starts with https:// or http://.".into());
        }
        if !health.is_empty() && !health.starts_with('/') {
            say("healthPath".into(), "It starts with a slash: /health.".into());
        }
        if !health.is_empty() && url.is_empty() {
            say("url".into(), "The health check needs to know where to ask.".into());
        }
        for setting in in_use(&self.kind, &self.config) {
            if let Some(words) = wrong_with(setting, &self.config) {
                say(field(setting.key), words);
            }
        }
        errors
    }

    /// `position` is left out on purpose: an environment stays where it is, a new one goes last. What
    /// is empty is not sent, so the deployer's own defaults hold; settings this app does not know
    /// are kept.
    pub fn request(&self) -> UpsertEnvironmentRequest {
        let some = |text: &str| Some(text.trim().to_owned()).filter(|t| !t.is_empty());
        let known: Vec<&str> = settings(&self.kind).map(|s| s.key).collect();
        let used: Vec<&str> = in_use(&self.kind, &self.config).map(|s| s.key).collect();
        let config = self
            .config
            .iter()
            .filter(|(key, value)| {
                let key = key.as_str();
                !value.trim().is_empty() && (used.contains(&key) || !known.contains(&key))
            })
            .map(|(key, value)| (key.clone(), value.trim().to_owned()))
            .collect();
        UpsertEnvironmentRequest {
            name: self.name.trim().into(),
            kind: self.kind.clone(),
            config: Some(config),
            url: some(&self.url),
            health_path: some(&self.health_path),
            registry_id: self.registry_id.clone(),
            protected: Some(self.protected),
            auto_promote: Some(self.auto_promote),
            position: None,
        }
    }

    /// What the server may call the fields that are on the form.
    pub fn names(&self) -> Vec<Names> {
        ["name", "kind", "url", "healthPath", "protected", "autoPromote"]
            .map(Names::of)
            .into_iter()
            .chain([Names::of("registryId").or("registry")])
            .chain(in_use(&self.kind, &self.config).map(|s| Names::exactly(&field(s.key))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(kind: &str, config: &[(&str, &str)]) -> Draft {
        Draft {
            name: "staging".into(),
            kind: kind.into(),
            config: config.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            ..Default::default()
        }
    }

    fn wrong(draft: &Draft) -> Vec<String> {
        draft.errors().into_keys().collect()
    }

    #[test]
    fn a_deployer_says_what_it_needs() {
        assert!(wrong(&draft("github_actions", &[])).is_empty());
        assert_eq!(wrong(&draft("gitops_flux", &[])), ["config.path"]);
        assert_eq!(
            wrong(&draft("gitops_flux", &[("path", "a.yaml"), ("strategy", "yaml_path")])),
            ["config.yaml_path"]
        );
        assert_eq!(
            wrong(&draft("jenkins", &[("url", "jenkins"), ("job", "x")])),
            ["config.token_secret", "config.url", "config.user_secret"]
        );
        assert_eq!(
            wrong(&draft("docker_local", &[("env", "[1]"), ("port", "80a")])).len(),
            2
        );
    }

    #[test]
    fn a_health_check_needs_an_address() {
        let mut draft = draft("github_actions", &[]);
        draft.health_path = "/health".into();
        assert_eq!(wrong(&draft), ["url"]);
        draft.url = "https://staging.example.com".into();
        assert!(wrong(&draft).is_empty());
        draft.health_path = "health".into();
        assert_eq!(wrong(&draft), ["healthPath"]);
    }

    #[test]
    fn accepted_rules_are_rules() {
        let with = |rules: &str| draft("github_actions", &[("inspect", "gate"), ("inspect_ignore", rules)]);
        assert!(wrong(&with("binary.no_pie, image.*")).is_empty());
        assert_eq!(wrong(&with("binary.no_pie, No Pie")), ["config.inspect_ignore"]);
    }

    #[test]
    fn only_what_means_something_is_sent() {
        let draft = draft(
            "github_actions",
            &[
                ("workflow", " deploy.yml "),
                ("ref", " "),
                ("inspect_fail_on", "low"),
                ("brand_new", "1"),
            ],
        );
        let request = draft.request();
        let config = request.config.unwrap();
        assert_eq!(config.keys().collect::<Vec<_>>(), ["brand_new", "workflow"]);
        assert_eq!(config["workflow"], "deploy.yml");
        assert_eq!((request.position, request.url), (None, None));
    }

    #[test]
    fn a_field_is_on_the_part_that_shows_it() {
        for (field, part) in [
            ("name", Part::Stage),
            ("kind", Part::Deployer),
            ("config.path", Part::Deployer),
            ("config.timeout_seconds", Part::Deployer),
            ("config.inspect_ignore", Part::Checks),
            ("healthPath", Part::Checks),
        ] {
            assert_eq!(Part::of(field), part, "{field}");
        }
    }
}
