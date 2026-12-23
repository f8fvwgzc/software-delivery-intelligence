//! Every place of the app. A [`Route`] is what back and forward move between, what the menu marks,
//! what a link leads to, and, as a path (`/projects/p1/pipeline`), what is remembered and what a
//! picture is taken of.

use gpui::SharedString;

/// What the sidebar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Menu {
    /// The parts of the app and the projects.
    Main,
    /// The pages of a project.
    Project(SharedString),
    Settings,
}

/// The pages of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectTab {
    Understanding,
    Architecture,
    Code,
    Dependencies,
    Diagrams,
    Documents,
    Delivery,
    Pipeline,
    Applications,
    Executions,
    Proposals,
    PullRequests,
    Security,
}

impl ProjectTab {
    /// The menu of a project, with a line between what belongs together: what it is, what could be
    /// better, how it gets out.
    pub const MENU: [&'static [ProjectTab]; 3] = [
        &[Self::Understanding, Self::Architecture, Self::Code, Self::Documents],
        &[Self::Proposals, Self::PullRequests, Self::Security],
        &[Self::Pipeline, Self::Applications, Self::Executions],
    ];

    /// Entries of the menu that are several pages.
    const VIEWS: [&'static [ProjectTab]; 3] = [
        &[Self::Architecture, Self::Diagrams],
        &[Self::Code, Self::Dependencies],
        &[Self::Pipeline, Self::Delivery],
    ];

    /// This page and those beside it; empty when it stands alone.
    fn views(self) -> &'static [ProjectTab] {
        Self::VIEWS
            .into_iter()
            .find(|views| views.contains(&self))
            .unwrap_or_default()
    }

    /// The entry of the menu it is behind.
    pub fn entry(self) -> ProjectTab {
        self.views().first().copied().unwrap_or(self)
    }

    pub fn all() -> impl Iterator<Item = ProjectTab> {
        const BESIDE: [ProjectTab; 3] = [ProjectTab::Diagrams, ProjectTab::Dependencies, ProjectTab::Delivery];
        Self::MENU.into_iter().flatten().copied().chain(BESIDE)
    }

    /// The page of a project: the code browser has a route of its own.
    pub fn of(self, project: impl Into<SharedString>) -> Route {
        match self {
            Self::Code => Route::code(project, ""),
            tab => Route::project(project, tab),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Understanding => "Overview",
            Self::Architecture => "Architecture",
            Self::Code => "Code",
            Self::Dependencies => "Dependencies",
            Self::Diagrams => "Diagrams",
            Self::Documents => "Documents",
            Self::Delivery => "Metrics",
            Self::Pipeline => "Pipeline",
            Self::Applications => "Applications",
            Self::Executions => "Executions",
            Self::Proposals => "Proposals",
            Self::PullRequests => "Pull requests",
            Self::Security => "Security",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Understanding => "understanding",
            Self::Architecture => "architecture",
            Self::Code => "code",
            Self::Dependencies => "dependencies",
            Self::Diagrams => "diagrams",
            Self::Documents => "documents",
            Self::Delivery => "delivery",
            Self::Pipeline => "pipeline",
            Self::Applications => "applications",
            Self::Executions => "executions",
            Self::Proposals => "proposals",
            Self::PullRequests => "pull-requests",
            Self::Security => "security",
        }
    }
}

/// A place.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Route {
    #[default]
    Overview,
    Activity,
    System,

    Projects,
    /// Connect a repository.
    Connect,
    Project {
        id: SharedString,
        tab: ProjectTab,
    },
    /// A file or folder in the code browser; an empty path is the root.
    Code {
        project: SharedString,
        path: SharedString,
    },
    Diagram {
        project: SharedString,
        id: SharedString,
    },
    /// A GitOps application.
    Application {
        project: SharedString,
        id: SharedString,
    },

    Proposals,
    Proposal {
        id: SharedString,
    },
    Executions,
    Execution {
        id: SharedString,
    },
    Approvals,

    /// Reviews of one project, or of all.
    Reviews {
        project: Option<SharedString>,
    },
    Review {
        id: SharedString,
    },

    Patterns,
    Decisions,
    Search {
        query: SharedString,
    },

    Settings,
    Members,
    DataPrivacy,
    Policies,
    Registries,
    Clusters,
    Secrets,
    Audit,
    /// TRUST.md and PRIVACY.md.
    Trust,
}

impl Route {
    pub fn project(id: impl Into<SharedString>, tab: ProjectTab) -> Self {
        Self::Project { id: id.into(), tab }
    }

