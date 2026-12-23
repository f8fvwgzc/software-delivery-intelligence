//! A registry as it is typed: the kinds there are, what is wrong, and what is sent.

use sdi_client::models::{Registry, UpsertRegistryRequest, humanize};

use sdi_ui::refusal::{Errors, Names};

pub struct Kind {
    pub kind: &'static str,
    pub label: &'static str,
    /// Its host where all accounts share one.
    pub host: &'static str,
    pub host_example: &'static str,
    pub namespace_example: &'static str,
    /// How it can be signed in to, the usual way first.
    pub auth: &'static [&'static str],
}

/// The kinds of CONTRACT.md §22. The last one stands for those of a newer server.
pub const KINDS: &[Kind] = &[
    Kind {
        kind: "ghcr",
        label: "GitHub Container Registry",
        host: "ghcr.io",
        host_example: "ghcr.io",
        namespace_example: "acme",
        auth: &["github_token", "secret"],
    },
    Kind {
        kind: "dockerhub",
        label: "Docker Hub",
        host: "docker.io",
        host_example: "docker.io",
        namespace_example: "acme",
        auth: &["secret"],
    },
    Kind {
        kind: "acr",
        label: "Azure Container Registry",
        host: "",
        host_example: "acme.azurecr.io",
        namespace_example: "services",
        auth: &["oidc", "secret"],
    },
    Kind {
        kind: "ecr",
        label: "Amazon ECR",
        host: "",
        host_example: "123456789012.dkr.ecr.eu-west-1.amazonaws.com",
        namespace_example: "services",
        auth: &["oidc", "secret"],
    },
    Kind {
        kind: "gar",
        label: "Google Artifact Registry",
        host: "",
        host_example: "europe-west1-docker.pkg.dev",
        namespace_example: "my-project/containers",
        auth: &["oidc", "secret"],
    },
    Kind {
        kind: "generic",
        label: "Another registry",
        host: "",
        host_example: "registry.example.com",
        namespace_example: "acme",
        auth: &["secret"],
    },
];

pub fn kind(kind: &str) -> &'static Kind {
    KINDS.iter().find(|k| k.kind == kind).unwrap_or(&KINDS[KINDS.len() - 1])
}

pub fn auth_label(auth: &str) -> String {
    match auth {
        "github_token" => "GitHub token".into(),
        "oidc" => "OIDC".into(),
        "secret" => "Two secrets".into(),
        other => humanize(other),
    }
}

pub fn auth_hint(auth: &str) -> &'static str {
    match auth {
        "github_token" => "The token GitHub gives to each workflow. There is nothing to set up.",
        "oidc" => "The cloud trusts the identity of the workflow. No credentials are stored.",
        "secret" => "A user and a password, each kept as a secret of the workspace.",
        _ => "",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub name: String,
    pub kind: String,
    pub host: String,
    pub namespace: String,
    pub auth: String,
    pub username_secret: String,
    pub password_secret: String,
    pub is_default: bool,
}

impl Default for Draft {
    fn default() -> Self {
        let first = &KINDS[0];
        Self {
            name: String::new(),
            kind: first.kind.into(),
            host: first.host.into(),
            namespace: String::new(),
            auth: first.auth[0].into(),
            username_secret: String::new(),
            password_secret: String::new(),
            is_default: false,
        }
    }
}

/// The host without what a copied address has around it.
fn clean_host(host: &str) -> &str {
    let host = host.trim();
    let host = host
        .strip_prefix("https://")
        .or(host.strip_prefix("http://"))
        .unwrap_or(host);
    host.trim_end_matches('/')
}

impl Draft {
    pub fn of(registry: &Registry) -> Self {
        Self {
            name: registry.name.clone(),
            kind: registry.kind.clone(),
            host: registry.host.clone(),
            namespace: registry.namespace.clone(),
            auth: registry.auth.clone(),
            username_secret: registry.username_secret.clone().unwrap_or_default(),
            password_secret: registry.password_secret.clone().unwrap_or_default(),
            is_default: registry.is_default,
        }
    }

