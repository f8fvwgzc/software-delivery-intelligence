//! An application as it is typed: checked before it is sent, so most mistakes never need the server.

use std::collections::BTreeMap;

use sdi_client::models::{Application, ApplicationSourceInput, SourceType, SyncPolicyInput, UpsertApplicationRequest};

use crate::refusal::Fields;
use crate::source::is_owner_and_name;

/// What the service calls the fields. "cluster X only manages …" is about the whole on purpose: the
/// message names the cluster and the namespaces.
pub const FIELDS: Fields = &[
    ("name", &["name"]),
    ("cluster", &["cluster_id"]),
    ("namespace", &["namespace"]),
    ("repo", &["source.repo"]),
    ("revision", &["source.revision"]),
    ("path", &["source.path"]),
    ("kind", &["source.type"]),
    ("images", &["source.kustomize_images"]),
    ("release", &["source.helm_release_name"]),
    ("files", &["source.helm_value_files"]),
    ("parameters", &["source.helm_parameters"]),
    ("retries", &["sync_policy.retry_limit"]),
];

const MAX_RETRIES: i64 = 10;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    pub cluster: String,
    pub namespace: String,
    pub repo: String,
    pub revision: String,
    pub path: String,
    /// `None`: the service finds out from what is in the folder.
    pub kind: Option<SourceType>,
    pub recurse: bool,
    /// One on each line, as the next three.
    pub images: String,
    pub release: String,
    pub files: String,
    pub parameters: String,
    pub automated: bool,
    pub self_heal: bool,
    pub prune: bool,
    pub create_namespace: bool,
    pub retries: String,
}

/// A name Kubernetes takes: lowercase letters, digits and dashes.
pub fn is_label(name: &str, most: usize) -> bool {
    let end = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    !name.is_empty()
        && name.len() <= most
        && name.starts_with(end)
        && name.ends_with(end)
        && name.chars().all(|c| end(c) || c == '-')
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty())
}

fn text(field: &Option<String>) -> String {
    field.clone().unwrap_or_default()
}

impl Draft {
    /// A new one creates its namespace: without it the first sync fails where there is none.
    pub fn new() -> Self {
        Self {
            create_namespace: true,
            ..Self::default()
        }
    }

    pub fn of(application: &Application) -> Self {
        let (source, policy) = (&application.source, &application.sync_policy);
        let parameters: Vec<String> = source.helm_parameters.iter().map(|(k, v)| format!("{k}={v}")).collect();
        Self {
            name: application.name.clone(),
            cluster: application.cluster_id.clone(),
            namespace: text(&application.namespace),
            repo: text(&source.repo),
            revision: text(&source.revision),
            path: text(&source.path),
            kind: source.r#type.filter(|kind| *kind != SourceType::Unrecognized),
            recurse: source.recurse,
            images: source.kustomize_images.join("\n"),
            release: text(&source.helm_release_name),
            files: source.helm_value_files.join("\n"),
            parameters: parameters.join("\n"),
            automated: policy.automated,
            self_heal: policy.self_heal,
            prune: policy.prune,
            create_namespace: policy.create_namespace,
            retries: Some(policy.retry_limit)
                .filter(|n| *n > 0)
                .map(|n| n.to_string())
                .unwrap_or_default(),
        }
    }

    /// Whether the fields of one way to render are asked for: its own, and none where the service
    /// finds out by itself, unless something is set there already.
    pub fn asks_for(&self, kind: SourceType) -> bool {
        let set = match kind {
            SourceType::Kustomize => !self.images.trim().is_empty(),
            SourceType::Helm => [&self.release, &self.files, &self.parameters]
                .iter()
                .any(|text| !text.trim().is_empty()),
            _ => false,
        };
        self.kind == Some(kind) || (self.kind.is_none() && set)
    }

    fn folder(&self) -> String {
        self.path.trim().trim_matches('/').to_owned()
    }

    /// What cannot be sent, by field.
    pub fn errors(&self) -> BTreeMap<&'static str, &'static str> {
        let mut errors = BTreeMap::new();
        let mut check = |field, ok: bool, words| {
            if !ok {
                errors.insert(field, words);
            }
        };
        let name = self.name.trim();
        check("name", !name.is_empty(), "Give it a name.");
        check(
            "name",
            name.is_empty() || is_label(name, 53),
            "Lowercase letters, digits and dashes, at most 53.",
        );
        check("cluster", !self.cluster.is_empty(), "Choose the cluster it goes to.");
        let namespace = self.namespace.trim();
        check(
            "namespace",
            namespace.is_empty() || is_label(namespace, 63),
            "Lowercase letters, digits and dashes, at most 63.",
        );
        let repo = self.repo.trim();
        check(
            "repo",
            repo.is_empty() || is_owner_and_name(repo),
            "Write it as owner/name.",
        );
        check(
            "revision",
            !self.revision.trim().contains(char::is_whitespace),
            "A branch, a tag or a commit, without spaces.",
        );
        let inside = !self.folder().split('/').any(|part| part == "..");
        check("path", inside, "It has to stay inside the repository.");
        if self.asks_for(SourceType::Kustomize) {
            let ok = lines(&self.images).all(|line| !line.contains(char::is_whitespace));
            check("images", ok, "One image on each line, without spaces.");
        }
        if self.asks_for(SourceType::Helm) {
            let release = self.release.trim();
            check(
                "release",
                release.is_empty() || is_label(release, 53),
                "Lowercase letters, digits and dashes, at most 53.",
            );
            let ok =
                lines(&self.parameters).all(|line| line.split_once('=').is_some_and(|(key, _)| !key.trim().is_empty()));
            check("parameters", ok, "Write each as name=value.");
        }
        if self.automated {
            let retries = self.retries.trim();
            let ok = retries.is_empty() || retries.parse().is_ok_and(|n: i64| (1..=MAX_RETRIES).contains(&n));
            check("retries", ok, "A number from 1 to 10.");
        }
        errors
    }

