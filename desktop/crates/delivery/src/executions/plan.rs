//! The plan of an execution somebody writes by hand: which actions there are, what each needs, and
//! which tool runs it.

use sdi_client::models::{Adapter, PlanStep};

/// The actions with the permissions they need (CONTRACT.md §5.3).
pub const ACTIONS: [(&str, &[&str]); 22] = [
    ("repo.read", &["repository:read"]),
    ("repo.analyze", &["repository:read"]),
    ("repo.checkout", &["repository:read"]),
    ("repo.open_pull_request", &["repository:write"]),
    ("deps.install", &[]),
    ("tests.run_local", &[]),
    ("docs.generate", &["repository:read"]),
    ("container.build", &["container:build"]),
    ("container.run", &["container:run"]),
    ("env.create_temporary", &["environment:write"]),
    ("env.destroy_temporary", &["environment:write"]),
    ("deploy.staging", &["deploy:staging"]),
    ("deploy.production", &["deploy:production"]),
    ("db.create_temporary", &["database:write"]),
    ("db.migrate_production", &["database:write"]),
    ("db.destroy_production", &["database:write"]),
    ("backup.restore_production", &["database:write"]),
    ("cloud.create_dev_resource", &["cloud:write"]),
    ("cloud.modify_resource", &["cloud:write"]),
    ("resource.delete", &["cloud:write"]),
    ("firewall.modify", &["cloud:write"]),
    ("secrets.rotate", &["secrets:write"]),
];

/// What a new plan starts with. The simulated identity may not run containers, so this rehearsal
/// shows an approval and a failure too.
pub const TEMPLATE: [(&str, &str, &[usize]); 6] = [
    ("Read the repository", "repo.read", &[]),
    ("Analyze the repository", "repo.analyze", &[0]),
    ("Install the dependencies", "deps.install", &[1]),
    ("Build the image", "container.build", &[2]),
    ("Run the tests", "tests.run_local", &[2]),
    ("Run the container", "container.run", &[3, 4]),
];

/// A step as it is written: its place in the plan is its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub action: &'static str,
    /// Places of earlier steps that have to succeed first. Only earlier ones, so there is no circle.
    pub after: Vec<usize>,
}

/// The tool that runs an action when the execution runs with `runtime`: this one if it can, or the
/// other one that touches something.
fn tool(runtime: Adapter, action: &str) -> Option<Adapter> {
    const DOCKER: [&str; 7] = [
        "repo.checkout",
        "container.build",
        "container.run",
        "tests.run_local",
        "env.create_temporary",
        "env.destroy_temporary",
        "deps.install",
    ];
    const GITHUB: [&str; 2] = ["repo.checkout", "repo.open_pull_request"];
    let can = |adapter: Adapter| match adapter {
        Adapter::Docker => DOCKER.contains(&action),
        Adapter::Github => GITHUB.contains(&action),
        _ => false,
    };
    if runtime == Adapter::Simulated {
        return Some(runtime);
    }
    [runtime, Adapter::Docker, Adapter::Github]
        .into_iter()
        .find(|adapter| can(*adapter))
}

/// The actions that only a dry run can do, each once.
pub fn impossible(runtime: Adapter, steps: &[Draft]) -> Vec<&'static str> {
    let mut list: Vec<&'static str> = Vec::new();
    for step in steps {
        if tool(runtime, step.action).is_none() && !list.contains(&step.action) {
            list.push(step.action);
        }
    }
    list
}

/// `Run the tests` → `run-the-tests`.
fn key(title: &str) -> String {
    let words = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty());
    let key = words.map(str::to_ascii_lowercase).collect::<Vec<_>>().join("-");
    if key.is_empty() { "step".into() } else { key }
}

/// Keys of the steps, each only once.
fn keys(steps: &[Draft]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::with_capacity(steps.len());
    for step in steps {
        let base = key(&step.title);
        let numbered = (2..).map(|n| format!("{base}-{n}"));
        let free = std::iter::once(base.clone())
            .chain(numbered)
            .find(|key| !keys.contains(key));
        keys.push(free.unwrap_or(base));
    }
    keys
}

