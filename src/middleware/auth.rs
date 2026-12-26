use axum::extract::{FromRequestParts, Request, State};
use axum::http::request;
use axum::middleware::Next;
use axum::response::Response;
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use std::convert::Infallible;

use crate::AppState;
use crate::error::AppError;
use crate::models::session::SessionModel;

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum Role {
    Anonymous,
    Librarian,
    Admin,
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Role::Anonymous => write!(f, "anonymous"),
            Role::Librarian => write!(f, "librarian"),
            Role::Admin => write!(f, "admin"),
        }
    }
}

impl Role {
    pub fn from_db(s: &str) -> Self {
        match s {
            "admin" => Role::Admin,
            "librarian" => Role::Librarian,
            _ => Role::Anonymous,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub token: Option<String>,
    pub user_id: Option<u64>,
    pub role: Role,
    /// Per-session CSRF synchronizer token (story 8-2). Anonymous sessions
    /// also carry a token — the session resolver middleware mints one on
    /// first hit and persists it in the `sessions.csrf_token` column.
    pub csrf_token: String,
    /// Stored per-user UI language (`"fr"` / `"en"`). `None` for anonymous users
    /// and for authenticated users who have not clicked the language toggle.
    pub preferred_language: Option<String>,
    /// Story 11-21 (FR143) — live pending proposals, for the nav badge
    /// and the dashboard indicator. Filled by `session_resolve_middleware`
    /// only for a Librarian+ request that may render a page
    /// ([`wants_pending_count`]); `None` everywhere else (anonymous,
    /// HTMX fragments, a failed count) — the templates then show no badge.
    pub pending_proposals: Option<u64>,
}

impl Session {
    /// Build an anonymous (no DB row) Session carrying the caller-provided
    /// CSRF token. Used by the resolver middleware after minting a fresh
    /// token, and by test fixtures that do not exercise the middleware.
    pub fn anonymous_with_token(csrf_token: String) -> Self {
        Session {
            token: None,
            user_id: None,
            role: Role::Anonymous,
            csrf_token,
            preferred_language: None,
            pending_proposals: None,
        }
    }

    /// `loc` is the request locale (one of `"en"` / `"fr"`, pulled from
    /// `Extension(Locale)` at the handler) and is carried in
    /// `AppError::Forbidden` so the 403 body renders in the user's language
    /// — see issue #219.
    pub fn require_role(&self, min_role: Role, loc: &'static str) -> Result<(), AppError> {
        if self.role >= min_role {
            Ok(())
        } else if self.role == Role::Anonymous {
            Err(AppError::Unauthorized)
        } else {
            Err(AppError::Forbidden(loc))
        }
    }

    /// Like `require_role`, but for GET handlers — if the user is Anonymous, the error
    /// preserves `return_path` so `/login` can bounce them back after sign-in.
    /// Authenticated-but-insufficient still produces `Forbidden` (no point returning to
    /// a page the user can't access anyway). `loc` is the request locale — see #219.
    pub fn require_role_with_return(
        &self,
        min_role: Role,
        return_path: &str,
        loc: &'static str,
    ) -> Result<(), AppError> {
        if self.role >= min_role {
            Ok(())
        } else if self.role == Role::Anonymous {
            Err(AppError::UnauthorizedWithReturn(return_path.to_string()))
        } else {
            Err(AppError::Forbidden(loc))
        }
    }
}

/// Paths the session resolver must NOT walk:
///
/// - `/health` — passive liveness probe (story 9-16). 5s polling during
///   a connection-lost overlay; resolver work + anonymous-row mint would
///   burn ~720 DB writes/hour per stuck tab.
/// - `/static/*`, `/covers/*`, `/logo/*` — `ServeDir` mounts in
///   `routes::build_router`. A single home-page load fans out dozens of
///   asset fetches; running the resolver on each one is wasted DB
///   bandwidth and can saturate the pool under realistic browser
///   concurrency (issue #36).
///
/// - `/api/*` — API-key surfaces (`/api/v1`, the MCP endpoint, cover
///   uploads) read no `Session`; a client calling in a loop would otherwise
///   mint one anonymous `sessions` row per call (story 11-6 for `/api/mcp`,
///   #696 for the rest).
///
/// Uses `csrf::normalize_exempt_path` (issue #40) so that router-equivalent
/// variants (`//static/app.css`, `/static/`) are caught alongside the
/// canonical forms.
pub(crate) fn should_skip_session_resolve(uri_path: &str) -> bool {
    let path = crate::middleware::csrf::normalize_exempt_path(uri_path);
    if path == "/health" {
        return true;
    }
    matches!(path.as_str(), "/static" | "/covers" | "/logo")
        || path.starts_with("/api/")
        || path.starts_with("/static/")
        || path.starts_with("/covers/")
        || path.starts_with("/logo/")
}

/// Marks a request whose `Session` is not stored (#696, #699, #702): it
/// carried no `session` cookie, or one that resolves to no live row (bogus,
/// purged, replayed, expired). Its CSRF token lives in memory only, so the
/// CSRF layer refuses every state-changing request carrying this marker
/// (reason `no_session_cookie`) — except the exempt `POST /login`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnstoredSession;

/// Story 11-21 (AC7) — whether this request renders a page, so the nav
/// badge needs the pending-proposals count. Librarian+ only (anonymous
/// visitors never see the entry, and run no query). Not for:
/// - HTMX requests (`HX-Request: true`): they swap a fragment without the
///   nav — except an htmx history-restore request (htmx 2 sends it with
///   `HX-Request` after a cache miss): some handlers answer it with the
///   full page (e.g. `home()` with an empty query), so it counts;
/// - sub-resources and scripted fetches: when the browser says what it
///   loads (`Sec-Fetch-Dest`), only a `document` counts; otherwise only a
///   request that accepts `text/html` (an `<img>`, a JS `fetch()`
///   autocomplete or a PDF export does not).
///
/// A request with neither header (a plain HTTP client) counts.
pub(crate) fn wants_pending_count(role: &Role, headers: &axum::http::HeaderMap) -> bool {
    if *role < Role::Librarian {
        return false;
    }
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if crate::middleware::htmx::is_htmx(headers) {
        return header("hx-history-restore-request") == Some("true");
    }
    if let Some(dest) = header("sec-fetch-dest") {
        return dest.eq_ignore_ascii_case("document");
    }
    match header("accept") {
        Some(accept) => accept.to_ascii_lowercase().contains("text/html"),
        None => true,
    }
}

/// Build the authenticated-session cookie. Shared by the login handler
/// (`routes/auth.rs::login`), the setup wizard's Step 1
/// (`routes/setup.rs::step_1_submit`), and the rolling refresh in
/// `session_resolve_middleware`.
///
/// Issue #418: the cookie carries `Max-Age` aligned with the configured
/// inactivity timeout. Before the fix it was a pure session cookie (no
/// `Max-Age`), which iPadOS Safari discards on screen-lock — the
/// librarian was logged out between two scanning batches even though
/// the server-side session was still fresh. The server stays
/// authoritative (`SessionModel::is_expired` on `last_activity`); the
/// `Max-Age` only stops the browser from evaporating the cookie early.
/// Each authenticated response re-issues the cookie (rolling window),
/// mirroring the server-side sliding `last_activity` semantics.
pub fn authenticated_session_cookie(token: String, timeout_secs: u64) -> Cookie<'static> {
    Cookie::build(("session", token))
        .http_only(true)
        .path("/")
        .same_site(SameSite::Lax)
        .max_age(time::Duration::seconds(
            timeout_secs.min(i64::MAX as u64) as i64
        ))
        .secure(crate::config::cookie_secure())
        .build()
}

/// Issue #81 guard, shared by the anonymous-mint and rolling-refresh
/// branches of `session_resolve_middleware`: true when the handler
/// already emitted a `session=` Set-Cookie via its own CookieJar
/// (login, logout, setup step 1, …). Without this guard the
/// middleware's cookie lands AFTER the handler's in the response, and
/// clients (per RFC 6265 §5.4 "later cookie wins for same
/// name/domain/path") pick up the wrong one.
fn handler_set_session_cookie(response: &Response) -> bool {
    response
        .headers()
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .any(|v| {
            v.to_str()
                .map(|s| s.starts_with("session=") || s.starts_with("session ="))
                .unwrap_or(false)
        })
}

/// Session resolver middleware. Reads the `session` cookie and resolves
/// its live row (authenticated or anonymous) through
/// `SessionModel::find_resolved`; the resolved `Session` goes into the
/// request extensions, where the `Session` extractor and the CSRF layer
/// read it without a second DB round-trip. A request with no cookie, or
/// with one that names no live row, runs with an unstored session (see
/// [`serve_unstored`]: the row is written only if the response carries its
/// CSRF token).
pub async fn session_resolve_middleware(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    // Story 9-16 / Issue #36 — bypass session resolution for paths that
    // don't need it: the `/health` liveness probe and the static-asset
    // mounts. See `should_skip_session_resolve` doc for rationale.
    if should_skip_session_resolve(request.uri().path()) {
        return next.run(request).await;
    }

    let cookie_token = single_session_cookie(session_cookie_values(request.headers()));
    let timeout_secs = state.session_timeout_secs();

    let stored = match cookie_token.as_deref() {
        Some(token) => resolve_stored(&state, token, timeout_secs).await,
        None => None,
    };
    // D8 / D9 (story 21-7) — no cookie, or a cookie that resolves to no
    // live row: an unstored session, written only if the response uses it.
    let Some(mut session) = stored else {
        return serve_unstored(&state, request, next).await;
    };

    // Issue #418 — rolling cookie refresh: when the request resolved to
    // an existing AUTHENTICATED session, re-issue the session cookie with
    // a fresh `Max-Age` so the browser-side lifetime slides alongside the
    // server-side `last_activity` window. Captured before the session
    // moves into request extensions.
    let refresh_cookie_token = if session.user_id.is_some() {
        session.token.clone()
    } else {
        None
    };

    if wants_pending_count(&session.role, request.headers()) {
        session.pending_proposals =
            match crate::models::proposal::ProposalModel::count_pending(&state.pool).await {
                Ok(n) => Some(n),
                Err(e) => {
                    // A badge is not worth an error page (AC7).
                    tracing::warn!(error = %e, "count_pending failed; rendering no proposals badge");
                    None
                }
            };
    }

    request.extensions_mut().insert(session);
    let mut response = next.run(request).await;

    if let Some(token) = refresh_cookie_token
        && !handler_set_session_cookie(&response)
    {
        // Issue #418 — rolling refresh of the authenticated cookie.
        // Issue #81 guard: login/logout/setup already emit their own
        // `session=` cookie and must win (RFC 6265: the later cookie of
        // the same name wins). `.encoded()` (not `.to_string()`) so the
        // value is byte-identical to what the login handler's CookieJar
        // emitted — base64 tokens carry `/` and `=`, which the jar
        // percent-encodes.
        let cookie = authenticated_session_cookie(token, timeout_secs);
        if let Ok(value) = cookie.encoded().to_string().parse() {
            response
                .headers_mut()
                .append(axum::http::header::SET_COOKIE, value);
        }
    }

    response
}

/// Story 21-7 (D9, #702 / #703) — lazy minting. The request runs with an
/// anonymous session whose session token and CSRF token are drawn now but
/// stored nowhere; the row is written after the handler, and only when the
/// response **carries that CSRF token** (a page, a fragment with a form, a
/// failed login page — anywhere in its body or headers). A redirect, a 304,
/// a JSON answer, an error fragment or a CSRF refusal does not carry it, so
/// it writes nothing and sets no cookie.
///
/// The decision reads the bytes that leave, not what a handler or template
/// says it did: no page can embed an unstored token. If the row cannot be
/// written, the response is replaced by the internal-error answer rather
/// than handing out a token no request could ever use.
///
/// Kept special cases (each not covered by the body check):
/// - `HEAD`: the body is never delivered, so a token in it is used by
///   no-one — a probe would otherwise store a row per request.
/// - a response whose body size is not known up front (a stream — none
///   today): it is passed through unread and stores nothing. A future
///   streamed page embedding the token would then meet the CSRF refusal
///   (fail closed), never accept an unstored token.
/// - a handler that set its own `session=` cookie (a successful login,
///   issue #81) keeps it: nothing is stored over it.
async fn serve_unstored(state: &AppState, mut request: Request, next: Next) -> Response {
    let is_head = request.method() == axum::http::Method::HEAD;
    let request_was_htmx = crate::middleware::htmx::is_htmx(request.headers());
    let locale = crate::middleware::maintenance::locale_of(state, &request);
    let session_token = crate::utils::generate_session_token();
    let csrf_token = crate::utils::generate_csrf_token();
    let ext = request.extensions_mut();
    ext.insert(Session::anonymous_with_token(csrf_token.clone()));
    ext.insert(UnstoredSession);

    let response = next.run(request).await;
    if is_head || handler_set_session_cookie(&response) {
        return response;
    }
    let (parts, body) = response.into_parts();
    if axum::body::HttpBody::size_hint(&body).exact().is_none() {
        let is_html = parts
            .headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.trim_start().to_ascii_lowercase().starts_with("text/html"));
        if is_html {
            // Every body this app builds is sized; an unsized HTML body means
            // an inner layer wrapped or streamed it, and its token (if any)
            // goes out unstored — its forms will meet the refusal.
            tracing::warn!(
                "unsized text/html body passed through the session resolver unread: an inner layer made the body unsized, so a CSRF token in it could be unstored"
            );
        }
        return Response::from_parts(parts, body);
    }
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!(error = %e, "could not read a response body to decide on an anonymous session");
            return error_answer(
                request_was_htmx,
                AppError::Internal("unreadable response body".to_string()),
                locale,
            )
            .await;
        }
    };
    if !response_carries_token(&parts.headers, &bytes, &csrf_token) {
        return Response::from_parts(parts, axum::body::Body::from(bytes));
    }
    if let Err(e) = SessionModel::insert_anonymous(&state.pool, &session_token, &csrf_token).await {
        tracing::warn!(error = %e, "failed to store the anonymous session a response carries");
        return error_answer(request_was_htmx, e, locale).await;
    }

    let mut response = Response::from_parts(parts, axum::body::Body::from(bytes));
    let headers = response.headers_mut();
    // Match cookie lifetime to the 7-day anonymous-purge window so the
    // browser discards a cookie whose DB row the purge task will have
    // deleted.
    let cookie = Cookie::build(("session", session_token))
        .http_only(true)
        .path("/")
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(7))
        .secure(crate::config::cookie_secure())
        .build();
    if let Ok(value) = cookie.to_string().parse() {
        headers.append(axum::http::header::SET_COOKIE, value);
    }
    // #37 — `HX-Trigger: csrf-rotated` + `X-CSRF-Token-Rotated` let a
    // long-lived tab whose row was purged re-sync the token of every form
    // it holds (`static/js/csrf.js`) when an HTMX answer stores a new row.
    // Two headers rather than a JSON HX-Trigger payload: `csrf-rotated`
    // stays comma-mergeable with any trigger the handler emitted.
    headers.append(
        axum::http::HeaderName::from_static("hx-trigger"),
        axum::http::HeaderValue::from_static("csrf-rotated"),
    );
    if let Ok(token_header) = axum::http::HeaderValue::from_str(&csrf_token) {
        headers.insert(
            axum::http::HeaderName::from_static("x-csrf-token-rotated"),
            token_header,
        );
    }
    response
}

