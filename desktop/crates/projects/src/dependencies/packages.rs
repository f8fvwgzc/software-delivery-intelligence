//! Which packages are listed, in which order, and which known problem is about which of them.

use std::cmp::Reverse;

use sdi_client::models::{Dependency, Vulnerability};

fn weight(word: &str) -> u8 {
    match word {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

/// The version that is free of every problem. One is only named when it is the same for all of them:
/// which of two versions is the later one is a question each ecosystem answers its own way.
pub(super) fn fixed_in(problems: &[&Vulnerability]) -> Option<String> {
    let mut versions = problems.iter().map(|p| p.fixed_version.as_deref());
    let first = versions.next()??;
    versions
        .all(|version| version == Some(first))
        .then(|| first.to_owned())
        .or_else(|| {
            let all = problems.iter().all(|p| p.fixed_version.is_some());
            all.then_some("several versions".into())
        })
}

/// Advisories name the registry, manifests the tool that reads it.
fn registry(ecosystem: &str) -> &str {
    match ecosystem {
        "pnpm" | "yarn" => "npm",
        "poetry" | "pypi" | "uv" => "pip",
        "gradle" => "maven",
        "bundler" => "rubygems",
        "github_actions" => "actions",
        "mix" => "erlang",
        other => other,
    }
}

fn is_about(problem: &Vulnerability, package: &Dependency) -> bool {
    problem.package.eq_ignore_ascii_case(&package.name)
        && registry(&problem.ecosystem) == registry(&package.ecosystem)
        // A lock file stands beside the manifest that the scan read.
        && problem
            .manifest_path
            .as_deref()
            .is_none_or(|path| folder(path) == folder(&package.manifest_path))
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub(super) struct Wanted<'a> {
    pub(super) typed: &'a str,
    pub(super) ecosystem: Option<&'a str>,
    pub(super) only_vulnerable: bool,
}

/// The packages that are wanted with their problems, the worst first, then by name.
pub(super) fn found<'a>(
    packages: &'a [Dependency],
    problems: &'a [Vulnerability],
    wanted: &Wanted,
) -> Vec<(&'a Dependency, Vec<&'a Vulnerability>)> {
    let typed = wanted.typed.trim().to_lowercase();
    let mut found: Vec<_> = packages
        .iter()
        .filter(|p| wanted.ecosystem.is_none_or(|e| p.ecosystem == e))
        .filter(|p| p.name.to_lowercase().contains(&typed) || p.manifest_path.to_lowercase().contains(&typed))
        .map(|package| {
            let mut of: Vec<_> = problems.iter().filter(|p| is_about(p, package)).collect();
            of.sort_by_key(|p| Reverse(weight(&p.severity)));
            (package, of)
        })
        .filter(|(_, problems)| !wanted.only_vulnerable || !problems.is_empty())
        .collect();
    found.sort_by_cached_key(|(package, problems)| {
        let worst = problems.first().map(|p| weight(&p.severity) + 1);
        (
            Reverse(worst),
            package.name.to_lowercase(),
            package.manifest_path.clone(),
        )
    });
    found
}

/// Problems of packages that no manifest names.
pub(super) fn elsewhere(packages: &[Dependency], problems: &[Vulnerability]) -> usize {
    problems
        .iter()
        .filter(|problem| !packages.iter().any(|p| is_about(problem, p)))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(ecosystem: &str, name: &str, manifest: &str) -> Dependency {
        Dependency {
            ecosystem: ecosystem.into(),
            name: name.into(),
            manifest_path: manifest.into(),
            ..Default::default()
        }
    }

    fn problem(ecosystem: &str, name: &str, severity: &str, fixed: Option<&str>) -> Vulnerability {
        Vulnerability {
            ecosystem: ecosystem.into(),
            package: name.into(),
            severity: severity.into(),
            fixed_version: fixed.map(Into::into),
            ..Default::default()
        }
    }

    const ALL: Wanted = Wanted {
        typed: "",
        ecosystem: None,
        only_vulnerable: false,
    };

    #[test]
    fn the_worst_comes_first_then_the_alphabet() {
        let packages = [
            package("pnpm", "react", "package.json"),
            package("pnpm", "Axios", "package.json"),
            package("pnpm", "vite", "package.json"),
            package("docker", "node", "Dockerfile"),
        ];
        let problems = [
            problem("npm", "vite", "low", None),
            problem("npm", "axios", "medium", Some("1.8.2")),
            problem("npm", "axios", "high", Some("1.8.2")),
            problem("npm", "esbuild", "high", None),
        ];
        let names = |wanted: &Wanted| -> Vec<&str> {
            found(&packages, &problems, wanted)
                .iter()
                .map(|(p, _)| p.name.as_str())
                .collect()
        };
        assert_eq!(names(&ALL), ["Axios", "vite", "node", "react"]);
        assert_eq!(
            names(&Wanted {
                only_vulnerable: true,
                ..ALL
            }),
            ["Axios", "vite"]
        );
        assert_eq!(
            names(&Wanted {
                ecosystem: Some("docker"),
                ..ALL
            }),
            ["node"]
        );
        assert_eq!(
            names(&Wanted {
                typed: " DOCKERF",
                ..ALL
            }),
            ["node"]
        );
        assert_eq!(found(&packages, &problems, &ALL)[0].1[0].severity, "high");
        assert_eq!(elsewhere(&packages, &problems), 1);
    }

    #[test]
    fn a_lock_file_speaks_for_the_manifest_beside_it() {
        let mut advisory = problem("npm", "react", "high", None);
        let declared = package("npm", "react", "web/package.json");
        advisory.manifest_path = Some("web/pnpm-lock.yaml".into());
        assert!(is_about(&advisory, &declared));
        advisory.manifest_path = Some("admin/pnpm-lock.yaml".into());
        assert!(!is_about(&advisory, &declared));
    }

    #[test]
    fn one_version_is_named_only_when_it_fixes_all() {
        let (a, b) = (
            problem("npm", "a", "high", Some("2.0")),
            problem("npm", "a", "low", Some("2.0")),
        );
        let (c, d) = (
            problem("npm", "a", "low", Some("2.1")),
            problem("npm", "a", "low", None),
        );
        assert_eq!(fixed_in(&[&a, &b]).as_deref(), Some("2.0"));
        assert_eq!(fixed_in(&[&a, &c]).as_deref(), Some("several versions"));
        assert_eq!(fixed_in(&[&a, &d]), None);
        assert_eq!(fixed_in(&[&d]), None);
    }
}
