//! Where sessions are kept: the keychain in the released app, a file only the user can read in a
//! development build, whose signature changes with every build so that the keychain would ask each
//! time.

use std::path::PathBuf;

use sdi_ui::SessionStore;

/// `~/Library/Application Support/SDI`, or the folder in `SDI_HOME`.
pub fn home() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("SDI_HOME") {
        return Some(folder.into());
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") {
        home.join("Library/Application Support/SDI")
    } else {
        home.join(".config/sdi")
    })
}

/// Sessions in one file per server, mode 0600.
pub struct Files(pub PathBuf);

impl Files {
    fn path(&self, server: &str) -> PathBuf {
        let name: String = server
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        self.0.join("sessions").join(name)
    }
}

impl SessionStore for Files {
    fn load(&self, server: &str) -> Option<String> {
        let token = std::fs::read_to_string(self.path(server)).ok()?;
        Some(token.trim().to_owned()).filter(|t| !t.is_empty())
    }

    fn save(&self, server: &str, token: &str) {
        let path = self.path(server);
        if let Err(error) = write_private(&path, token) {
            eprintln!("sdi: the session was not kept in {}: {error}", path.display());
        }
    }

    fn forget(&self, server: &str) {
        let _ = std::fs::remove_file(self.path(server));
    }
}

fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

/// The macOS keychain; what it refuses goes to [`Files`].
#[cfg(target_os = "macos")]
pub struct Keychain(pub Files);

#[cfg(target_os = "macos")]
impl Keychain {
    const SERVICE: &str = "io.github.f8fvwgzc.sdi";
}

#[cfg(target_os = "macos")]
impl SessionStore for Keychain {
    fn load(&self, server: &str) -> Option<String> {
        security_framework::passwords::get_generic_password(Self::SERVICE, server)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .or_else(|| self.0.load(server))
    }

    fn save(&self, server: &str, token: &str) {
        match security_framework::passwords::set_generic_password(Self::SERVICE, server, token.as_bytes()) {
            Ok(()) => self.0.forget(server),
            Err(_) => self.0.save(server, token),
        }
    }

    fn forget(&self, server: &str) {
        let _ = security_framework::passwords::delete_generic_password(Self::SERVICE, server);
        self.0.forget(server);
    }
}

/// The store of this build.
pub fn store() -> std::sync::Arc<dyn SessionStore> {
    let files = Files(home().unwrap_or_else(std::env::temp_dir));
    #[cfg(target_os = "macos")]
    if !cfg!(debug_assertions) {
        return std::sync::Arc::new(Keychain(files));
    }
    std::sync::Arc::new(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_file_is_nobody_elses_to_read() {
        let folder = std::env::temp_dir().join(format!("sdi-sessions-{}", std::process::id()));
        let files = Files(folder.clone());
        files.save("https://sdi.example.com", "t0k");
        assert_eq!(files.load("https://sdi.example.com").as_deref(), Some("t0k"));
        assert_eq!(files.load("https://other.example.com"), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(files.path("https://sdi.example.com"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        files.forget("https://sdi.example.com");
        assert_eq!(files.load("https://sdi.example.com"), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
