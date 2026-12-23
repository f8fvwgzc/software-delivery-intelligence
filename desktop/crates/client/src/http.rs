//! The blocking HTTP client of the gateway.

use std::fmt;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::samples::Samples;

/// Every path of the API starts with this.
const API: &str = "/api/v1";
/// The cookie the gateway knows a session by (CONTRACT.md §18).
pub(crate) const SESSION_COOKIE: &str = "sdi_session";
/// The header that names the workspace (CONTRACT.md §18).
const WORKSPACE_HEADER: &str = "x-sdi-workspace";
/// Largest answer that is read: rendered manifests and diffs are the big ones.
const MAX_BODY: u64 = 64 * 1024 * 1024;
/// Generating a proposal with a model, a scan's first answer and a manifest render take their time.
const TIMEOUT: Duration = Duration::from_secs(120);
/// A read that failed because nothing answered is tried again after these pauses.
const RETRIES: [Duration; 2] = [Duration::from_millis(300), Duration::from_millis(900)];

pub type Result<T> = std::result::Result<T, ApiError>;

/// What went wrong talking to the gateway. `{error}` is for the person in front of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// The address is no `http://` or `https://` address.
    BadAddress(String),
    /// No answer: refused, timed out, cut, or a name that does not resolve.
    Unreachable(String),
    /// An answer other than 2xx, with the body's `code` and `message`.
    Status { status: u16, code: String, message: String },
    /// The answer is not what the contract says.
    Decode(String),
}

impl ApiError {
    /// The session is missing, expired or revoked.
    pub fn is_signed_out(&self) -> bool {
        matches!(self, Self::Status { status: 401, .. })
    }

