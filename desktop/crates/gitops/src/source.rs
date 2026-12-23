//! Where an application's state comes from: the repository, the commit, and what is put into it.

use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, div};
use sdi_client::models::{ApplicationSource, Project};
use sdi_ui::parts::{cell, open_url};
use sdi_ui::{app, theme, words};

/// Whether a repository is written as `owner/name`.
pub fn is_owner_and_name(name: &str) -> bool {
    let word = |part: &str| {
        !part.trim_matches('.').is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    name.split_once('/')
        .is_some_and(|(owner, name)| word(owner) && word(name))
}

/// `owner/name`: the one the source names, else the project's.
pub fn repository(source: &ApplicationSource, project: Option<&Project>) -> String {
    let named = source.repo.as_deref().map(str::trim).filter(|repo| !repo.is_empty());
    named
        .or(project.map(|p| p.repo_full_name.as_str()))
        .unwrap_or_default()
        .to_owned()
}

/// Its address, or nothing where that cannot be told.
pub fn repository_url(source: &ApplicationSource, project: Option<&Project>, host: &str) -> Option<String> {
    let named = source.repo.as_deref().map(str::trim).filter(|repo| !repo.is_empty());
    let own = |repo: &str| project.is_some_and(|p| p.repo_full_name.eq_ignore_ascii_case(repo));
    match named {
        Some(repo) if !own(repo) => {
            let host = if host.is_empty() { "github.com" } else { host };
            is_owner_and_name(repo).then(|| format!("https://{host}/{repo}"))
        }
        _ => project.map(|p| p.repo_url.clone()).filter(|url| !url.is_empty()),
    }
}

/// The GitHub the workspace is on.
pub fn github_host(cx: &App) -> String {
    app(cx)
        .read(cx)
        .workspace()
        .map(|workspace| workspace.github_host.clone())
        .unwrap_or_default()
}

fn is_sha(revision: &str) -> bool {
    revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A commit in short, or a branch or tag as it is called.
pub fn short(revision: &str) -> String {
    if is_sha(revision) {
        words::sha(revision).to_string()
    } else {
        revision.to_owned()
    }
}

/// A revision that opens on GitHub; `none` where there is not one yet.
pub fn revision(revision: Option<&str>, repository: Option<&str>, none: &'static str, cx: &App) -> AnyElement {
    let Some(revision) = revision.map(str::trim).filter(|r| !r.is_empty()) else {
        return cell::dim(none, cx);
    };
    match repository {
        Some(url) if is_sha(revision) => {
            let link = open_url(format!("{url}/commit/{revision}"), short(revision), cx);
            div()
                .min_w_0()
                .font_family(theme::mono(cx))
                .text_size(theme::CAPTION)
                .child(link)
                .into_any_element()
        }
        _ => cell::mono(short(revision), cx),
    }
}

/// `ghcr.io/acme/web=ghcr.io/acme/web:1.4.2` in short: `web:1.4.2`.
fn image(line: &str) -> String {
    let new = line.split_once('=').map_or(line, |(_, new)| new);
    let last = new.rsplit('/').next().unwrap_or(new);
    // A digest says nothing beyond its first letters.
    match last.split_once("@sha256:") {
        Some((name, digest)) => format!("{name}@{}", digest.chars().take(7).collect::<String>()),
        None => last.to_owned(),
    }
}

/// What was put in when it was synced: two syncs of one commit differ only by this. In short, and
/// as a whole.
pub fn overrides(source: &ApplicationSource) -> Option<(String, String)> {
    let set = |(key, value): (&String, &String)| format!("{key}={value}");
    let parameters: Vec<String> = source.helm_parameters.iter().map(set).collect();
    if source.kustomize_images.is_empty() && parameters.is_empty() {
        return None;
    }
    let short: Vec<String> = source
        .kustomize_images
        .iter()
        .map(|line| image(line))
        .chain(parameters.iter().cloned())
        .collect();
    let whole: Vec<String> = source.kustomize_images.iter().cloned().chain(parameters).collect();
    Some((short.join(", "), whole.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(repo: Option<&str>) -> ApplicationSource {
        ApplicationSource {
            repo: repo.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn the_address_is_the_projects_unless_another_repository_is_named() {
        let project = Project {
            repo_full_name: "acme/web".into(),
            repo_url: "https://git.acme.test/acme/web".into(),
            ..Default::default()
        };
        let url = |repo, host| repository_url(&source(repo), Some(&project), host);
        assert_eq!(url(None, "").as_deref(), Some("https://git.acme.test/acme/web"));
        assert_eq!(
            url(Some("Acme/Web"), "").as_deref(),
            Some("https://git.acme.test/acme/web")
        );
        assert_eq!(
            url(Some("acme/infra"), "").as_deref(),
            Some("https://github.com/acme/infra")
        );
        assert_eq!(
            url(Some("acme/infra"), "ghe.acme.test").as_deref(),
            Some("https://ghe.acme.test/acme/infra")
        );
        assert_eq!(url(Some("../evil"), "").as_deref(), None);
        assert_eq!(repository_url(&source(None), None, ""), None);
        assert_eq!(repository(&source(Some("acme/infra")), Some(&project)), "acme/infra");
        assert_eq!(repository(&source(None), Some(&project)), "acme/web");
    }

    #[test]
    fn a_commit_is_cut_and_a_branch_is_not() {
        assert_eq!(short("9f3c2ab4e1d05b7788aa01c3d2f4e6a8b0c1d2e3"), "9f3c2ab");
        assert_eq!(short("release-2026-12"), "release-2026-12");
    }

    #[test]
    fn overrides_are_short_and_whole() {
        assert_eq!(overrides(&source(None)), None);
        let source = ApplicationSource {
            kustomize_images: vec![
                "ghcr.io/acme/web=ghcr.io/acme/web:1.4.2".into(),
                "ghcr.io/acme/job@sha256:0123456789abcdef".into(),
            ],
            helm_parameters: [("replicas".to_owned(), "3".to_owned())].into(),
            ..Default::default()
        };
        let (short, whole) = overrides(&source).unwrap_or_default();
        assert_eq!(short, "web:1.4.2, job@0123456, replicas=3");
        assert_eq!(whole.lines().count(), 3);
    }
}