    /// Another kind brings its own host and a way to sign in that it knows.
    pub fn switch(&mut self, to: &'static Kind) {
        let before = kind(&self.kind);
        if !to.host.is_empty() {
            self.host = to.host.into();
        } else if self.host == before.host {
            self.host.clear();
        }
        if !to.auth.contains(&self.auth.as_str()) {
            self.auth = to.auth[0].into();
        }
        self.kind = to.kind.into();
    }

    pub fn errors(&self) -> Errors {
        let mut errors = Errors::new();
        let mut say = |wrong: bool, field: &str, words: &'static str| {
            if wrong {
                errors.insert(field.into(), words.into());
            }
        };
        let host = clean_host(&self.host);
        say(self.name.trim().is_empty(), "name", "Give it a name.");
        say(host.is_empty(), "host", "Enter its host, such as ghcr.io.");
        say(host.contains(char::is_whitespace), "host", "A host has no spaces.");
        say(
            self.namespace.trim().is_empty(),
            "namespace",
            "Enter the organization, user or project images go under.",
        );
        if self.auth == "secret" {
            say(
                self.username_secret.is_empty(),
                "usernameSecret",
                "Choose the secret that holds the user.",
            );
            say(
                self.password_secret.is_empty(),
                "passwordSecret",
                "Choose the secret that holds the password.",
            );
        }
        errors
    }

    pub fn request(&self) -> UpsertRegistryRequest {
        let secret = |name: &str| Some(name.to_owned()).filter(|name| self.auth == "secret" && !name.is_empty());
        UpsertRegistryRequest {
            name: self.name.trim().into(),
            kind: self.kind.clone(),
            host: Some(clean_host(&self.host).into()),
            namespace: Some(self.namespace.trim().trim_matches('/').into()),
            auth: Some(self.auth.clone()),
            username_secret: secret(&self.username_secret),
            password_secret: secret(&self.password_secret),
            is_default: Some(self.is_default),
        }
    }

    pub fn names() -> Vec<Names> {
        let plain = [
            "name",
            "kind",
            "host",
            "namespace",
            "auth",
            "usernameSecret",
            "passwordSecret",
        ];
        plain
            .map(Names::of)
            .into_iter()
            .chain([Names::of("isDefault").or("default")])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_brings_its_host_and_its_way_in() {
        let mut draft = Draft::default();
        draft.switch(kind("ecr"));
        assert_eq!((draft.host.as_str(), draft.auth.as_str()), ("", "oidc"));
        draft.host = "1.dkr.ecr.eu-west-1.amazonaws.com".into();
        draft.auth = "secret".into();
        draft.switch(kind("gar"));
        assert_eq!(draft.host, "1.dkr.ecr.eu-west-1.amazonaws.com", "what was typed stays");
        assert_eq!(draft.auth, "secret");
        draft.switch(kind("ghcr"));
        assert_eq!(draft.host, "ghcr.io");
    }

    #[test]
    fn what_is_sent_is_clean() {
        let draft = Draft {
            name: " Images ".into(),
            host: "https://ghcr.io/".into(),
            namespace: "/acme/".into(),
            username_secret: "LEFT_OVER".into(),
            ..Default::default()
        };
        let request = draft.request();
        assert_eq!(request.name, "Images");
        assert_eq!(request.host.as_deref(), Some("ghcr.io"));
        assert_eq!(request.namespace.as_deref(), Some("acme"));
        assert_eq!(request.username_secret, None, "a token needs no secret");
    }

    #[test]
    fn secrets_are_needed_to_sign_in_with_them() {
        let draft = Draft {
            name: "a".into(),
            namespace: "acme".into(),
            auth: "secret".into(),
            ..Default::default()
        };
        let errors = draft.errors();
        assert_eq!(errors.keys().collect::<Vec<_>>(), ["passwordSecret", "usernameSecret"]);
        assert_eq!(Draft::default().errors().len(), 2);
    }
}