    /// The role in this workspace is too low.
    pub fn is_forbidden(&self) -> bool {
        matches!(self, Self::Status { status: 403, .. })
    }

    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Status { status: 404, .. })
    }

    /// Nothing answered, or the edge says that nothing behind it does.
    pub fn is_unreachable(&self) -> bool {
        matches!(self, Self::Unreachable(_) | Self::Status { status: 502..=504, .. })
    }

    /// The role the refused call asked for: the services say `requires the admin role`.
    pub fn required_role(&self) -> Option<&str> {
        match self {
            Self::Status {
                status: 403, message, ..
            } => {
                let after = message.split("requires the ").nth(1)?;
                after.split(" role").next().filter(|role| !role.contains(' '))
            }
            _ => None,
        }
    }

    /// A few words over the message.
    pub fn title(&self) -> String {
        if let Some(role) = self.required_role() {
            return format!("You need the {role} role");
        }
        match self {
            Self::BadAddress(_) => "Not an address",
            Self::Unreachable(_) => "The server does not answer",
            Self::Decode(_) => "The server answered something else",
            Self::Status { status, .. } => match status {
                400 | 422 => "Invalid request",
                401 => "Signed out",
                403 => "Not allowed",
                404 => "Not found",
                409 => "Conflict",
                412 => "Not possible right now",
                429 => "Too many requests",
                502..=504 => "The service does not answer",
                _ => "The request failed",
            },
        }
        .into()
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadAddress(why) | Self::Unreachable(why) => f.write_str(why),
            Self::Status { message, .. } => f.write_str(message),
            Self::Decode(why) => write!(f, "This app and the server do not understand each other: {why}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// Query parameters in the order of the contract.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Query(Vec<(&'static str, String)>);

/// A value of the query string.
pub(crate) trait Word {
    fn word(&self) -> String;
}

macro_rules! words {
    ($($kind:ty),*) => { $(impl Word for $kind { fn word(&self) -> String { self.to_string() } })* };
}
words!(String, bool, i64, f64);

impl Word for chrono::DateTime<chrono::Utc> {
    fn word(&self) -> String {
        self.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
    }
}

/// The enums of the models print their word.
macro_rules! enum_words {
    ($($kind:ident),* $(,)?) => { $(impl Word for crate::models::$kind { fn word(&self) -> String { self.to_string() } })* };
}
enum_words!(ApprovalStatus, FactCategory, FactKind);

impl Query {
    pub fn none() -> Self {
        Self::default()
    }

    /// Adds a parameter; an absent or empty one is left out.
    pub fn with<T: Word>(mut self, key: &'static str, value: Option<&T>) -> Self {
        if let Some(word) = value.map(Word::word).filter(|w| !w.is_empty()) {
            self.0.push((key, word));
        }
        self
    }

    pub fn text(mut self, key: &'static str, value: &str) -> Self {
        self.0.push((key, value.to_owned()));
        self
    }

    /// `?a=1&b=2`, or nothing.
    pub fn encoded(&self) -> String {
        let pairs: Vec<String> = self
            .0
            .iter()
            .map(|(key, value)| format!("{key}={}", seg(value)))
            .collect();
        if pairs.is_empty() {
            String::new()
        } else {
            format!("?{}", pairs.join("&"))
        }
    }
}

/// Percent-encodes everything but the unreserved characters: for one path segment or query value.
pub fn seg(text: impl fmt::Display) -> String {
    let mut out = String::new();
    for byte in text.to_string().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The server's address as it is kept: scheme, host and port, no path and no slash at the end. What
/// is typed without a scheme gets `https://`, or `http://` on this machine.
pub fn normalize_server(typed: &str) -> Result<String> {
    let typed = typed.trim().trim_end_matches('/');
    let refuse = |why: &str| Err(ApiError::BadAddress(format!("“{typed}” {why}")));
    if typed.is_empty() {
        return Err(ApiError::BadAddress("Enter the address of your SDI server.".into()));
    }
    let (scheme, rest) = match typed.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None if is_loopback(host_of(typed)) => ("http".into(), typed),
        None => ("https".into(), typed),
    };
    if scheme != "http" && scheme != "https" {
        return refuse("is not an http:// or https:// address.");
    }
    // A path is dropped: people paste the address of a page.
    let origin = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if origin.is_empty() || origin.contains('@') || origin.contains(char::is_whitespace) {
        return refuse("is not the address of a server.");
    }
    if let Some((_, port)) = origin.rsplit_once(':')
        && !origin.ends_with(']')
        && port.parse::<u16>().is_err()
    {
        return refuse("has a port that is no number.");
    }
    Ok(format!("{scheme}://{}", origin.to_ascii_lowercase()))
}

fn host_of(origin: &str) -> &str {
    let origin = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    let origin = origin.split('/').next().unwrap_or_default();
    match origin.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => origin.split(':').next().unwrap_or_default(),
    }
}

/// Whether a host is this machine.
fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Who asks: the session and the workspace every request carries.
#[derive(Default)]
struct Identity {
    session: Option<String>,
    workspace: Option<String>,
}

/// A gateway. All calls block.
pub struct Client {
    server: String,
    agent: ureq::Agent,
    stream_agent: ureq::Agent,
    identity: RwLock<Identity>,
    samples: Option<Samples>,
}

impl fmt::Debug for Client {
    /// Never the session.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// `server` is what [`normalize_server`] accepts.
    pub fn new(server: &str) -> Result<Self> {
        let server = normalize_server(server)?;
        let local = is_loopback(host_of(&server));
        Ok(Self {
            agent: agent(Some(TIMEOUT), local),
            // A stream is reopened after a while, so that one that died silently is noticed.
            stream_agent: agent(None, local),
            server,
            identity: RwLock::default(),
            samples: None,
        })
    }

    /// A client that answers from the JSON files of a folder: pictures, tests, a look around.
    pub fn samples(folder: impl Into<PathBuf>) -> Self {
        Self {
            server: "sample data".into(),
            agent: agent(None, true),
            stream_agent: agent(None, true),
            identity: RwLock::default(),
            samples: Some(Samples::new(folder.into())),
        }
    }

    /// Whether this client answers from files.
    pub fn is_samples(&self) -> bool {
        self.samples.is_some()
    }

    /// The server's address, without a slash at the end.
    pub fn server(&self) -> &str {
        &self.server
    }

    /// Whether the address is this machine.
    pub fn is_local(&self) -> bool {
        is_loopback(host_of(&self.server))
    }

    /// Requests carry this session from now on.
    pub fn set_session(&self, token: Option<String>) {
        self.identity.write().unwrap_or_else(PoisonError::into_inner).session = token;
    }

    /// The session requests carry.
    pub fn session(&self) -> Option<String> {
        self.identity
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .session
            .clone()
    }

    /// Requests are about this workspace from now on.
    pub fn set_workspace(&self, id: Option<String>) {
        self.identity.write().unwrap_or_else(PoisonError::into_inner).workspace = id;
    }

    /// The workspace requests are about.
    pub fn workspace(&self) -> Option<String> {
        self.identity
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .workspace
            .clone()
    }

    /// One call of the API; `path` starts after `/api/v1`. `api.rs` has a method for each.
    pub(crate) fn send<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        query: Query,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        if let Some(samples) = &self.samples {
            return samples.answer(method, path, &query.encoded());
        }
        let url = format!("{}{API}{path}{}", self.server, query.encoded());
        let body = body
            .map(serde_json::to_vec)
            .transpose()
            .map_err(|e| ApiError::Decode(e.to_string()))?;
        let mut attempt = 0;
        loop {
            match self.once(method, &url, body.as_deref()) {
                // Only a read is repeated: whether a change arrived is not known.
                Err(error) if method == "GET" && error.is_unreachable() && attempt < RETRIES.len() => {
                    std::thread::sleep(RETRIES[attempt]);
                    attempt += 1;
                }
                other => return decode(&other?),
            }
        }
    }

    fn once(&self, method: &str, url: &str, body: Option<&[u8]>) -> Result<Vec<u8>> {
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(url)
            .header("accept", "application/json");
        for (name, value) in self.identity_headers() {
            request = request.header(name, value);
        }
        let sent = match body {
            Some(body) => request
                .header("content-type", "application/json")
                .body(body)
                .map_err(ureq::Error::from)
                .and_then(|r| self.agent.run(r)),
            None if method == "GET" || method == "DELETE" => request
                .body(())
                .map_err(ureq::Error::from)
                .and_then(|r| self.agent.run(r)),
            None => request
                .body(&b""[..])
                .map_err(ureq::Error::from)
                .and_then(|r| self.agent.run(r)),
        };
        let mut response = sent.map_err(|e| self.no_answer(&e))?;
        let status = response.status().as_u16();
        let bytes = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(|e| ApiError::Unreachable(format!("The answer from {} was cut: {e}", self.server)))?;
        if (200..300).contains(&status) {
            Ok(bytes)
        } else {
            Err(refusal(status, &bytes))
        }
    }

    fn identity_headers(&self) -> Vec<(&'static str, String)> {
        let identity = self.identity.read().unwrap_or_else(PoisonError::into_inner);
        let session = identity
            .session
            .as_ref()
            .map(|token| ("cookie", format!("{SESSION_COOKIE}={token}")));
        let workspace = identity.workspace.as_ref().map(|id| (WORKSPACE_HEADER, id.clone()));
        session.into_iter().chain(workspace).collect()
    }

    /// Opens a stream of events and returns its body.
    pub(crate) fn open_stream(&self, path: &str, query: &Query) -> Result<ureq::Body> {
        let url = format!("{}{API}{path}{}", self.server, query.encoded());
        let mut request = self.stream_agent.get(&url).header("accept", "text/event-stream");
        for (name, value) in self.identity_headers() {
            request = request.header(name, value);
        }
        let mut response = request.call().map_err(|e| self.no_answer(&e))?;
        let status = response.status().as_u16();
        if status != 200 {
            let bytes = response
                .body_mut()
                .with_config()
                .limit(64 * 1024)
                .read_to_vec()
                .unwrap_or_default();
            return Err(refusal(status, &bytes));
        }
        Ok(response.into_body())
    }

    /// A `GET` outside the API's JSON, redirects not followed: status, `Location` and cookies.
    pub(crate) fn step(&self, path: &str) -> Result<(u16, Option<String>, Vec<String>)> {
        let response = self
            .agent
            .get(format!("{}{path}", self.server))
            .call()
            .map_err(|e| self.no_answer(&e))?;
        let header = |name: &str| {
            let values = response.headers().get_all(name);
            values
                .iter()
                .filter_map(|v| v.to_str().ok())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        Ok((
            response.status().as_u16(),
            header("location").pop(),
            header("set-cookie"),
        ))
    }

    fn no_answer(&self, error: &ureq::Error) -> ApiError {
        use std::io::ErrorKind::{ConnectionRefused, ConnectionReset, UnexpectedEof};
        let server = &self.server;
        ApiError::Unreachable(match error {
            ureq::Error::Io(e) if e.kind() == ConnectionRefused => format!("Nothing answers at {server}."),
            ureq::Error::Io(e) if matches!(e.kind(), ConnectionReset | UnexpectedEof) => {
                format!("{server} closed the connection before it answered.")
            }
            ureq::Error::Timeout(_) => format!("{server} took too long to answer."),
            ureq::Error::HostNotFound => format!("There is no server named {}.", host_of(server)),
            other => format!("{server} cannot be reached: {other}"),
        })
    }
}

fn agent(timeout: Option<Duration>, local: bool) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(10)))
        .user_agent(concat!("sdi-desktop/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        );
    if local {
        // An HTTP_PROXY in the environment must not catch a server on this machine.
        config = config.proxy(None);
    }
    config = match timeout {
        Some(timeout) => config.timeout_global(Some(timeout)),
        // Streams: the gateway sends something every 15 s; ten minutes later it is opened anew.
        None => config
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(STREAM_LIFE)),
    };
    ureq::Agent::new_with_config(config.build())
}