/// Whether a response hands out `csrf_token`: anywhere in its body or in a
/// header value. The token is URL-safe base64 (`[A-Za-z0-9_-]`), which HTML
/// escaping, JSON and URL encoding all leave as is, so a byte search finds
/// every embedding.
fn response_carries_token(
    headers: &axum::http::HeaderMap,
    body: &[u8],
    csrf_token: &str,
) -> bool {
    let needle = csrf_token.as_bytes();
    if needle.is_empty() {
        return false;
    }
    let finder = memchr::memmem::Finder::new(needle);
    finder.find(body).is_some() || headers.values().any(|v| finder.find(v.as_bytes()).is_some())
}

/// An error answer from the session layer, shaped as the inner layers shape
/// theirs (the HTMX fragment, or the minimal page for a direct navigation).
/// The resolver runs before the locale layer, so it is given the language
/// (`maintenance::locale_of`, story 23-2).
async fn error_answer(request_was_htmx: bool, error: AppError, locale: &'static str) -> Response {
    use axum::response::IntoResponse;
    let answer = crate::i18n::with_locale(locale, async { error.into_response() }).await;
    crate::middleware::non_htmx_error_wrapper::wrap_error_response(request_was_htmx, answer, locale).await
}

/// The live session row a cookie names, as a `Session`; `None` when the
/// cookie names no live row (bogus, purged, soft-deleted, replayed), an
/// expired authenticated row, or a row of a soft-deleted user — the
/// resolver then serves the request with an unstored session (D8 / D9,
/// story 21-7). Before 21-7 this function also minted the replacement
/// anonymous row; minting is now [`serve_unstored`]'s, and only when the
/// response carries the token.
async fn resolve_stored(state: &AppState, token: &str, timeout_secs: u64) -> Option<Session> {
    let row = match SessionModel::find_resolved(&state.pool, token).await {
        Ok(Some(row)) => row,
        Ok(None) => return None,
        Err(e) => {
            tracing::warn!(error = %e, "session lookup failed — serving the request with an unstored session");
            return None;
        }
    };
    let now = chrono::Utc::now();
    let expired = SessionModel::is_expired(row.last_activity, now, timeout_secs);

    match (row.user_id, row.role.as_deref(), expired) {
        // Happy path — authenticated, user still active, session fresh.
        // Refresh last_activity fire-and-forget.
        (Some(_), Some(role_str), false) => {
            let token_clone = row.token.clone();
            let pool_clone = state.pool.clone();
            tokio::spawn(async move {
                let _ = SessionModel::update_last_activity(&pool_clone, &token_clone).await;
            });
            Some(Session {
                token: Some(row.token),
                user_id: row.user_id,
                role: Role::from_db(role_str),
                csrf_token: row.csrf_token,
                preferred_language: row.preferred_language,
                pending_proposals: None,
            })
        }

        // #41 — inconsistent state. Two shapes share one cleanup:
        //   - `user_id = Some(N)` + `role = None`: the LEFT JOIN excluded
        //     the user because `u.deleted_at IS NOT NULL` (the user was
        //     soft-deleted while the browser kept its cookie);
        //   - `user_id = Some(N)` + `expired = true`: the authenticated
        //     session timed out but the live row still references the user.
        //
        // Soft-delete the orphan row; the request is then served as an
        // unstored anonymous one, so `session.user_id.is_some() ⟺ row
        // references a live authenticated user` holds.
        (Some(_), _, _) => {
            if let Err(e) = SessionModel::soft_delete(&state.pool, &row.token).await {
                // Best-effort cleanup: the next request retries.
                tracing::warn!(
                    error = %e,
                    token = %row.token,
                    "failed to soft-delete inconsistent session row (#41)",
                );
            }
            None
        }

        // Genuinely anonymous row (user_id = None) — reuse it. The row's
        // CSRF token stays stable across requests. No `last_activity`
        // refresh: anonymous rows decay via the 7-day daily purge.
        (None, _, _) => Some(Session {
            token: Some(row.token),
            user_id: None,
            role: Role::Anonymous,
            csrf_token: row.csrf_token,
            preferred_language: None,
            pending_proposals: None,
        }),
    }
}

