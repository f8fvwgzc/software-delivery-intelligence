//! Signing in (CONTRACT.md §18, "The desktop app").
//!
//! The browser does it, as RFC 8252 asks of native apps: the app listens on a loopback port, opens
//! the server's sign-in page with a challenge, and gets a one-time code back on that port. Only the
//! app knows the verifier the challenge was made from, so the code is worth nothing to anyone who
//! sees it. A development server without GitHub's OAuth signs in at once, without a browser.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest as _, Sha256};

use crate::http::{ApiError, Client, Result, SESSION_COOKIE, seg};
use crate::models::RedeemDesktopCodeRequest;

/// How long the browser may take.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// What the browser shows at the end.
const DONE: &str = include_str!("signed_in.html");

/// How this server signs people in.
pub enum SignIn {
    /// It did: a development server.
    Done(String),
    /// Open [`BrowserSignIn::url`], then wait.
    Browser(BrowserSignIn),
}

/// A sign-in that goes on in the browser.
pub struct BrowserSignIn {
    /// The page to open.
    pub url: String,
    listener: TcpListener,
    state: String,
    verifier: String,
    cancelled: Arc<AtomicBool>,
}

/// Gives up a sign-in from another thread.
#[derive(Clone)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Client {
    /// Starts signing in. The session is not set on the client: the caller keeps it, and does.
    pub fn sign_in(&self) -> Result<SignIn> {
        let (status, location, _) = self.step("/api/v1/auth/login")?;
        let Some(location) = location.filter(|_| (300..400).contains(&status)) else {
            return Err(ApiError::Status {
                status,
                code: "sign_in".into(),
                message: "This server has no way to sign in yet: set up GitHub sign-in on it first.".into(),
            });
        };
        match dev_callback(&location) {
            Some(path) => self.dev_session(path).map(SignIn::Done),
            None => self.browser().map(SignIn::Browser),
        }
    }

    fn dev_session(&self, path: &str) -> Result<String> {
        let (_, _, cookies) = self.step(path)?;
        cookies.iter().find_map(|cookie| session_in(cookie)).ok_or_else(|| {
            ApiError::Decode("the development sign-in gave no session; the identity service's log says why".into())
        })
    }

    fn browser(&self) -> Result<BrowserSignIn> {
        let failed =
            |e: std::io::Error| ApiError::Unreachable(format!("No local port for the browser to answer on: {e}"));
        let listener = TcpListener::bind("127.0.0.1:0").map_err(failed)?;
        listener.set_nonblocking(true).map_err(failed)?;
        let port = listener.local_addr().map_err(failed)?.port();
        let (state, verifier) = (random(), random());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        let back = format!("/api/v1/auth/desktop?port={port}&challenge={challenge}&state={state}");
        Ok(BrowserSignIn {
            url: format!("{}/api/v1/auth/login?returnTo={}", self.server(), seg(back)),
            listener,
            state,
            verifier,
            cancelled: Arc::default(),
        })
    }
}

impl BrowserSignIn {
    pub fn cancel(&self) -> Cancel {
        Cancel(self.cancelled.clone())
    }

    /// Waits for the browser and returns the session. `None` when it was cancelled.
    pub fn wait(self, client: &Client) -> Result<Option<String>> {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            if self.cancelled.load(Ordering::Relaxed) {
                return Ok(None);
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(code) = self.answer(stream) {
                        let body = RedeemDesktopCodeRequest {
                            code,
                            verifier: self.verifier.clone(),
                        };
                        return client.redeem_desktop_code(&body).map(|session| Some(session.token));
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => return Err(ApiError::Unreachable(format!("The browser could not be heard: {e}"))),
            }
        }
        Err(ApiError::Unreachable(
            "The browser did not come back. Try again.".into(),
        ))
    }

