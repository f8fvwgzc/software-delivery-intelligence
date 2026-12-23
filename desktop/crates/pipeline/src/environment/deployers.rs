//! What each deployer is called and what it can be told: the config keys of CONTRACT.md §22, in the
//! order a person fills them in.

use std::collections::BTreeMap;

use sdi_client::models::humanize;

/// The settings of an environment's deployer as the API keeps them.
pub type Config = BTreeMap<String, String>;

/// One of a few values of a setting.
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
    /// What it does.
    pub hint: &'static str,
}

pub enum Control {
    Text,
    Number,
    /// The name of a workspace secret.
    Secret,
    /// The first one holds when nothing is chosen.
    Choice(&'static [Choice]),
    /// A JSON object.
    Json,
    /// An application of this project.
    Application,
}

/// One key of the config.
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub control: Control,
    pub placeholder: &'static str,
    pub hint: &'static str,
    pub required: fn(&Config) -> bool,
    /// It means nothing unless this holds for what was chosen before it.
    pub when: fn(&Config) -> bool,
}

pub struct Deployer {
    pub kind: &'static str,
    pub label: &'static str,
    /// What SDI does with it.
    pub hint: &'static str,
    pub settings: &'static [Setting],
}

const YES: fn(&Config) -> bool = |_| true;
const NO: fn(&Config) -> bool = |_| false;

const fn text(key: &'static str, label: &'static str, placeholder: &'static str, hint: &'static str) -> Setting {
    Setting {
        key,
        label,
        control: Control::Text,
        placeholder,
        hint,
        required: NO,
        when: YES,
    }
}

const fn number(key: &'static str, label: &'static str, placeholder: &'static str, hint: &'static str) -> Setting {
    Setting {
        control: Control::Number,
        ..text(key, label, placeholder, hint)
    }
}

const fn secret(key: &'static str, label: &'static str, hint: &'static str) -> Setting {
    Setting {
        control: Control::Secret,
        ..text(key, label, "", hint)
    }
}

const fn needed(setting: Setting) -> Setting {
    Setting {
        required: YES,
        ..setting
    }
}

fn is(config: &Config, key: &str, value: &str) -> bool {
    config.get(key).is_some_and(|v| v == value)
}

/// Both GitOps controllers are told the same: SDI edits the repository, the controller follows it.
const GITOPS: &[Setting] = &[
    text("repo", "Repository", "owner/name", "This project's when empty."),
    text("branch", "Branch", "main", "The default one when empty."),
    needed(text(
        "path",
        "File",
        "apps/api/kustomization.yaml",
        "The file that pins the image tag.",
    )),
    Setting {
        control: Control::Choice(&[
            Choice {
                value: "kustomize_image",
                label: "Kustomize image",
                hint: "Sets newTag under images in a kustomization.yaml.",
            },
            Choice {
                value: "helm_values",
                label: "Helm values",
                hint: "Sets the tag at a path in a values file.",
            },
            Choice {
                value: "yaml_path",
                label: "YAML path",
                hint: "Sets the value at a path in any YAML file.",
            },
        ]),
        ..text("strategy", "What changes in it", "", "")
    },
    Setting {
        required: |config| is(config, "strategy", "yaml_path"),
        when: |config| is(config, "strategy", "yaml_path") || is(config, "strategy", "helm_values"),
        ..text(
            "yaml_path",
            "Path of the tag",
            "image.tag",
            "Where the tag is in the file.",
        )
    },
    Setting {
        control: Control::Choice(&[
            Choice {
                value: "pull_request",
                label: "Pull request",
                hint: "Opens a pull request and waits for the merge.",
            },
            Choice {
                value: "commit",
                label: "Commit",
                hint: "Commits straight to the branch.",
            },
        ]),
        ..text("mode", "How", "", "")
    },
];