/// The one session cookie of a request (the resolver composes the two steps
/// below itself, #696; kept for the unit tests of the parsing rules).
#[cfg(test)]
fn extract_session_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    single_session_cookie(session_cookie_values(headers))
}

/// Every non-empty `session=` cookie value across all `Cookie` headers,
/// unquoted and percent-decoded. Several values are possible: a parent-domain
/// shadow cookie rides along the real one (see [`single_session_cookie`]).
fn session_cookie_values(headers: &axum::http::HeaderMap) -> Vec<String> {
    // Collect every `session=` cookie across all `Cookie` headers. A
    // parent-domain attacker (subdomain takeover, stale wildcard cert,
    // etc.) can set a shadow `session=evil; Domain=example.com` that
    // rides alongside the legitimate app-scoped cookie. If more than
    // one `session=` is present we cannot safely pick either — reject
    // outright so the request runs with an unstored session instead of
    // promoting the attacker's value. Also unquotes RFC6265 quoted
    // values (`session="abc"`) and trims inner whitespace.
    //
    // Issue #81 follow-up: percent-decode the cookie value. `axum_extra`'s
    // `Cookie::encoded()` URL-encodes base64 special chars (`/` → `%2F`,
    // `+` → `%2B`, `=` → `%3D`) when serializing the Set-Cookie header.
    // Browsers store the encoded form and send it back verbatim in the
    // Cookie header. The session token in the DB is the raw base64, so
    // without decoding here the lookup misses and every authenticated
    // request lands as anonymous. (The pre-fix #81 cookie collision
    // masked this with a second cookie that happened to be raw.)
    let mut matches: Vec<String> = Vec::new();
    for raw in headers
        .get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
    {
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some(raw_value) = trimmed.strip_prefix("session=") {
                let unquoted = raw_value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(raw_value)
                    .trim();
                if !unquoted.is_empty() {
                    let decoded = percent_encoding::percent_decode_str(unquoted)
                        .decode_utf8_lossy()
                        .into_owned();
                    matches.push(decoded);
                }
            }
        }
    }
    matches
}

