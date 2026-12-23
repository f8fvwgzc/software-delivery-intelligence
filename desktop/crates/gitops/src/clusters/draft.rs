//! A cluster as it is typed.

use std::collections::BTreeMap;

use sdi_client::models::{Cluster, UpsertClusterRequest};

use crate::editor::is_label;
use crate::refusal::Fields;

/// What the service calls the fields.
pub const FIELDS: Fields = &[
    ("name", &["name"]),
    ("secret", &["kubeconfig_secret"]),
    ("context", &["context"]),
    ("default", &["default_namespace"]),
    ("namespaces", &["namespaces"]),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub name: String,
    /// The name of the secret, never what is in it.
    pub secret: String,
    pub context: String,
    pub default: String,
    /// With commas or spaces between them.
    pub namespaces: String,
}

impl Draft {
    pub fn of(cluster: &Cluster) -> Self {
        Self {
            name: cluster.name.clone(),
            secret: cluster.kubeconfig_secret.clone(),
            context: cluster.context.clone().unwrap_or_default(),
            default: cluster.default_namespace.clone().unwrap_or_default(),
            namespaces: cluster.namespaces.join(", "),
        }
    }

    fn namespaces(&self) -> Vec<String> {
        let split = self.namespaces.split(|c: char| c == ',' || c.is_whitespace());
        split.filter(|n| !n.is_empty()).map(ToOwned::to_owned).collect()
    }

    /// What cannot be sent, by field.
    pub fn errors(&self) -> BTreeMap<&'static str, String> {
        let mut errors = BTreeMap::new();
        let name = self.name.trim();
        if name.is_empty() {
            errors.insert("name", "Give it a name.".into());
        } else if !is_label(name, 63) {
            errors.insert("name", "Lowercase letters, digits and dashes, at most 63.".into());
        }
        if self.secret.is_empty() {
            errors.insert("secret", "Choose the secret with its kubeconfig, or store one.".into());
        }
        let default = self.default.trim();
        if !default.is_empty() && !is_label(default, 63) {
            errors.insert("default", "Lowercase letters, digits and dashes, at most 63.".into());
        }
        if let Some(wrong) = self.namespaces().iter().find(|n| !is_label(n, 63)) {
            errors.insert("namespaces", format!("{wrong} is no name of a namespace."));
        }
        errors
    }

    pub fn request(&self) -> UpsertClusterRequest {
        let some = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
        UpsertClusterRequest {
            name: self.name.trim().to_owned(),
            kubeconfig_secret: self.secret.clone(),
            context: some(&self.context),
            default_namespace: some(&self.default),
            namespaces: Some(self.namespaces()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cluster_reads_back_the_same() {
        let cluster = Cluster {
            name: "staging".into(),
            kubeconfig_secret: "STAGING_KUBECONFIG".into(),
            default_namespace: Some("apps".into()),
            namespaces: vec!["apps".into(), "shop".into()],
            ..Default::default()
        };
        let draft = Draft::of(&cluster);
        assert!(draft.errors().is_empty());
        let request = draft.request();
        assert_eq!(
            request.namespaces.as_deref(),
            Some(&["apps".to_owned(), "shop".to_owned()][..])
        );
        assert_eq!(request.context, None);
        assert_eq!(request.kubeconfig_secret, "STAGING_KUBECONFIG");
    }

    #[test]
    fn mistakes_are_named() {
        let draft = Draft {
            name: "Staging".into(),
            namespaces: "apps,  my_shop".into(),
            ..Draft::default()
        };
        let errors = draft.errors();
        assert_eq!(
            errors.keys().copied().collect::<Vec<_>>(),
            ["name", "namespaces", "secret"]
        );
        assert!(
            errors
                .get("namespaces")
                .is_some_and(|words| words.starts_with("my_shop "))
        );
    }
}