pub const DEPLOYERS: &[Deployer] = &[
    Deployer {
        kind: "github_actions",
        label: "GitHub Actions",
        hint: "Starts the deploy workflow and follows that run to its end.",
        settings: &[
            text(
                "workflow",
                "Workflow",
                "deploy.yml",
                "It needs workflow_dispatch with environment, image, digest and version.",
            ),
            text("ref", "Branch or tag", "main", "The default branch when empty."),
        ],
    },
    Deployer {
        kind: "sdi_gitops",
        label: "SDI application",
        hint: "Syncs an application of this project with the image and waits until it is healthy.",
        settings: &[needed(Setting {
            control: Control::Application,
            ..text("application", "Application", "", "")
        })],
    },
    Deployer {
        kind: "gitops_argocd",
        label: "Argo CD",
        hint: "Sets the image tag in the GitOps repository; Argo CD follows it.",
        settings: GITOPS,
    },
    Deployer {
        kind: "gitops_flux",
        label: "Flux",
        hint: "Sets the image tag in the GitOps repository; Flux follows it.",
        settings: GITOPS,
    },
    Deployer {
        kind: "jenkins",
        label: "Jenkins",
        hint: "Starts a build with parameters and waits for it.",
        settings: &[
            needed(text("url", "Address of Jenkins", "https://jenkins.example.com", "")),
            needed(text("job", "Job", "deploy-api", "")),
            needed(secret("user_secret", "User", "The secret that holds the user.")),
            needed(secret(
                "token_secret",
                "API token",
                "The secret that holds the user's token.",
            )),
        ],
    },
    Deployer {
        kind: "azure_devops",
        label: "Azure DevOps",
        hint: "Runs a pipeline of Azure Pipelines and waits for it.",
        settings: &[
            needed(text("organization", "Organization", "acme", "")),
            needed(text("project", "Project", "platform", "")),
            needed(number("pipeline_id", "Pipeline id", "42", "")),
            needed(secret(
                "pat_secret",
                "Access token",
                "The secret that holds a token which may run pipelines.",
            )),
        ],
    },
    Deployer {
        kind: "webhook",
        label: "Webhook",
        hint: "Sends a signed POST with the release; a 2xx answer is success.",
        settings: &[
            needed(text("url", "Address", "https://deploy.example.com/hooks/sdi", "")),
            needed(secret(
                "secret",
                "Signing secret",
                "Signs the body as HMAC-SHA256 in X-SDI-Signature-256.",
            )),
        ],
    },
    Deployer {
        kind: "docker_local",
        label: "Local Docker",
        hint: "Runs the image on the server's own Docker. For development only.",
        settings: &[
            number("port", "Port", "8080", "The port of the host it answers on."),
            Setting {
                control: Control::Json,
                ..text(
                    "env",
                    "Environment variables",
                    "{\"LOG_LEVEL\": \"debug\"}",
                    "A JSON object of names and values.",
                )
            },
        ],
    },
];

/// Every deployer can be told how long to wait.
pub const TIMEOUT: Setting = number(
    "timeout_seconds",
    "Deploy within (seconds)",
    "",
    "Gives up when the deployer takes longer.",
);

/// What a field shows while it is empty. For the time to deploy that is what the server waits then
/// (`default_timeout_seconds` of the execution service).
pub fn placeholder(kind: &str, setting: &Setting) -> &'static str {
    match kind {
        _ if setting.key != TIMEOUT.key => setting.placeholder,
        "github_actions" | "gitops_flux" | "gitops_argocd" | "jenkins" | "azure_devops" => "1800",
        "webhook" => "30",
        "sdi_gitops" | "docker_local" => "600",
        _ => setting.placeholder,
    }
}

fn inspecting(config: &Config) -> bool {
    is(config, "inspect", "report") || is(config, "inspect", "gate")
}