    /// One request of the browser: the code in it, if it is the one that is waited for.
    fn answer(&self, stream: TcpStream) -> Option<String> {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut request = String::new();
        BufReader::new(&stream).read_line(&mut request).ok()?;
        let code = code_in(&request, &self.state);
        let (status, body) = if code.is_some() {
            ("200 OK", DONE)
        } else {
            ("404 Not Found", "")
        };
        let _ = write!(
            &stream,
            "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        code
    }
}

/// The path of a development server's own callback in the `Location` of its sign-in.
fn dev_callback(location: &str) -> Option<&str> {
    let path = &location[location.find("/api/v1/auth/callback?")?..];
    let query = path.split_once('?')?.1;
    query.split('&').any(|pair| pair == "code=dev").then_some(path)
}

fn session_in(cookie: &str) -> Option<String> {
    let value = cookie
        .strip_prefix(SESSION_COOKIE)?
        .strip_prefix('=')?
        .split(';')
        .next()?;
    (!value.is_empty()).then(|| value.to_owned())
}

/// The code in `GET /callback?code=…&state=… HTTP/1.1`, if the state is ours.
fn code_in(request: &str, state: &str) -> Option<String> {
    let target = request.strip_prefix("GET ")?.split(' ').next()?;
    let query = target.strip_prefix("/callback?")?;
    let value = |key: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
    };
    (value("state")? == state)
        .then(|| value("code").map(str::to_owned))
        .flatten()
        .filter(|code| !code.is_empty())
}

/// 256 random bits as text that needs no encoding in a URL.
fn random() -> String {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_development_server_is_told_by_its_callback() {
        let dev = "http://localhost:8080/api/v1/auth/callback?code=dev&state=dev";
        assert_eq!(dev_callback(dev), Some("/api/v1/auth/callback?code=dev&state=dev"));
        assert_eq!(
            dev_callback("https://github.com/login/oauth/authorize?client_id=x"),
            None
        );
        assert_eq!(dev_callback("/api/v1/auth/callback?code=devious"), None);
    }

    #[test]
    fn only_the_answer_with_our_state_counts() {
        let line = "GET /callback?code=abc-_1&state=s1 HTTP/1.1\r\n";
        assert_eq!(code_in(line, "s1").as_deref(), Some("abc-_1"));
        assert_eq!(code_in(line, "s2"), None);
        assert_eq!(code_in("GET /favicon.ico HTTP/1.1", "s1"), None);
        assert_eq!(code_in("GET /callback?state=s1 HTTP/1.1", "s1"), None);
    }

    #[test]
    fn the_browser_brings_the_code_and_strangers_do_not_end_the_wait() {
        let client = Client::new("http://127.0.0.1:9").unwrap();
        let sign_in = client.browser().unwrap();
        assert!(
            sign_in
                .url
                .starts_with("http://127.0.0.1:9/api/v1/auth/login?returnTo=%2Fapi%2Fv1%2Fauth%2Fdesktop%3Fport%3D")
        );
        assert!(!sign_in.url.contains(&sign_in.verifier), "the verifier stays here");
        let port = sign_in.listener.local_addr().unwrap().port();
        let ask = |path: String| {
            std::thread::spawn(move || {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(stream, "GET {path} HTTP/1.1\r\nhost: x\r\n\r\n").unwrap();
                let mut answer = String::new();
                BufReader::new(stream).read_line(&mut answer).unwrap();
                answer
            })
        };
        let take = || loop {
            match sign_in.listener.accept() {
                Ok((stream, _)) => return sign_in.answer(stream),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        let stranger = ask("/callback?code=evil&state=guess".into());
        assert_eq!(take(), None);
        assert!(stranger.join().unwrap().contains("404"));
        let browser = ask(format!("/callback?code=c0de&state={}", sign_in.state));
        assert_eq!(take().as_deref(), Some("c0de"));
        assert!(browser.join().unwrap().contains("200"));
    }

    #[test]
    fn a_session_is_read_from_its_cookie() {
        assert_eq!(session_in("sdi_session=t0k; Path=/; HttpOnly").as_deref(), Some("t0k"));
        assert_eq!(session_in("sdi_session=; Max-Age=0"), None);
        assert_eq!(session_in("other=1"), None);
    }
}
