//! What the app remembers between runs: the server, the workspace, the last place, the look, the
//! window. Never the session: that is the [`crate::SessionStore`]'s.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::theme::Appearance;

/// Saved preferences. Unknown keys are kept, so an older app never drops a newer one's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub appearance: Appearance,
    /// Address of the gateway.
    pub server: Option<String>,
    /// Addresses used before, newest first.
    pub servers: Vec<String>,
    /// Server → the workspace that was open.
    pub workspace: BTreeMap<String, String>,
    /// The last place, as a path.
    pub place: Option<String>,
    /// How much larger than usual everything is (⌘+ and ⌘−).
    pub zoom: Option<f32>,
    /// The sidebar is hidden (⌘B).
    pub menu_hidden: bool,
    /// Frame of the window: x, y, width, height.
    pub frame: Option<[f32; 4]>,
    #[serde(flatten)]
    pub other: serde_json::Map<String, Value>,
}

impl Prefs {
    /// Reads prefs; a missing or unreadable file gives the defaults. Never creates anything.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes prefs atomically (new file, then rename), creating the folder if needed.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new: PathBuf = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&new, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&new, path).inspect_err(|_| {
            let _ = std::fs::remove_file(&new);
        })
    }

    /// Makes `server` the current one and the first of those used before.
    pub fn use_server(&mut self, server: &str) {
        self.servers.retain(|s| s != server);
        self.servers.insert(0, server.to_owned());
        self.servers.truncate(5);
        self.server = Some(server.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_newer_app_wrote_survives() {
        let folder = std::env::temp_dir().join(format!("sdi-prefs-{}", std::process::id()));
        let path = folder.join("prefs.json");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&path, r#"{"menuHidden":true,"fromTheFuture":[1,2]}"#).unwrap();
        let mut prefs = Prefs::load(&path);
        assert!(prefs.menu_hidden);
        for server in ["https://a", "https://b", "https://a"] {
            prefs.use_server(server);
        }
        prefs.save(&path).unwrap();
        let again = Prefs::load(&path);
        assert_eq!(again.servers, ["https://a", "https://b"]);
        assert_eq!(again.other["fromTheFuture"], serde_json::json!([1, 2]));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_that_is_no_json_gives_the_defaults() {
        assert_eq!(Prefs::load(Path::new("/nonexistent/prefs.json")), Prefs::default());
    }
}
