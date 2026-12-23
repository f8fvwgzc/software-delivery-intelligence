//! GitHub OAuth sign-in and the session cookie (CONTRACT.md §18).

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use sdi_proto::identity::v1 as identity;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    auth::SESSION_COOKIE,
    dto::{
        identity::{
            CallbackQuery, DesktopQuery, DesktopSession, LoginQuery, Me, RedeemDesktopCodeRequest,
        },
        timestamp,
    },
    error::{ApiError, ApiJson, ApiQuery, ApiResult, ErrorResponses},
    state::{AppState, Auth, Scoped},
};

/// 30 days, like the session (§18).
const COOKIE_MAX_AGE: u64 = 30 * 24 * 60 * 60;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login))
        .routes(routes!(callback))
        .routes(routes!(desktop))
        .routes(routes!(redeem_desktop_code))
        .routes(routes!(logout))
        .routes(routes!(me))
}

/// Whether the browser reached us over TLS: the configured public origin
/// says so, or the edge in front of the replica does through
/// `X-Forwarded-Proto` (nginx and every cloud load balancer set it).
pub fn is_secure(state: &AppState, headers: &HeaderMap) -> bool {
    state.settings.public_url.starts_with("https://")
        || headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .is_some_and(|proto| proto.trim().eq_ignore_ascii_case("https"))
}

fn session_cookie(state: &AppState, headers: &HeaderMap, token: &str, max_age: u64) -> HeaderValue {
    let secure = if is_secure(state, headers) {
        "; Secure"
    } else {
        ""
    };
    format!("{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}")
        .parse()
        .expect("cookie header value")
}

/// A redirect target on the public origin: a path becomes
/// `SDI_PUBLIC_URL` + path, so the `Location` the browser follows is the
/// one the deployment advertises rather than whatever host a replica was
/// reached through behind a proxy. Absolute same-origin targets pass.
pub fn absolute(state: &AppState, target: &str) -> String {
    if target.starts_with('/') && !state.settings.public_url.is_empty() {
        format!("{}{target}", state.settings.public_url)
    } else {
        target.to_owned()
    }
}

/// A path with its query as one value of another query.
pub fn encoded(target: &str) -> String {
    let mut out = String::with_capacity(target.len());
    for byte in target.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A same-origin target: a path, or a URL on the public origin.
fn same_origin(state: &AppState, target: &str) -> bool {
    let is_path =
        target.starts_with('/') && !target.starts_with("//") && !target.starts_with("/\\");
    is_path
        || target
            .strip_prefix(state.settings.public_url.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || rest.starts_with('?'))
}

/// Starts sign-in: redirects to GitHub (or, in dev mode, straight to the
/// callback). `returnTo` must be a path or a URL on the app origin.
#[utoipa::path(
    get,
    path = "/auth/login",
    tag = "auth",
    params(LoginQuery),
    responses(
        (status = 302, description = "Redirect to GitHub's authorize page"),
        ErrorResponses,
    ),
)]
async fn login(
    State(state): State<AppState>,
    ApiQuery(query): ApiQuery<LoginQuery>,
) -> ApiResult<Redirect> {
    let response = state
        .identity()
        .begin_login(identity::BeginLoginRequest {
            return_to: query.return_to.unwrap_or_default(),
        })
        .await?
        .into_inner();
    Ok(Redirect::to(&absolute(&state, &response.authorize_url)))
}