/// The one session cookie, or `None` when there is none or more than one
/// (anti-shadowing: neither can safely be picked, the request runs with an
/// unstored session).
fn single_session_cookie(mut matches: Vec<String>) -> Option<String> {
    if matches.len() > 1 {
        tracing::warn!(
            count = matches.len(),
            "multiple `session=` cookies received — rejecting to prevent cookie shadowing"
        );
        return None;
    }
    matches.pop()
}

impl FromRequestParts<crate::AppState> for Session {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut request::Parts,
        state: &crate::AppState,
    ) -> Result<Self, Self::Rejection> {
        // Fast path — session resolver middleware populated the Extension.
        if let Some(session) = parts.extensions.get::<Session>() {
            return Ok(session.clone());
        }

        // Fallback path — tests / routes that do not wire the resolver
        // middleware still need a Session. Read the cookie and look up
        // the authenticated session (anonymous-DB-row minting is
        // middleware-only; the extractor never writes cookies).
        //
        // #365: when the fallback returns an anonymous session, mint a
        // fresh ephemeral CSRF token instead of the historic
        // `String::new()` placeholder. The empty-string fallback was a
        // latent footgun — two anonymous sessions both carrying `""`
        // would treat the empty form-input as a valid CSRF match in the
        // constant-time compare. Production never reaches this path (the
        // resolver middleware always runs first and populates the
        // Extension), but tests that exercise CSRF-protected POSTs
        // without wiring the resolver would otherwise observe the
        // empty-matches-empty surprise.
        let jar = CookieJar::from_request_parts(parts, state)
            .await
            .unwrap_or_default();

        let Some(cookie) = jar.get("session") else {
            return Ok(Session::anonymous_with_token(
                crate::utils::generate_csrf_token(),
            ));
        };

        let token = cookie.value();
        let pool = &state.pool;
        let timeout_secs = state.session_timeout_secs();

        match SessionModel::find_with_role(pool, token).await {
            Ok(Some(row)) => {
                let now = chrono::Utc::now();
                if SessionModel::is_expired(row.last_activity, now, timeout_secs) {
                    return Ok(Session::anonymous_with_token(row.csrf_token));
                }

                let _ = SessionModel::update_last_activity(pool, token).await;

                Ok(Session {
                    token: Some(token.to_string()),
                    user_id: row.user_id,
                    role: Role::from_db(&row.role),
                    csrf_token: row.csrf_token,
                    preferred_language: row.preferred_language,
                    pending_proposals: None,
                })
            }
            _ => Ok(Session::anonymous_with_token(
                crate::utils::generate_csrf_token(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anon() -> Session {
        Session::anonymous_with_token(String::new())
    }

    #[test]
    fn test_role_display() {
        assert_eq!(Role::Anonymous.to_string(), "anonymous");
        assert_eq!(Role::Librarian.to_string(), "librarian");
        assert_eq!(Role::Admin.to_string(), "admin");
    }

    #[test]
    fn test_role_from_db() {
        assert_eq!(Role::from_db("librarian"), Role::Librarian);
        assert_eq!(Role::from_db("admin"), Role::Admin);
        assert_eq!(Role::from_db("unknown"), Role::Anonymous);
    }

    #[test]
    fn test_role_ordering() {
        assert!(Role::Anonymous < Role::Librarian);
        assert!(Role::Librarian < Role::Admin);
    }

    // ─── Story 11-21 — which requests count pending proposals ─────

    fn headers(pairs: &[(&'static str, &'static str)]) -> axum::http::HeaderMap {
        let mut h = axum::http::HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, axum::http::HeaderValue::from_static(v));
        }
        h
    }

    #[test]
    fn pending_count_only_for_librarian_and_admin() {
        let page = headers(&[]);
        assert!(!wants_pending_count(&Role::Anonymous, &page));
        assert!(wants_pending_count(&Role::Librarian, &page));
        assert!(wants_pending_count(&Role::Admin, &page));
    }

    #[test]
    fn pending_count_skipped_for_htmx_requests() {
        let htmx = headers(&[("hx-request", "true")]);
        assert!(!wants_pending_count(&Role::Admin, &htmx));
        let restore = headers(&[("hx-request", "true"), ("hx-history-restore-request", "true")]);
        assert!(wants_pending_count(&Role::Admin, &restore), "may re-render the page");
        assert!(!wants_pending_count(&Role::Anonymous, &restore));
        // A value other than "true" is not an HTMX request (as `HxRequest`).
        assert!(wants_pending_count(&Role::Admin, &headers(&[("hx-request", "false")])));
    }

    #[test]
    fn pending_count_only_for_documents_when_the_browser_says() {
        let doc = headers(&[("sec-fetch-dest", "document"), ("accept", "text/html")]);
        assert!(wants_pending_count(&Role::Librarian, &doc));
        // Sec-Fetch-Dest wins over Accept, case-insensitively.
        let doc_any = headers(&[("sec-fetch-dest", "Document"), ("accept", "*/*")]);
        assert!(wants_pending_count(&Role::Librarian, &doc_any));
        for dest in ["image", "empty", "script", "iframe"] {
            let h = headers(&[("sec-fetch-dest", dest), ("accept", "text/html")]);
            assert!(!wants_pending_count(&Role::Librarian, &h), "{dest}");
        }
    }

    #[test]
    fn pending_count_without_fetch_metadata_needs_html() {
        let page = headers(&[("accept", "text/html,application/xhtml+xml,*/*;q=0.8")]);
        assert!(wants_pending_count(&Role::Admin, &page));
        assert!(!wants_pending_count(&Role::Admin, &headers(&[("accept", "*/*")])));
        assert!(!wants_pending_count(&Role::Admin, &headers(&[("accept", "image/avif,image/webp")])));
        assert!(!wants_pending_count(&Role::Admin, &headers(&[("accept", "application/json")])));
    }

    /// Issue #36 — session resolver must not run on static-asset fetches
    /// (`/static`, `/covers`, `/logo`) nor on the `/health` liveness probe.
    /// Pre-fix, a single home-page load fanned out dozens of `ServeDir` hits,
    /// each triggering a session row read + potential anonymous-row INSERT.
    #[test]
    fn should_skip_session_resolve_static_assets() {
        // Story 16-4 — an agent's upload carries a key, never a session.
        assert!(should_skip_session_resolve("/api/v1/cover-uploads"));
        assert!(should_skip_session_resolve("/static/app.css"));
        assert!(should_skip_session_resolve("/static/js/htmx.min.js"));
        assert!(should_skip_session_resolve("/covers/cache/abc.jpg"));
        assert!(should_skip_session_resolve("/logo/svg/mybibli-icon.svg"));
    }

    /// #696 — every API-key surface, not only `/api/mcp` (story 11-6).
    #[test]
    fn should_skip_session_resolve_api_paths() {
        assert!(should_skip_session_resolve("/api/mcp"));
        assert!(should_skip_session_resolve("//api/mcp"));
        assert!(should_skip_session_resolve("/api/v1/titles"));
        assert!(!should_skip_session_resolve("/apix"));
        assert!(!should_skip_session_resolve("/apidocs"));
    }

    /// Story 21-7 (D9) — the token search finds the token in the body or
    /// a header, and nothing else.
    #[test]
    fn response_carries_token_reads_body_and_headers() {
        let token = "AbC-_0123456789abcdefghijklmnopqrstuvwxyzAB";
        let none = axum::http::HeaderMap::new();
        let page = format!(r#"<meta name="csrf-token" content="{token}">"#);
        assert!(response_carries_token(&none, page.as_bytes(), token));
        assert!(!response_carries_token(&none, b"<p>no form here</p>", token));
        assert!(!response_carries_token(&none, b"", token));
        // A prefix is not the token.
        assert!(!response_carries_token(&none, &token.as_bytes()[..42], token));
        let mut h = axum::http::HeaderMap::new();
        h.insert("x-something", axum::http::HeaderValue::from_str(token).unwrap());
        assert!(response_carries_token(&h, b"", token));
        // An empty token never matches (defence in depth).
        assert!(!response_carries_token(&none, b"anything", ""));
    }

    #[test]
    fn should_skip_session_resolve_static_root() {
        // Mount-point roots themselves — Axum's ServeDir handles a bare
        // request to the mount root; bypass the resolver here too.
        assert!(should_skip_session_resolve("/static"));
        assert!(should_skip_session_resolve("/covers"));
        assert!(should_skip_session_resolve("/logo"));
    }

    #[test]
    fn should_skip_session_resolve_health_probe() {
        // Story 9-16 invariant: `/health` is DB-side-effect-free.
        assert!(should_skip_session_resolve("/health"));
    }

    #[test]
    fn should_skip_session_resolve_handles_normalized_variants() {
        // Issue #40 normalization composes: `//static/app.css` and
        // `/static/app.css/` both route to the same asset and must bypass.
        assert!(should_skip_session_resolve("//static/app.css"));
        assert!(should_skip_session_resolve("/static/app.css/"));
        assert!(should_skip_session_resolve("//health"));
    }

    #[test]
    fn should_skip_session_resolve_runs_for_dynamic_routes() {
        // Negative cases — these MUST hit the resolver (or login redirect / etc.).
        assert!(!should_skip_session_resolve("/"));
        assert!(!should_skip_session_resolve("/catalog"));
        assert!(!should_skip_session_resolve("/title/42"));
        assert!(!should_skip_session_resolve("/admin"));
        assert!(!should_skip_session_resolve("/login"));
        // Defense against path-prefix attacks pretending to be static.
        assert!(!should_skip_session_resolve("/staticfoo"));
        assert!(!should_skip_session_resolve("/static-bypass"));
        assert!(!should_skip_session_resolve("/coverstuff"));
    }

    #[test]
    fn test_require_role_librarian_ok() {
        let session = Session {
            token: Some("test".to_string()),
            user_id: Some(1),
            role: Role::Librarian,
            csrf_token: String::new(),
            preferred_language: None,
            pending_proposals: None,
        };
        assert!(session.require_role(Role::Librarian, "fr").is_ok());
    }

    #[test]
    fn test_require_role_anonymous_returns_unauthorized() {
        let session = anon();
        match session.require_role(Role::Librarian, "fr") {
            Err(AppError::Unauthorized) => {}
            other => panic!("expected Unauthorized, got {other:?}"),
        }
    }

    #[test]
    fn test_require_role_librarian_insufficient_returns_forbidden() {
        let session = Session {
            token: Some("t".to_string()),
            user_id: Some(1),
            role: Role::Librarian,
            csrf_token: String::new(),
            preferred_language: None,
            pending_proposals: None,
        };
        match session.require_role(Role::Admin, "en") {
            Err(AppError::Forbidden(loc)) => assert_eq!(loc, "en"),
            other => panic!("expected Forbidden, got {other:?}"),
        }
    }

    #[test]
    fn test_require_role_with_return_anonymous_preserves_path() {
        let session = anon();
        match session.require_role_with_return(Role::Librarian, "/loans", "fr") {
            Err(AppError::UnauthorizedWithReturn(next)) => {
                assert_eq!(next, "/loans");
            }
            other => panic!("expected UnauthorizedWithReturn, got {other:?}"),
        }
    }

    #[test]
    fn test_require_role_with_return_librarian_still_forbidden() {
        let session = Session {
            token: Some("t".to_string()),
            user_id: Some(1),
            role: Role::Librarian,
            csrf_token: String::new(),
            preferred_language: None,
            pending_proposals: None,
        };
        match session.require_role_with_return(Role::Admin, "/admin", "fr") {
            Err(AppError::Forbidden(loc)) => assert_eq!(loc, "fr"),
            other => panic!("expected Forbidden, got {other:?}"),
        }
    }

    /// AC #8 role × route matrix. For every combination of (user_role, min_role)
    /// assert the exact error variant (or Ok) so the Anonymous vs Forbidden split
    /// that drives the /login redirect vs 403 cannot regress silently.
    fn make_session(role: Role) -> Session {
        if role == Role::Anonymous {
            anon()
        } else {
            Session {
                token: Some("t".to_string()),
                user_id: Some(1),
                role,
                csrf_token: String::new(),
                preferred_language: None,
                pending_proposals: None,
            }
        }
    }

    #[test]
    fn test_role_gating_matrix_anonymous_vs_librarian_min() {
        match make_session(Role::Anonymous).require_role(Role::Librarian, "fr") {
            Err(AppError::Unauthorized) => {}
            other => panic!("Anonymous/Librarian expected Unauthorized, got {other:?}"),
        }
    }

    #[test]
    fn test_role_gating_matrix_anonymous_vs_admin_min() {
        match make_session(Role::Anonymous).require_role(Role::Admin, "fr") {
            Err(AppError::Unauthorized) => {}
            other => panic!("Anonymous/Admin expected Unauthorized, got {other:?}"),
        }
    }

    #[test]
    fn test_role_gating_matrix_librarian_vs_librarian_min() {
        assert!(
            make_session(Role::Librarian)
                .require_role(Role::Librarian, "fr")
                .is_ok()
        );
    }

    #[test]
    fn test_role_gating_matrix_librarian_vs_admin_min() {
        match make_session(Role::Librarian).require_role(Role::Admin, "fr") {
            Err(AppError::Forbidden(_)) => {}
            other => panic!("Librarian/Admin expected Forbidden, got {other:?}"),
        }
    }

    #[test]
    fn test_role_gating_matrix_admin_vs_librarian_min() {
        assert!(
            make_session(Role::Admin)
                .require_role(Role::Librarian, "fr")
                .is_ok()
        );
    }

    #[test]
    fn test_role_gating_matrix_admin_vs_admin_min() {
        assert!(make_session(Role::Admin).require_role(Role::Admin, "fr").is_ok());
    }

    // ─── Timeout boundary contract (AC 10 / Task 6) ─────────────
    // These exercise the logic the extractor runs on each request. The
    // extractor's side-effectful parts (DB + RwLock + fire-and-forget
    // update) are covered by E2E; here we pin the purely-computational
    // decision that turns a `SessionRow` + clock + timeout into a
    // Session::anonymous_with_token() vs an authenticated `Session`.
    fn decide(row_role: &str, last_activity_offset_secs: i64, timeout_secs: u64) -> Session {
        use crate::models::session::{SessionModel, SessionRow};
        let now = chrono::Utc::now();
        let row = SessionRow {
            token: "t".to_string(),
            user_id: Some(1),
            role: row_role.to_string(),
            csrf_token: "csrf".to_string(),
            last_activity: now - chrono::Duration::seconds(last_activity_offset_secs),
            preferred_language: None,
        };
        if SessionModel::is_expired(row.last_activity, now, timeout_secs) {
            Session::anonymous_with_token(row.csrf_token)
        } else {
            Session {
                token: Some(row.token),
                user_id: row.user_id,
                role: Role::from_db(&row.role),
                csrf_token: row.csrf_token,
                preferred_language: row.preferred_language,
                pending_proposals: None,
            }
        }
    }

    #[test]
    fn test_extractor_decision_within_window_returns_librarian() {
        let s = decide("librarian", 30, 60);
        assert_eq!(s.role, Role::Librarian);
        assert!(s.token.is_some());
    }

    #[test]
    fn test_extractor_decision_past_timeout_returns_anonymous() {
        let s = decide("librarian", 90, 60);
        assert_eq!(s.role, Role::Anonymous);
        assert!(s.token.is_none());
    }

    #[test]
    fn test_extractor_decision_exact_boundary_still_authenticated() {
        // Elapsed == timeout → NOT expired (strict greater-than).
        let s = decide("admin", 60, 60);
        assert_eq!(s.role, Role::Admin);
    }

    #[test]
    fn test_require_role_admin_passes_librarian() {
        let session = Session {
            token: Some("test".to_string()),
            user_id: Some(1),
            role: Role::Admin,
            csrf_token: String::new(),
            preferred_language: None,
            pending_proposals: None,
        };
        assert!(session.require_role(Role::Librarian, "fr").is_ok());
    }

    // generate_csrf_token / generate_session_token live in src/utils.rs
    // post-#365 and carry their own length / charset / uniqueness tests
    // there. No duplicated coverage here.

    #[test]
    fn test_anonymous_with_token_preserves_token() {
        let s = Session::anonymous_with_token("abc".to_string());
        assert_eq!(s.csrf_token, "abc");
        assert_eq!(s.role, Role::Anonymous);
        assert!(s.token.is_none());
        assert!(s.user_id.is_none());
    }

    // ─── #41 — resolver-invariant tests ────────────────────────────
    //
    // After #41, `resolve_stored` upholds the invariant
    //   `session.user_id.is_some() ⟺ row references a live, fresh
    //    authenticated user`.
    // The two inconsistency shapes the issue called out are:
    //   1. session row references a user whose `deleted_at IS NOT NULL`
    //      (admin soft-deleted the user while the user was browsing),
    //   2. session row is authenticated but `last_activity` is older
    //      than the configured timeout.
    // Both soft-delete the stale row so the next request can't pick it
    // up again. Story 21-7: neither mints a replacement row any more — the
    // request runs unstored, and a row is written only if the response
    // carries its token (middleware tests below).

    /// Returns true iff the row exists and `deleted_at IS NULL`.
    async fn session_row_is_live(pool: &crate::db::DbPool, token: &str) -> bool {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT 1 FROM sessions WHERE token = ? AND deleted_at IS NULL")
                .bind(token)
                .fetch_optional(pool)
                .await
                .expect("query ok");
        row.is_some()
    }

    /// Live anonymous rows (the migrations seed one authenticated dev row,
    /// which these tests leave out).
    async fn live_session_rows(pool: &crate::db::DbPool) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM sessions WHERE deleted_at IS NULL AND user_id IS NULL",
        )
            .fetch_one(pool)
            .await
            .expect("count")
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn resolver_cleans_up_session_referencing_soft_deleted_user(
        pool: crate::db::DbPool,
    ) {
        // Insert a librarian, an auth session referencing the user,
        // then soft-delete the user.
        let user_id: u64 = sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES (?, ?, 'librarian')",
        )
        .bind("alice-41")
        .bind("hash")
        .execute(&pool)
        .await
        .expect("insert user")
        .last_insert_id();

        let stale_token = "stale-tok-soft-deleted-user-41";
        sqlx::query(
            "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity) \
             VALUES (?, ?, 'csrf-stale-41', '{}', UTC_TIMESTAMP())",
        )
        .bind(stale_token)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("insert session");

        sqlx::query("UPDATE users SET deleted_at = UTC_TIMESTAMP() WHERE id = ?")
            .bind(user_id)
            .execute(&pool)
            .await
            .expect("soft-delete user");

        assert!(
            session_row_is_live(&pool, stale_token).await,
            "precondition: the stale session row should still be live",
        );

        let state = crate::test_state(pool.clone());
        let session = resolve_stored(&state, stale_token, 7200).await;

        // No stored session: the request runs unstored (D8 / D9).
        assert!(session.is_none());
        assert!(
            !session_row_is_live(&pool, stale_token).await,
            "the stale session row must be soft-deleted after the resolver runs",
        );
        assert_eq!(live_session_rows(&pool).await, 0, "no replacement anonymous row is minted");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn resolver_cleans_up_expired_authenticated_session(pool: crate::db::DbPool) {
        let user_id: u64 = sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES (?, ?, 'admin')",
        )
        .bind("bob-41")
        .bind("hash")
        .execute(&pool)
        .await
        .expect("insert user")
        .last_insert_id();

        let stale_token = "stale-tok-expired-auth-41";
        // last_activity 4 hours ago, timeout 7200s (2h) → expired.
        sqlx::query(
            "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity) \
             VALUES (?, ?, 'csrf-stale-exp-41', '{}', UTC_TIMESTAMP() - INTERVAL 4 HOUR)",
        )
        .bind(stale_token)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("insert session");

        let state = crate::test_state(pool.clone());
        let session = resolve_stored(&state, stale_token, 7200).await;

        assert!(session.is_none());
        assert!(
            !session_row_is_live(&pool, stale_token).await,
            "the expired authenticated row must be soft-deleted",
        );
        assert_eq!(live_session_rows(&pool).await, 0, "no replacement anonymous row is minted");
    }

    /// Genuine anonymous row — the resolver MUST reuse it (no soft-delete).
    /// Locks the third match arm against a future refactor that
    /// "simplifies" the inconsistency cleanup and captures anonymous rows.
    #[sqlx::test(migrations = "./migrations")]
    async fn resolver_reuses_genuine_anonymous_row(pool: crate::db::DbPool) {
        let anon_token = "anon-tok-reuse-41";
        sqlx::query(
            "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity) \
             VALUES (?, NULL, 'csrf-anon-41', '{}', UTC_TIMESTAMP())",
        )
        .bind(anon_token)
        .execute(&pool)
        .await
        .expect("insert anonymous session");

        let state = crate::test_state(pool.clone());
        let session = resolve_stored(&state, anon_token, 7200)
            .await
            .expect("the anonymous row is reused");

        assert_eq!(session.role, Role::Anonymous);
        assert!(session.user_id.is_none());
        assert_eq!(session.token.as_deref(), Some(anon_token));
        assert_eq!(session.csrf_token, "csrf-anon-41");
        assert!(session_row_is_live(&pool, anon_token).await);
        assert_eq!(live_session_rows(&pool).await, 1);
    }

    /// Happy path regression: authenticated + fresh stays authenticated.
    #[sqlx::test(migrations = "./migrations")]
    async fn resolver_returns_fresh_authenticated_session(pool: crate::db::DbPool) {
        let user_id: u64 = sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES (?, ?, 'admin')",
        )
        .bind("carol-41")
        .bind("hash")
        .execute(&pool)
        .await
        .expect("insert user")
        .last_insert_id();

        let token = "auth-fresh-tok-41";
        sqlx::query(
            "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity) \
             VALUES (?, ?, 'csrf-fresh-41', '{}', UTC_TIMESTAMP())",
        )
        .bind(token)
        .bind(user_id)
        .execute(&pool)
        .await
        .expect("insert session");

        let state = crate::test_state(pool.clone());
        let session = resolve_stored(&state, token, 7200)
            .await
            .expect("fresh authenticated session");

        assert_eq!(session.role, Role::Admin);
        assert_eq!(session.user_id, Some(user_id));
        assert_eq!(session.token.as_deref(), Some(token));
        assert_eq!(session.csrf_token, "csrf-fresh-41");
    }

    /// A cookie naming no row at all (bogus, purged) resolves to nothing
    /// and writes nothing (#699).
    #[sqlx::test(migrations = "./migrations")]
    async fn resolver_returns_nothing_for_an_unknown_token(pool: crate::db::DbPool) {
        let state = crate::test_state(pool.clone());
        assert!(resolve_stored(&state, "no-such-token", 7200).await.is_none());
        assert_eq!(live_session_rows(&pool).await, 0);
    }

    // ─── Story 21-7 — lazy minting through the middleware ──────────
    //
    // The resolver alone, in front of handlers that answer each shape
    // the AC names: a page embedding the token, a plain body, a redirect,
    // a 304, JSON and a 404. Each test counts the `sessions` rows.

    async fn page_with_token(session: Session) -> axum::response::Html<String> {
        axum::response::Html(format!(
            r#"<!DOCTYPE html><meta name="csrf-token" content="{}">"#,
            session.csrf_token
        ))
    }

    fn build_resolver_test_app(pool: crate::db::DbPool) -> axum::Router {
        use axum::http::StatusCode;
        use axum::response::IntoResponse;
        use axum::routing::get;
        let state = crate::test_state(pool);
        axum::Router::new()
            .route("/", get(page_with_token))
            .route("/plain", get(|| async { "ok" }))
            .route(
                "/redirect",
                get(|| async { axum::response::Redirect::to("/login") }),
            )
            .route(
                "/not-modified",
                get(|| async { StatusCode::NOT_MODIFIED.into_response() }),
            )
            .route(
                "/json",
                get(|| async { axum::Json(serde_json::json!({"ok": true})) }),
            )
            .route(
                "/missing",
                get(|| async { AppError::NotFound("nothing here".to_string()) }),
            )
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                session_resolve_middleware,
            ))
            .with_state(state)
    }

    async fn send(
        app: axum::Router,
        method: &str,
        uri: &str,
        cookie: Option<&str>,
    ) -> axum::response::Response {
        use tower::ServiceExt;
        let mut req = axum::http::Request::builder().method(method).uri(uri);
        if let Some(c) = cookie {
            req = req.header("cookie", format!("session={c}"));
        }
        app.oneshot(req.body(axum::body::Body::empty()).unwrap())
            .await
            .expect("response")
    }

    fn session_set_cookie(res: &axum::response::Response) -> Option<String> {
        res.headers()
            .get_all(axum::http::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("session="))
            .map(str::to_string)
    }

    async fn body_text(res: axum::response::Response) -> String {
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("body");
        String::from_utf8(bytes.to_vec()).expect("utf-8")
    }

    /// First-hit visitor on a page — the page embeds the token, so the
    /// row is stored with that very token, the cookie names it, and the
    /// #37 pair `HX-Trigger: csrf-rotated` + `X-CSRF-Token-Rotated` goes
    /// out with it. (Before 21-7 the test route answered a bare "ok" and
    /// still minted; a bare body now stores nothing — see the next test.)
    #[sqlx::test(migrations = "./migrations")]
    async fn middleware_emits_csrf_rotated_on_first_visit(pool: crate::db::DbPool) {
        use axum::http::StatusCode;

        let app = build_resolver_test_app(pool.clone());
        let response = send(app, "GET", "/", None).await;
        assert_eq!(response.status(), StatusCode::OK);

        let headers = response.headers();
        let trigger = headers
            .get("hx-trigger")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(
            trigger.split(',').map(str::trim).any(|t| t == "csrf-rotated"),
            "HX-Trigger must contain `csrf-rotated` when a row is stored; got {trigger:?}",
        );
        let rotated = headers
            .get("x-csrf-token-rotated")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        assert_eq!(rotated.len(), 43, "canonical 43-char CSRF token; got {rotated:?}");
        let cookie = session_set_cookie(&response).expect("session cookie");
        assert!(cookie.contains("Max-Age=604800"), "{cookie}");
        assert!(cookie.contains("HttpOnly"), "{cookie}");
        assert!(cookie.contains("SameSite=Lax"), "{cookie}");
        let token = cookie["session=".len()..].split(';').next().unwrap().to_string();

        let html = body_text(response).await;
        assert!(html.contains(&rotated), "the page embeds the stored token");
        let stored: String =
            sqlx::query_scalar("SELECT csrf_token FROM sessions WHERE token = ? AND user_id IS NULL AND deleted_at IS NULL")
                .bind(&token)
                .fetch_one(&pool)
                .await
                .expect("the anonymous row is stored");
        assert_eq!(stored, rotated);
        assert_eq!(live_session_rows(&pool).await, 1);
    }

    /// A cookieless GET whose answer does not carry the token writes no
    /// row and sets no cookie: a plain body, a redirect, a 304, JSON, a
    /// 404 (#702).
    #[sqlx::test(migrations = "./migrations")]
    async fn a_cookieless_get_without_the_token_stores_nothing(pool: crate::db::DbPool) {
        use axum::http::StatusCode;
        for (path, status) in [
            ("/plain", StatusCode::OK),
            ("/redirect", StatusCode::SEE_OTHER),
            ("/not-modified", StatusCode::NOT_MODIFIED),
            ("/json", StatusCode::OK),
            ("/missing", StatusCode::NOT_FOUND),
        ] {
            let res = send(build_resolver_test_app(pool.clone()), "GET", path, None).await;
            assert_eq!(res.status(), status, "{path}");
            assert!(session_set_cookie(&res).is_none(), "{path} set a session cookie");
            assert!(res.headers().get("x-csrf-token-rotated").is_none(), "{path}");
        }
        assert_eq!(live_session_rows(&pool).await, 0);
    }

    /// Kept special case: a HEAD never stores (its body is never read).
    #[sqlx::test(migrations = "./migrations")]
    async fn a_cookieless_head_stores_nothing(pool: crate::db::DbPool) {
        let res = send(build_resolver_test_app(pool.clone()), "HEAD", "/", None).await;
        assert!(session_set_cookie(&res).is_none());
        assert_eq!(live_session_rows(&pool).await, 0);
    }

    /// A dead cookie (no row) on a page view: the page stores a fresh row
    /// and replaces the cookie, with the #37 rotation pair — a long-lived
    /// tab whose row was purged re-syncs on its next page or fragment.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_dead_cookie_on_a_page_view_stores_a_fresh_row(pool: crate::db::DbPool) {
        let res = send(build_resolver_test_app(pool.clone()), "GET", "/", Some("purged-row-token")).await;
        let cookie = session_set_cookie(&res).expect("a fresh cookie");
        assert!(!cookie.starts_with("session=purged-row-token"));
        assert!(res.headers().get("x-csrf-token-rotated").is_some());
        assert_eq!(live_session_rows(&pool).await, 1);

        let res = send(build_resolver_test_app(pool.clone()), "GET", "/plain", Some("purged-row-token")).await;
        assert!(session_set_cookie(&res).is_none());
        assert_eq!(live_session_rows(&pool).await, 1);
    }

    /// Reusable anonymous row — when the cookie still resolves to a
    /// live anonymous session, the resolver returns it as-is. No new
    /// row, no HX-Trigger, no X-CSRF-Token-Rotated.
    #[sqlx::test(migrations = "./migrations")]
    async fn middleware_does_not_rotate_when_session_is_reused(pool: crate::db::DbPool) {
        use axum::http::StatusCode;

        let token = "reuse-tok-37";
        sqlx::query(
            "INSERT INTO sessions (token, user_id, csrf_token, data, last_activity) \
             VALUES (?, NULL, 'csrf-reuse-37', '{}', UTC_TIMESTAMP())",
        )
        .bind(token)
        .execute(&pool)
        .await
        .expect("insert session");

        let response = send(build_resolver_test_app(pool.clone()), "GET", "/", Some(token)).await;
        assert_eq!(response.status(), StatusCode::OK);

        let headers = response.headers();
        let trigger = headers
            .get("hx-trigger")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(
            !trigger.split(',').map(str::trim).any(|t| t == "csrf-rotated"),
            "HX-Trigger must NOT contain `csrf-rotated` when the resolver reuses an existing row; got {trigger:?}",
        );
        assert!(
            headers.get("x-csrf-token-rotated").is_none(),
            "X-CSRF-Token-Rotated must be absent on a reused row",
        );
        assert!(session_set_cookie(&response).is_none());
        assert!(body_text(response).await.contains("csrf-reuse-37"));
        assert_eq!(live_session_rows(&pool).await, 1);
    }

    /// The row cannot be written (database gone): the page that would
    /// hand out an unstored token is replaced by the internal-error answer,
    /// with no cookie — an embedded token is always a stored one.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_page_whose_row_cannot_be_stored_is_not_served(pool: crate::db::DbPool) {
        use axum::http::StatusCode;
        let app = build_resolver_test_app(pool.clone());
        pool.close().await;
        let res = send(app, "GET", "/", None).await;
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(session_set_cookie(&res).is_none());
        let html = body_text(res).await;
        assert!(!html.contains("csrf-token"), "{html}");
        assert!(html.contains("<!DOCTYPE html>"), "direct navigation gets the minimal page: {html}");
    }

    #[test]
    fn test_extract_session_cookie_returns_value() {
        let mut h = axum::http::HeaderMap::new();
        h.insert("cookie", "session=abc123; lang=en".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), Some("abc123".to_string()));
    }

    #[test]
    fn test_extract_session_cookie_returns_none_when_missing() {
        let mut h = axum::http::HeaderMap::new();
        h.insert("cookie", "lang=en".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), None);
    }

    #[test]
    fn test_extract_session_cookie_returns_none_for_empty_value() {
        let mut h = axum::http::HeaderMap::new();
        h.insert("cookie", "session=".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), None);
    }

    #[test]
    fn test_extract_session_cookie_rejects_multiple_session_cookies() {
        // Pass-2 review M1′: a parent-domain attacker setting a shadow
        // `session=evil` must not win over the legitimate cookie.
        // Picking either opens a session-shadowing attack, so we reject.
        let mut h = axum::http::HeaderMap::new();
        h.insert("cookie", "session=victim; session=attacker".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), None);
    }

    #[test]
    fn test_extract_session_cookie_rejects_multiple_session_cookies_across_headers() {
        // Same attack, but split across two Cookie header lines (HTTP/2
        // header folding or a careless proxy). Same rejection.
        let mut h = axum::http::HeaderMap::new();
        h.append("cookie", "session=victim".parse().unwrap());
        h.append("cookie", "session=attacker".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), None);
    }

    #[test]
    fn test_extract_session_cookie_unquotes_rfc6265_quoted_value() {
        // A client that quotes the value (some proxies do) must
        // round-trip to the raw value, not the quoted literal.
        let mut h = axum::http::HeaderMap::new();
        h.insert("cookie", "session=\"abc123\"".parse().unwrap());
        assert_eq!(extract_session_cookie(&h), Some("abc123".to_string()));
    }

    /// Issue #81 follow-up: `axum_extra`'s `Cookie::encoded()` URL-encodes
    /// base64 chars (`/` → `%2F`, `+` → `%2B`, `=` → `%3D`) when serializing
    /// Set-Cookie. Browsers store and replay the encoded form. The session
    /// token in the DB is the raw base64, so the cookie value MUST be
    /// percent-decoded before lookup or every authenticated request hits a
    /// missing-row → anonymous path.
    #[test]
    fn test_extract_session_cookie_percent_decodes_value() {
        let mut h = axum::http::HeaderMap::new();
        // Real-world example: a base64 token containing `/`, `+`, `=`.
        h.insert(
            "cookie",
            "session=ppIIvusnO9b017C7r9dLM2nOl0Yp9uqZMpFuhrNdbG8%3D".parse().unwrap(),
        );
        assert_eq!(
            extract_session_cookie(&h),
            Some("ppIIvusnO9b017C7r9dLM2nOl0Yp9uqZMpFuhrNdbG8=".to_string())
        );

        let mut h2 = axum::http::HeaderMap::new();
        h2.insert(
            "cookie",
            "session=a%2Fb%2Bc%3D".parse().unwrap(),
        );
        assert_eq!(extract_session_cookie(&h2), Some("a/b+c=".to_string()));
    }
}