/// How long one connection of a stream lives.
pub(crate) const STREAM_LIFE: Duration = Duration::from_secs(10 * 60);

/// The error in a body that is not 2xx: `{"code":…,"message":…}`, or its first words.
fn refusal(status: u16, bytes: &[u8]) -> ApiError {
    let body: Value = serde_json::from_slice(bytes).unwrap_or_default();
    let word = |key: &str| body[key].as_str().map(str::to_owned).filter(|w| !w.is_empty());
    let message = word("message").unwrap_or_else(|| match status {
        401 => "Sign in to go on.".into(),
        502..=504 => "A service behind the gateway does not answer. Nothing was changed.".into(),
        _ => format!("The server answered with HTTP {status}."),
    });
    ApiError::Status {
        status,
        code: word("code").unwrap_or_default(),
        message,
    }
}

/// JSON as `T`. An empty body is `null`, which is what `()` is read from.
pub(crate) fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let bytes = if bytes.iter().all(u8::is_ascii_whitespace) {
        b"null"
    } else {
        bytes
    };
    // `()` takes only null, and some of these answers have a body nobody reads.
    if std::any::type_name::<T>() == "()" {
        return serde_json::from_slice(b"null").map_err(|e| ApiError::Decode(e.to_string()));
    }
    serde_json::from_slice(bytes).map_err(|e| ApiError::Decode(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_kept_as_its_origin() {
        for (typed, kept) in [
            ("localhost:8080", "http://localhost:8080"),
            ("127.0.0.1:8080/", "http://127.0.0.1:8080"),
            ("[::1]:8080", "http://[::1]:8080"),
            ("sdi.example.com", "https://sdi.example.com"),
            (" https://SDI.example.com/projects/1?x ", "https://sdi.example.com"),
            ("http://sdi.internal:8088", "http://sdi.internal:8088"),
        ] {
            assert_eq!(normalize_server(typed).unwrap(), kept, "{typed}");
        }
        for bad in ["", "ftp://x", "https://", "https://me@host", "host:80x", "a b"] {
            assert!(matches!(normalize_server(bad), Err(ApiError::BadAddress(_))), "{bad}");
        }
    }

    #[test]
    fn a_refusal_shows_the_message_and_names_the_role() {
        let error = refusal(
            403,
            br#"{"code":"forbidden","message":"requires the admin role in this workspace (you are member)"}"#,
        );
        assert_eq!(error.required_role(), Some("admin"));
        assert_eq!(error.title(), "You need the admin role");
        assert!(error.is_forbidden() && !error.is_unreachable());
        assert!(refusal(502, b"<html>").is_unreachable());
        assert_eq!(refusal(500, b"").to_string(), "The server answered with HTTP 500.");
    }

    #[test]
    fn a_query_leaves_out_what_is_absent_and_encodes_the_rest() {
        let query = Query::none()
            .with("projectId", None::<&String>)
            .with("q", Some(&"a b&c/é".to_owned()))
            .with("limit", Some(&20_i64));
        assert_eq!(query.encoded(), "?q=a%20b%26c%2F%C3%A9&limit=20");
        assert_eq!(Query::none().encoded(), "");
    }

    #[test]
    fn nothing_and_a_body_nobody_reads_are_both_unit() {
        assert_eq!(decode::<()>(b""), Ok(()));
        assert_eq!(decode::<()>(b"{\"ok\":true}"), Ok(()));
        assert_eq!(decode::<Vec<i64>>(b"[1]"), Ok(vec![1]));
    }

    #[test]
    fn a_closed_port_is_unreachable_and_its_words_name_the_server() {
        let client = Client::new("http://127.0.0.1:9").unwrap();
        let error = client.system_status().unwrap_err();
        assert!(error.is_unreachable(), "{error:?}");
        assert!(error.to_string().contains("127.0.0.1:9"), "{error}");
    }
}