    pub fn code(project: impl Into<SharedString>, path: impl Into<SharedString>) -> Self {
        Self::Code {
            project: project.into(),
            path: path.into(),
        }
    }

    pub fn proposal(id: impl Into<SharedString>) -> Self {
        Self::Proposal { id: id.into() }
    }

    pub fn execution(id: impl Into<SharedString>) -> Self {
        Self::Execution { id: id.into() }
    }

    pub fn review(id: impl Into<SharedString>) -> Self {
        Self::Review { id: id.into() }
    }

    pub fn application(project: impl Into<SharedString>, id: impl Into<SharedString>) -> Self {
        Self::Application {
            project: project.into(),
            id: id.into(),
        }
    }

    pub fn diagram(project: impl Into<SharedString>, id: impl Into<SharedString>) -> Self {
        Self::Diagram {
            project: project.into(),
            id: id.into(),
        }
    }

    /// The entries of the sidebar over the projects, ⌘1 to ⌘6.
    pub const MAIN: [Route; 6] = [
        Self::Overview,
        Self::Approvals,
        Self::Proposals,
        Self::Executions,
        Self::Reviews { project: None },
        Self::Patterns,
    ];

    /// What the sidebar shows at this place.
    pub fn menu(&self) -> Menu {
        if let Some((project, _)) = self.in_project() {
            return Menu::Project(project.clone());
        }
        match self {
            Self::Settings
            | Self::Members
            | Self::DataPrivacy
            | Self::Policies
            | Self::Registries
            | Self::Clusters
            | Self::Secrets
            | Self::Audit
            | Self::Trust => Menu::Settings,
            _ => Menu::Main,
        }
    }

    /// What the entry of the sidebar is called: some are several pages under one word.
    pub fn menu_label(&self) -> SharedString {
        match self {
            Self::Overview => "Home".into(),
            Self::Patterns => "Knowledge".into(),
            other => other.title(),
        }
    }