pub fn build(runtime: Adapter, steps: &[Draft]) -> Vec<PlanStep> {
    let keys = keys(steps);
    let one = |(ix, step): (usize, &Draft)| {
        let needs = ACTIONS.iter().find(|(action, _)| *action == step.action);
        PlanStep {
            key: keys[ix].clone(),
            title: step.title.trim().to_owned(),
            description: step.title.trim().to_owned(),
            action_type: step.action.to_owned(),
            adapter: tool(runtime, step.action).unwrap_or(runtime).as_str().to_owned(),
            depends_on: step.after.iter().filter_map(|at| keys.get(*at).cloned()).collect(),
            required_permissions: needs
                .map(|(_, needs)| needs.iter().map(|n| (*n).to_owned()).collect())
                .unwrap_or_default(),
            verification: "The adapter reports success and the step output is non-empty.".to_owned(),
            ..Default::default()
        }
    };
    steps.iter().enumerate().map(one).collect()
}

/// Takes a step out; what came after it now comes after what it came after.
pub fn remove(steps: &mut Vec<Draft>, at: usize) {
    if at >= steps.len() {
        return;
    }
    let gone = steps.remove(at);
    for step in steps.iter_mut().skip(at) {
        if let Some(place) = step.after.iter().position(|a| *a == at) {
            step.after.remove(place);
            step.after.extend(&gone.after);
        }
        for after in &mut step.after {
            if *after > at {
                *after -= 1;
            }
        }
        step.after.sort_unstable();
        step.after.dedup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template() -> Vec<Draft> {
        TEMPLATE
            .iter()
            .map(|(title, action, after)| Draft {
                title: (*title).into(),
                action,
                after: after.to_vec(),
            })
            .collect()
    }

    #[test]
    fn a_plan_is_built_with_its_edges_and_permissions() {
        let steps = build(Adapter::Simulated, &template());
        assert_eq!(steps[5].key, "run-the-container");
        assert_eq!(steps[5].depends_on, ["build-the-image", "run-the-tests"]);
        assert_eq!(steps[5].required_permissions, ["container:run"]);
        assert!(steps.iter().all(|s| s.adapter == "simulated"));
        assert!(
            TEMPLATE
                .iter()
                .all(|t| ACTIONS.iter().any(|(action, _)| *action == t.1))
        );
    }

    #[test]
    fn equal_titles_get_different_keys() {
        let mut steps = template();
        steps.truncate(3);
        for step in &mut steps {
            step.title = "Test!".into();
        }
        assert_eq!(keys(&steps), ["test", "test-2", "test-3"]);
        steps[0].title = "…".into();
        assert_eq!(keys(&steps)[0], "step");
    }

    #[test]
    fn a_step_goes_to_the_tool_that_can_run_it() {
        assert_eq!(tool(Adapter::Docker, "container.run"), Some(Adapter::Docker));
        assert_eq!(tool(Adapter::Docker, "repo.open_pull_request"), Some(Adapter::Github));
        assert_eq!(tool(Adapter::Github, "repo.checkout"), Some(Adapter::Github));
        assert_eq!(tool(Adapter::Github, "container.build"), Some(Adapter::Docker));
        assert_eq!(tool(Adapter::Docker, "firewall.modify"), None);
        assert_eq!(impossible(Adapter::Docker, &template()), ["repo.read", "repo.analyze"]);
        assert!(impossible(Adapter::Simulated, &template()).is_empty());
    }

    #[test]
    fn taking_a_step_out_joins_what_was_around_it() {
        let mut steps = template();
        remove(&mut steps, 2);
        let after: Vec<Vec<usize>> = steps.iter().map(|s| s.after.clone()).collect();
        assert_eq!(after, [vec![], vec![0], vec![1], vec![1], vec![2, 3]]);
        remove(&mut steps, 9);
        assert_eq!(steps.len(), 5);
    }
}