    /// Everything, also what is not shown: the service replaces the whole application with it.
    pub fn request(&self, project: &str) -> UpsertApplicationRequest {
        let some = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
        let all = |text: &str| lines(text).map(ToOwned::to_owned).collect::<Vec<_>>();
        let parameters = lines(&self.parameters)
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
            .collect();
        UpsertApplicationRequest {
            project_id: project.to_owned(),
            name: self.name.trim().to_owned(),
            cluster_id: self.cluster.clone(),
            namespace: some(&self.namespace),
            source: Some(ApplicationSourceInput {
                repo: some(&self.repo),
                revision: some(&self.revision),
                path: some(&self.folder()),
                r#type: self.kind,
                recurse: Some(self.recurse),
                kustomize_images: Some(all(&self.images)),
                helm_release_name: some(&self.release),
                helm_value_files: Some(all(&self.files)),
                helm_parameters: Some(parameters),
            }),
            sync_policy: Some(SyncPolicyInput {
                automated: Some(self.automated),
                self_heal: Some(self.self_heal),
                prune: Some(self.prune),
                create_namespace: Some(self.create_namespace),
                retry_limit: Some(self.retries.trim().parse().unwrap_or(0)),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Draft {
        Draft {
            name: "web".into(),
            cluster: "c1".into(),
            ..Draft::new()
        }
    }

    #[test]
    fn a_name_and_a_cluster_are_enough() {
        assert_eq!(good().errors(), BTreeMap::new());
        let errors = Draft::new().errors();
        assert_eq!(errors.keys().copied().collect::<Vec<_>>(), ["cluster", "name"]);
        assert!(is_label("web-2", 5) && !is_label("web-2", 4) && !is_label("-web", 9) && !is_label("Web", 9));
    }

    #[test]
    fn mistakes_are_found_before_they_are_sent() {
        let draft = Draft {
            name: "Web".into(),
            namespace: "my_shop".into(),
            repo: "web".into(),
            revision: "my branch".into(),
            path: "deploy/../..".into(),
            automated: true,
            retries: "11".into(),
            kind: Some(SourceType::Helm),
            parameters: "replicas".into(),
            ..good()
        };
        let errors = draft.errors();
        let fields: Vec<_> = errors.keys().copied().collect();
        assert_eq!(
            fields,
            ["name", "namespace", "parameters", "path", "repo", "retries", "revision"]
        );
        // What another kind asks for is not looked at.
        let draft = Draft {
            kind: Some(SourceType::Directory),
            parameters: "replicas".into(),
            ..good()
        };
        assert!(draft.errors().is_empty());
    }

    #[test]
    fn a_request_has_everything_and_reads_back_the_same() {
        let draft = Draft {
            path: "/deploy/web/".into(),
            files: "values.yaml\n\n values-prod.yaml ".into(),
            parameters: "image.tag = 1.4.2\nurl=https://a.test/?b=c".into(),
            ..good()
        };
        let request = draft.request("p1");
        let source = request.source.unwrap_or_default();
        assert_eq!(source.path.as_deref(), Some("deploy/web"));
        assert_eq!(source.helm_value_files.unwrap_or_default().len(), 2);
        let parameters = source.helm_parameters.unwrap_or_default();
        assert_eq!(parameters.get("url").map(String::as_str), Some("https://a.test/?b=c"));
        assert_eq!(parameters.get("image.tag").map(String::as_str), Some("1.4.2"));
        assert_eq!(request.namespace, None);
        let policy = request.sync_policy.unwrap_or_default();
        assert_eq!((policy.create_namespace, policy.retry_limit), (Some(true), Some(0)));
    }

    #[test]
    fn hidden_settings_show_when_there_are_some() {
        let mut draft = good();
        assert!(!draft.asks_for(SourceType::Helm));
        draft.files = "values.yaml".into();
        assert!(draft.asks_for(SourceType::Helm));
        draft.kind = Some(SourceType::Kustomize);
        assert!(!draft.asks_for(SourceType::Helm) && draft.asks_for(SourceType::Kustomize));
    }
}