    /// This page and those beside it, which the top of the page switches between. Empty when it
    /// stands alone.
    pub fn views(&self) -> Vec<Route> {
        match self {
            Self::Overview | Self::Activity | Self::System => vec![Self::Overview, Self::Activity, Self::System],
            Self::Patterns | Self::Decisions | Self::Search { .. } => {
                vec![Self::Patterns, Self::Decisions, Self::Search { query: "".into() }]
            }
            Self::Project { id, tab } => tab.views().iter().map(|tab| tab.of(id.clone())).collect(),
            Self::Code { project, .. } => ProjectTab::Code
                .views()
                .iter()
                .map(|tab| tab.of(project.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// What the page is called among those beside it.
    pub fn view_label(&self) -> SharedString {
        match self {
            Self::Project {
                tab: ProjectTab::Architecture,
                ..
            } => "Map".into(),
            Self::Code { .. } => "Files".into(),
            other => other.title(),
        }
    }

    /// The list a page was opened from: the words before its name.
    pub fn parent(&self) -> Option<Route> {
        match self {
            Self::Connect => Some(Self::Projects),
            Self::Proposal { .. } => Some(Self::Proposals),
            Self::Execution { .. } => Some(Self::Executions),
            Self::Review { .. } => Some(Self::Reviews { project: None }),
            Self::Diagram { project, .. } => Some(ProjectTab::Diagrams.of(project.clone())),
            Self::Application { project, .. } => Some(ProjectTab::Applications.of(project.clone())),
            _ => None,
        }
    }

    /// The project whose menu is shown, with the page of it that is marked.
    pub fn in_project(&self) -> Option<(&SharedString, ProjectTab)> {
        match self {
            Self::Project { id, tab } => Some((id, *tab)),
            Self::Code { project, .. } => Some((project, ProjectTab::Code)),
            Self::Diagram { project, .. } => Some((project, ProjectTab::Diagrams)),
            Self::Application { project, .. } => Some((project, ProjectTab::Applications)),
            _ => None,
        }
    }

    /// The entry of the sidebar that is marked for a page below it.
    pub fn menu_entry(&self) -> Route {
        match self {
            Self::Project { id, tab } => tab.entry().of(id.clone()),
            Self::Code { project, .. } => ProjectTab::Code.of(project.clone()),
            Self::Reviews { .. } => Self::Reviews { project: None },
            other => match (other.views().into_iter().next(), other.parent()) {
                (Some(first), _) => first,
                (None, Some(parent)) => parent.menu_entry(),
                (None, None) => other.clone(),
            },
        }
    }

    /// What the page is called, for the tooltips of back and forward and the search.
    pub fn title(&self) -> SharedString {
        match self {
            Self::Overview => "Overview",
            Self::Activity => "Activity",
            Self::System => "System",
            Self::Projects => "Projects",
            Self::Connect => "Connect a repository",
            Self::Project { tab, .. } => tab.label(),
            Self::Code { path, .. } if !path.is_empty() => return path.clone(),
            Self::Code { .. } => "Code",
            Self::Diagram { .. } => "Diagram",
            Self::Application { .. } => "Application",
            Self::Proposals => "Proposals",
            Self::Proposal { .. } => "Proposal",
            Self::Executions => "Executions",
            Self::Execution { .. } => "Execution",
            Self::Approvals => "Approvals",
            Self::Reviews { .. } => "Reviews",
            Self::Review { .. } => "Review",
            Self::Patterns => "Patterns",
            Self::Decisions => "Decisions",
            Self::Search { .. } => "Search",
            Self::Settings => "General",
            Self::Members => "Members",
            Self::DataPrivacy => "Data and privacy",
            Self::Policies => "Policies",
            Self::Registries => "Registries",
            Self::Clusters => "Clusters",
            Self::Secrets => "Secrets",
            Self::Audit => "Audit",
            Self::Trust => "Trust and privacy",
        }
        .into()
    }

    /// Two routes with the same key are one page that follows what changed: the code browser stays
    /// while another file opens in it.
    pub fn page_key(&self) -> String {
        match self {
            Self::Code { project, .. } => format!("/projects/{project}/code"),
            Self::Search { .. } => "/search".into(),
            other => other.path(),
        }
    }

    /// The place as a path; [`Route::parse`] reads it back.
    pub fn path(&self) -> String {
        match self {
            Self::Overview => "/".into(),
            Self::Activity => "/activity".into(),
            Self::System => "/system".into(),
            Self::Projects => "/projects".into(),
            Self::Connect => "/connect".into(),
            Self::Project { id, tab } => format!("/projects/{id}/{}", tab.key()),
            Self::Code { project, path } if path.is_empty() => format!("/projects/{project}/code"),
            Self::Code { project, path } => format!("/projects/{project}/code/{path}"),
            Self::Diagram { project, id } => format!("/projects/{project}/diagrams/{id}"),
            Self::Application { project, id } => format!("/projects/{project}/applications/{id}"),
            Self::Proposals => "/proposals".into(),
            Self::Proposal { id } => format!("/proposals/{id}"),
            Self::Executions => "/executions".into(),
            Self::Execution { id } => format!("/executions/{id}"),
            Self::Approvals => "/approvals".into(),
            Self::Reviews { project: None } => "/reviews".into(),
            Self::Reviews { project: Some(id) } => format!("/reviews/project/{id}"),
            Self::Review { id } => format!("/reviews/{id}"),
            Self::Patterns => "/patterns".into(),
            Self::Decisions => "/decisions".into(),
            Self::Search { query } if query.is_empty() => "/search".into(),
            Self::Search { query } => format!("/search/{query}"),
            Self::Settings => "/settings".into(),
            Self::Members => "/settings/members".into(),
            Self::DataPrivacy => "/settings/data".into(),
            Self::Policies => "/settings/policies".into(),
            Self::Registries => "/settings/registries".into(),
            Self::Clusters => "/settings/clusters".into(),
            Self::Secrets => "/settings/secrets".into(),
            Self::Audit => "/settings/audit".into(),
            Self::Trust => "/settings/trust".into(),
        }
    }

    /// Reads [`Route::path`]; `None` for what is no place.
    pub fn parse(path: &str) -> Option<Self> {
        let path = path.trim_start_matches('/');
        let mut parts = path.splitn(4, '/');
        let (first, second, third, rest) = (parts.next()?, parts.next(), parts.next(), parts.next());
        let text = |part: &str| SharedString::from(part.to_owned());
        Some(match (first, second, third, rest) {
            ("", None, ..) => Self::Overview,
            ("activity", None, ..) => Self::Activity,
            ("system", None, ..) => Self::System,
            ("projects", None, ..) => Self::Projects,
            ("connect", None, ..) => Self::Connect,
            ("projects", Some(id), None, _) => Self::project(text(id), ProjectTab::Understanding),
            ("projects", Some(id), Some("code"), path) => Self::code(text(id), text(path.unwrap_or_default())),
            ("projects", Some(project), Some("diagrams"), Some(id)) => Self::diagram(text(project), text(id)),
            ("projects", Some(project), Some("applications"), Some(id)) => Self::application(text(project), text(id)),
            ("projects", Some(id), Some(tab), None) => {
                Self::project(text(id), ProjectTab::all().find(|t| t.key() == tab)?)
            }
            ("proposals", None, ..) => Self::Proposals,
            ("proposals", Some(id), None, _) => Self::proposal(text(id)),
            ("executions", None, ..) => Self::Executions,
            ("executions", Some(id), None, _) => Self::execution(text(id)),
            ("approvals", None, ..) => Self::Approvals,
            ("reviews", None, ..) => Self::Reviews { project: None },
            ("reviews", Some("project"), Some(id), None) => Self::Reviews {
                project: Some(text(id)),
            },
            ("reviews", Some(id), None, _) => Self::review(text(id)),
            ("patterns", None, ..) => Self::Patterns,
            ("decisions", None, ..) => Self::Decisions,
            ("search", None, ..) => Self::Search { query: "".into() },
            ("search", Some(_), ..) => Self::Search {
                query: text(path.split_once('/')?.1),
            },
            ("settings", None, ..) => Self::Settings,
            ("settings", Some(page), None, _) => match page {
                "members" => Self::Members,
                "data" => Self::DataPrivacy,
                "policies" => Self::Policies,
                "registries" => Self::Registries,
                "clusters" => Self::Clusters,
                "secrets" => Self::Secrets,
                "audit" => Self::Audit,
                "trust" => Self::Trust,
                _ => return None,
            },
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_is_found_again_by_its_path() {
        let mut places = vec![
            Route::Overview,
            Route::Activity,
            Route::System,
            Route::Projects,
            Route::Connect,
            Route::code("p1", ""),
            Route::code("p1", "crates/ui/src/lib.rs"),
            Route::diagram("p1", "d1"),
            Route::application("p1", "a1"),
            Route::Proposals,
            Route::proposal("x1"),
            Route::Executions,
            Route::execution("x1"),
            Route::Approvals,
            Route::Reviews { project: None },
            Route::Reviews {
                project: Some("p1".into()),
            },
            Route::review("r1"),
            Route::Patterns,
            Route::Decisions,
            Route::Search { query: "".into() },
            Route::Search {
                query: "how / why".into(),
            },
            Route::Settings,
            Route::Members,
            Route::DataPrivacy,
            Route::Policies,
            Route::Registries,
            Route::Clusters,
            Route::Secrets,
            Route::Audit,
            Route::Trust,
        ];
        places.extend(
            ProjectTab::all()
                .filter(|t| *t != ProjectTab::Code)
                .map(|tab| Route::project("p1", tab)),
        );
        for place in places {
            assert_eq!(Route::parse(&place.path()), Some(place.clone()), "{}", place.path());
            assert!(!place.title().is_empty());
        }
        for nowhere in ["/nope", "/projects/p1/nope", "/settings/nope"] {
            assert_eq!(Route::parse(nowhere), None, "{nowhere}");
        }
    }

    #[test]
    fn every_page_marks_an_entry_of_the_sidebar() {
        let project = |tab: ProjectTab| tab.of("p1");
        for (place, entry) in [
            (Route::System, Route::Overview),
            (Route::Search { query: "why".into() }, Route::Patterns),
            (Route::execution("x1"), Route::Executions),
            (Route::diagram("p1", "d1"), project(ProjectTab::Architecture)),
            (project(ProjectTab::Dependencies), Route::code("p1", "")),
            (project(ProjectTab::Delivery), project(ProjectTab::Pipeline)),
            (Route::application("p1", "a1"), project(ProjectTab::Applications)),
            (Route::Audit, Route::Audit),
        ] {
            assert_eq!(place.menu_entry(), entry, "{}", place.path());
        }
        for tab in ProjectTab::all() {
            assert!(
                ProjectTab::MENU.into_iter().flatten().any(|t| *t == tab.entry()),
                "{tab:?}"
            );
        }
    }

    #[test]
    fn another_file_is_the_same_page() {
        assert_eq!(
            Route::code("p1", "a.rs").page_key(),
            Route::code("p1", "b.rs").page_key()
        );
        assert_ne!(
            Route::code("p1", "a.rs").page_key(),
            Route::code("p2", "a.rs").page_key()
        );
    }
}