/// What is checked before and after a deployment, whoever deploys (CONTRACT.md §22.1).
pub const CHECKS: &[Setting] = &[
    Setting {
        control: Control::Choice(&[
            Choice {
                value: "off",
                label: "Off",
                hint: "Deploys without reading the image.",
            },
            Choice {
                value: "report",
                label: "Report",
                hint: "Reads the image before the deploy and says what ships. Never stops a run.",
            },
            Choice {
                value: "gate",
                label: "Gate",
                hint: "Reads the image before the deploy and stops the run on findings.",
            },
        ]),
        ..text("inspect", "Image inspection", "", "")
    },
    Setting {
        control: Control::Choice(&[
            Choice {
                value: "high",
                label: "High and critical",
                hint: "",
            },
            Choice {
                value: "critical",
                label: "Critical only",
                hint: "",
            },
            Choice {
                value: "medium",
                label: "Medium and above",
                hint: "",
            },
            Choice {
                value: "low",
                label: "Low and above",
                hint: "",
            },
            Choice {
                value: "info",
                label: "Every finding",
                hint: "",
            },
        ]),
        when: |config| is(config, "inspect", "gate"),
        ..text("inspect_fail_on", "Stops at", "", "")
    },
    Setting {
        when: inspecting,
        ..text(
            "inspect_ignore",
            "Accepted rules",
            "binary.no_pie, image.*",
            "Rules or families of rules that are fine here, with commas.",
        )
    },
    number(
        "health_timeout_seconds",
        "Healthy within (seconds)",
        "120",
        "Fails the run when it takes longer.",
    ),
];

pub fn deployer(kind: &str) -> Option<&'static Deployer> {
    DEPLOYERS.iter().find(|d| d.kind == kind)
}

/// A deployer of a newer server, or a typing error in `.sdi.yml`, still has a name.
pub fn label(kind: &str) -> String {
    deployer(kind).map_or_else(|| humanize(kind), |d| d.label.into())
}

/// Every setting a deployer can have, the common ones last.
pub fn settings(kind: &str) -> impl Iterator<Item = &'static Setting> {
    let own = deployer(kind).map_or(&[][..], |d| d.settings);
    own.iter().chain(std::iter::once(&TIMEOUT)).chain(CHECKS)
}

/// Those that mean something for what was chosen.
pub fn in_use(kind: &str, config: &Config) -> impl Iterator<Item = &'static Setting> {
    settings(kind).filter(|setting| (setting.when)(config))
}

/// A setting as words: the label of a choice, or the value.
pub fn value_label(setting: &Setting, value: &str) -> String {
    let Control::Choice(choices) = &setting.control else {
        return value.into();
    };
    choices
        .iter()
        .find(|c| c.value == value)
        .map_or_else(|| value.into(), |c| c.label.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(pairs: &[(&str, &str)]) -> Config {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    fn keys(kind: &str, pairs: &[(&str, &str)]) -> Vec<&'static str> {
        in_use(kind, &config(pairs)).map(|s| s.key).collect()
    }

    #[test]
    fn a_setting_shows_when_it_means_something() {
        assert_eq!(
            keys("gitops_flux", &[]),
            [
                "repo",
                "branch",
                "path",
                "strategy",
                "mode",
                "timeout_seconds",
                "inspect",
                "health_timeout_seconds"
            ]
        );
        assert!(keys("gitops_flux", &[("strategy", "helm_values")]).contains(&"yaml_path"));
        let gate = keys("webhook", &[("inspect", "gate")]);
        assert!(gate.contains(&"inspect_fail_on") && gate.contains(&"inspect_ignore"));
        let report = keys("webhook", &[("inspect", "report")]);
        assert!(!report.contains(&"inspect_fail_on") && report.contains(&"inspect_ignore"));
    }

    #[test]
    fn a_kind_of_a_newer_server_has_a_name_and_the_common_settings() {
        assert_eq!(label("nomad_job"), "Nomad job");
        assert_eq!(
            keys("nomad_job", &[]),
            ["timeout_seconds", "inspect", "health_timeout_seconds"]
        );
    }

    #[test]
    fn the_time_to_deploy_shows_what_the_server_waits() {
        assert!(DEPLOYERS.iter().all(|d| !placeholder(d.kind, &TIMEOUT).is_empty()));
        assert_eq!(placeholder("webhook", &TIMEOUT), "30");
        assert_eq!(placeholder("nomad_job", &TIMEOUT), "");
    }

    #[test]
    fn a_choice_is_shown_by_its_label() {
        let strategy = settings("gitops_argocd").find(|s| s.key == "strategy").unwrap();
        assert_eq!(value_label(strategy, "helm_values"), "Helm values");
        assert_eq!(value_label(strategy, "new"), "new");
        assert_eq!(value_label(&TIMEOUT, "60"), "60");
    }
}