/// Where GitHub sends the user back. Exchanges the code for a session,
/// sets the `sdi_session` cookie and redirects to where sign-in started.
#[utoipa::path(
    get,
    path = "/auth/callback",
    tag = "auth",
    params(CallbackQuery),
    responses(
        (status = 302, description = "Session cookie set; redirect to `returnTo`"),
        ErrorResponses,
    ),
)]
async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    ApiQuery(query): ApiQuery<CallbackQuery>,
) -> ApiResult<Response> {
    if let Some(error) = query.error.filter(|e| !e.is_empty()) {
        return Err(ApiError::bad_request(format!(
            "GitHub refused sign-in: {error}"
        )));
    }
    let (Some(code), Some(login_state)) = (query.code, query.state) else {
        return Err(ApiError::bad_request("code and state are required"));
    };
    let session = state
        .identity()
        .complete_login(identity::CompleteLoginRequest {
            code,
            state: login_state.clone(),
        })
        .await?
        .into_inner();
    // Dev mode has no signed state to carry the target, so it travels in
    // the query; it is still held to the same origin rule.
    let target = match query.return_to {
        Some(target)
            if state.settings.dev_login && login_state == "dev" && same_origin(&state, &target) =>
        {
            target
        }
        _ if !session.return_to.is_empty() => session.return_to,
        _ => "/".to_owned(),
    };
    let mut response = Redirect::to(&absolute(&state, &target)).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie(&state, &headers, &session.token, COOKIE_MAX_AGE),
    );
    Ok(response)
}

/// The browser's last step of the desktop app's sign-in: gives the app a
/// one-time code on the loopback port it listens on (RFC 8252). Only a
/// loopback address is ever redirected to, and the code is worth nothing
/// without the verifier the app kept.
#[utoipa::path(
    get,
    path = "/auth/desktop",
    tag = "auth",
    params(DesktopQuery),
    responses(
        (status = 302, description = "Redirect to the desktop app on 127.0.0.1"),
        ErrorResponses,
    ),
)]
async fn desktop(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: Auth,
    ApiQuery(query): ApiQuery<DesktopQuery>,
) -> ApiResult<Response> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if query.port < 1024 || query.state.is_empty() || !query.state.chars().all(plain) {
        return Err(ApiError::bad_request(
            "port and state must be the app's own",
        ));
    }
    let code = state
        .identity()
        .create_desktop_code(identity::CreateDesktopCodeRequest {
            session_token: auth.token.clone(),
            challenge: query.challenge,
        })
        .await?
        .into_inner();
    let mut response = Redirect::to(&format!(
        "http://127.0.0.1:{}/callback?code={}&state={}",
        query.port, code.code, query.state
    ))
    .into_response();
    // The browser has no further use for its session.
    response
        .headers_mut()
        .insert(header::SET_COOKIE, session_cookie(&state, &headers, "", 0));
    Ok(response)
}

/// Redeems the code of `GET /auth/desktop` for the app's own session. The
/// browser's session ends with it; a code works once, for two minutes.
#[utoipa::path(
    post,
    path = "/auth/desktop/token",
    tag = "auth",
    request_body = RedeemDesktopCodeRequest,
    responses((status = 201, body = DesktopSession), ErrorResponses),
)]
async fn redeem_desktop_code(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<RedeemDesktopCodeRequest>,
) -> ApiResult<(StatusCode, Json<DesktopSession>)> {
    let session = state
        .identity()
        .redeem_desktop_code(identity::RedeemDesktopCodeRequest {
            code: body.code,
            verifier: body.verifier,
        })
        .await?
        .into_inner();
    Ok((
        StatusCode::CREATED,
        Json(DesktopSession {
            token: session.token,
            expires_at: timestamp(session.expires_at.as_ref()),
        }),
    ))
}

/// Revokes the session and clears the cookie.
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    responses((status = 204, description = "Signed out"), ErrorResponses),
)]
async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: Auth,
) -> ApiResult<Response> {
    state
        .identity()
        .revoke_session(identity::RevokeSessionRequest {
            token: auth.token.clone(),
        })
        .await?;
    state.forget_auth(Some(&auth.token), None);
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::SET_COOKIE, session_cookie(&state, &headers, "", 0));
    Ok(response)
}

/// The signed-in user and their workspaces, or 401.
#[utoipa::path(
    get,
    path = "/auth/me",
    tag = "auth",
    responses((status = 200, body = Me), ErrorResponses),
)]
async fn me(scoped: Scoped, auth: Auth) -> ApiResult<Json<Me>> {
    let workspaces = super::workspaces::list_for(&scoped, &auth.user.id).await?;
    Ok(Json(Me {
        user: auth.user,
        current_workspace_id: auth.principal.workspace_id,
        workspaces,
    }))
}
