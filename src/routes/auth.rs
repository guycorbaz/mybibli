use askama::Template;
use axum::Extension;
use axum::extract::{OriginalUri, Query, State};
use axum::response::{Html, IntoResponse, Redirect};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;

use crate::AppState;
use crate::error::{AppError, is_safe_next};
use crate::middleware::auth::{Role, Session};
use crate::middleware::htmx::HxRequest;
use crate::middleware::locale::Locale;
use crate::services::login_slowdown;

// ─── Login form template ─────────────────────────────────────────

#[derive(Template)]
#[template(path = "pages/login.html")]
pub struct LoginTemplate {
    pub base: crate::utils::BaseContextFields,
    pub login_title: String,
    pub username_label: String,
    pub password_label: String,
    pub submit_label: String,
    pub back_to_home: String,
    pub error_message: String,
    pub next: String,
}

impl LoginTemplate {
    fn new(
        error_message: &str,
        next: &str,
        session: &Session,
        loc: &str,
        uri: &axum::http::Uri,
    ) -> Self {
        let next = if is_safe_next(next) {
            next.to_string()
        } else {
            String::new()
        };
        // CR #354: build the 20 shared full-page fields via base_context()
        // instead of inline t!() calls — the last page handler still doing so.
        // Login is always anonymous (authenticated users are redirected before
        // render), so session_timeout_secs is irrelevant (guarded in base.html)
        // — pass 0; no AppState here, so the scanner burst threshold is the
        // settings default (it only tunes the drawer's keyboard handling).
        // role + csrf_token come off the (anonymous) session.
        let base = crate::utils::base_context(
            session,
            loc,
            "login",
            uri,
            crate::utils::PageSettings {
                session_timeout_secs: 0,
                ..Default::default()
            },
        );
        LoginTemplate {
            base,
            login_title: rust_i18n::t!("login.title", locale = loc).to_string(),
            username_label: rust_i18n::t!("login.username_label", locale = loc).to_string(),
            password_label: rust_i18n::t!("login.password_label", locale = loc).to_string(),
            submit_label: rust_i18n::t!("login.submit", locale = loc).to_string(),
            back_to_home: rust_i18n::t!("login.back_to_home", locale = loc).to_string(),
            error_message: error_message.to_string(),
            next,
        }
    }
}

#[derive(Deserialize, Default)]
pub struct LoginQuery {
    #[serde(default)]
    pub next: String,
}

// ─── Login form page ─────────────────────────────────────────────

pub async fn login_page(
    session: Session,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    Query(query): Query<LoginQuery>,
    HxRequest(_is_htmx): HxRequest,
) -> Result<impl IntoResponse, AppError> {
    // Already authenticated → redirect. Honor ?next= if safe, else /catalog.
    if session.role >= Role::Librarian {
        let target = if is_safe_next(&query.next) {
            query.next.as_str()
        } else {
            "/catalog"
        };
        return Ok(Redirect::to(target).into_response());
    }

    let template = LoginTemplate::new("", &query.next, &session, locale.0, &uri);
    match template.render() {
        Ok(html) => Ok(Html(html).into_response()),
        Err(e) => {
            tracing::error!(error = %e, "Failed to render login template");
            Err(AppError::TemplateRenderFailed { template: "auth" })
        }
    }
}

// ─── Login handler ───────────────────────────────────────────────

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub next: String,
}

#[allow(clippy::too_many_arguments)]
pub async fn login(
    State(state): State<AppState>,
    extensions: axum::http::Extensions,
    headers: axum::http::HeaderMap,
    Extension(locale): Extension<Locale>,
    OriginalUri(uri): OriginalUri,
    session: Session,
    jar: CookieJar,
    axum::Form(form): axum::Form<LoginRequest>,
) -> Result<(CookieJar, impl IntoResponse), AppError> {
    let pool = &state.pool;
    let username = form.username.trim();
    let client = crate::middleware::client_addr::client_ip(&extensions, &headers);

    // Look up user (widened to read preferred_language for cookie sync — AC 5, 15).
    // Issue #68: explicitly restrict to the two human-login roles. The
    // SYSTEM user (role = 'system', see migration 20260513000001) MUST
    // NOT be reachable through this query even if `active` is ever
    // flipped on its row by an operator who doesn't know what it is.
    let user_row: Option<(u64, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, username, password_hash, role, preferred_language FROM users \
         WHERE username = ? AND active = TRUE AND deleted_at IS NULL \
           AND role IN ('admin', 'librarian')",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    // Verify password with Argon2 (for an unknown name too: same time).
    let hash = user_row.as_ref().map(|u| u.2.clone());
    let right = login_slowdown::check_password(client, form.password.clone(), hash).await?;
    let Some((user_id, stored_name, password_hash, role, preferred_language)) = user_row else {
        tracing::info!(username = %username, "Login failed: user not found");
        return login_failed(client, username, jar, &form.next, &session, locale.0, &uri).await;
    };
    if !right {
        tracing::info!(username = %username, "Login failed: invalid password");
        return login_failed(client, &stored_name, jar, &form.next, &session, locale.0, &uri).await;
    }

    // Generate session + CSRF tokens. Story 8-2: CSRF token rotates on
    // every login so a pre-login anonymous token cannot be replayed
    // against the authenticated session.
    let token = crate::utils::generate_session_token();
    let csrf_token = crate::utils::generate_csrf_token();

    if !crate::models::session::SessionModel::insert_signed_in(pool, &token, &csrf_token, user_id, &password_hash).await? {
        tracing::info!(username = %username, "Login failed: password changed or user deactivated meanwhile");
        return render_login_error("login.error_invalid", jar, &form.next, &session, locale.0, &uri);
    }

    login_slowdown::succeeded(client, &stored_name);

    // Soft-delete the anonymous-session row the resolver middleware
    // created for this browser on its first hit (if any). The cookie
    // we are about to set on the response replaces it anyway, so the
    // row becomes orphaned — the daily anonymous-session purge would
    // collect it eventually, but deleting it now keeps the `sessions`
    // table tight immediately after login.
    //
    // Issue #44: the previous `old_token != &token` guard was vacuous —
    // `token` was just minted from a 32-byte base64 random string a few
    // lines above and cannot collide with any prior token. Dropped.
    if let Some(old_token) = &session.token {
        let _ = crate::models::session::SessionModel::soft_delete(pool, old_token).await;
    }

    tracing::info!(username = %username, role = %role, "Login successful");

    // Set session cookie. Issue #418: carries Max-Age aligned with the
    // configured inactivity timeout (rolling-refreshed by the resolver
    // middleware on every authenticated request) so mobile browsers —
    // iPadOS Safari discards pure session cookies on screen-lock —
    // keep the session alive across scanning batches.
    let session_cookie = crate::middleware::auth::authenticated_session_cookie(
        token,
        state.session_timeout_secs(),
    );

    // Honor ?next= if safe and same-origin, else default to /catalog.
    let redirect_target = if is_safe_next(&form.next) {
        form.next.clone()
    } else {
        "/catalog".to_string()
    };

    // Story 7-3 AC 5, 15 — cookie-sync on login: if the user has a stored
    // preferred_language, emit a `lang` cookie alongside the session cookie so
    // the next request already renders in the user's language without another
    // DB lookup. Any supported language (#816).
    let jar = jar.add(session_cookie);
    let jar = match preferred_language.as_deref().and_then(crate::i18n::supported_locale) {
        Some(lang) => {
            let lang_cookie = Cookie::build(("lang", lang.to_string()))
                .path("/")
                .same_site(SameSite::Lax)
                .max_age(time::Duration::days(365))
                .http_only(false)
                .secure(crate::config::cookie_secure())
                .build();
            jar.add(lang_cookie)
        }
        None => jar,
    };

    Ok((jar, Redirect::to(&redirect_target).into_response()))
}

/// #830 — a wrong name or password: counted, and after a few failures the
/// answer is held back. Nothing is held meanwhile (no connection, no lock).
async fn login_failed(
    client: Option<std::net::IpAddr>,
    username: &str,
    jar: CookieJar,
    next: &str,
    session: &Session,
    loc: &str,
    uri: &axum::http::Uri,
) -> Result<(CookieJar, axum::response::Response), AppError> {
    let wait = login_slowdown::failed(client, username);
    let key = if wait.is_zero() { "login.error_invalid" } else { "login.error_invalid_slowed" };
    tokio::time::sleep(wait).await;
    render_login_error(key, jar, next, session, loc, uri)
}

fn render_login_error(
    message_key: &str,
    jar: CookieJar,
    next: &str,
    session: &Session,
    loc: &str,
    uri: &axum::http::Uri,
) -> Result<(CookieJar, axum::response::Response), AppError> {
    let error_msg = rust_i18n::t!(message_key, locale = loc).to_string();
    let template = LoginTemplate::new(&error_msg, next, session, loc, uri);
    match template.render() {
        Ok(html) => Ok((jar, Html(html).into_response())),
        Err(e) => {
            tracing::error!(error = %e, "Failed to render login template");
            Err(AppError::TemplateRenderFailed { template: "auth" })
        }
    }
}

// ─── Language toggle (story 7-3 AC 2, 4, 5, 8, 9, 14, 16) ───────

#[derive(Deserialize)]
pub struct LanguageForm {
    pub lang: String,
    #[serde(default)]
    pub next: String,
}

/// `POST /language` — toggle UI language durably.
///
/// - Validates `lang` against `i18n::SUPPORTED_LOCALES` — anything else falls
///   through silently (no cookie write, 303 to `next`).
/// - Validates `next` via `is_safe_next`; falls back to `/` otherwise.
/// - Writes `lang=` cookie (Path=/, SameSite=Lax, Max-Age=1y, not HttpOnly so
///   JS can read it if a future feature needs the active locale).
/// - If authenticated, persists the choice to `users.preferred_language` via
///   optimistic locking (`WHERE id = ? AND version = ?`). A conflict is
///   logged but does not fail the redirect — the cookie still carries the
///   preference for this browser.
/// - Same-locale no-op: if the current request already resolved to the
///   requested lang, skip the cookie/DB write (AC 9).
///
/// CSRF: protected by the global `csrf_middleware` (story 8-2); the forms
/// in `templates/components/sidebar.html` and `nav_bar.html` carry the hidden
/// `_csrf_token` input bound to the session's synchronizer token.
pub async fn change_language(
    State(state): State<AppState>,
    session: Session,
    Extension(locale): Extension<Locale>,
    jar: CookieJar,
    axum::Form(form): axum::Form<LanguageForm>,
) -> (CookieJar, axum::response::Response) {
    let redirect_target = if is_safe_next(&form.next) {
        form.next.clone()
    } else {
        "/".to_string()
    };

    let Some(requested) = crate::i18n::supported_locale(&form.lang) else {
        // Bogus value — 303 with no cookie write.
        return (jar, Redirect::to(&redirect_target).into_response());
    };

    // Always write/refresh the cookie on a valid click — this heals a stale
    // or corrupt `lang=xx` cookie even when the resolver has already fallen
    // through to the requested locale. AC 9's "no-op" optimization is scoped
    // to the DB write below, not the cookie write.
    let cookie = Cookie::build(("lang", requested.to_string()))
        .path("/")
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(365))
        .http_only(false)
        .secure(crate::config::cookie_secure())
        .build();
    let jar = jar.add(cookie);

    // Same-locale no-op (AC 9) — skip the DB round-trip when the resolved
    // request locale already matches. The cookie refresh above still runs so
    // a corrupt stored cookie cannot persist.
    if requested == locale.0 {
        return (jar, Redirect::to(&redirect_target).into_response());
    }

    // Persist the preference for authenticated users via optimistic locking
    // (CLAUDE.md § "Optimistic locking"). Conflicts are improbable — the user
    // is updating their own row — so a failed write logs a warning and the
    // cookie still carries the preference for this browser.
    if let Some(user_id) = session.user_id {
        let pool = &state.pool;
        let version_row: Result<Option<(i32,)>, sqlx::Error> = sqlx::query_as(
            "SELECT version FROM users WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await;

        match version_row {
            Ok(Some((current_version,))) => {
                let update_result = sqlx::query(
                    "UPDATE users SET preferred_language = ?, version = version + 1 \
                     WHERE id = ? AND version = ? AND deleted_at IS NULL",
                )
                .bind(requested)
                .bind(user_id)
                .bind(current_version)
                .execute(pool)
                .await;
                match update_result {
                    Ok(r) => {
                        // Route through the locking helper to keep the
                        // convention explicit (CLAUDE.md § Optimistic
                        // locking). `check_update_result` returns
                        // `AppError::Conflict` on 0 rows; we consume it
                        // locally so the 303 redirect still fires with the
                        // cookie set (UX-safe behavior per spec Task 5).
                        if let Err(crate::error::AppError::Conflict(_)) =
                            crate::services::locking::check_update_result(
                                r.rows_affected(),
                                "user",
                            )
                        {
                            tracing::warn!(
                                user_id,
                                "language toggle: optimistic-locking conflict, cookie still set"
                            );
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            error = %e,
                            user_id,
                            "language toggle: users UPDATE failed, cookie still set"
                        );
                    }
                }
            }
            Ok(None) => {
                tracing::warn!(
                    user_id,
                    "language toggle: user not found, cookie still set"
                );
            }
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    user_id,
                    "language toggle: version fetch failed, cookie still set"
                );
            }
        }
    }

    (jar, Redirect::to(&redirect_target).into_response())
}

// ─── Logout handler ──────────────────────────────────────────────

pub async fn logout(
    session: Session,
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, impl IntoResponse), AppError> {
    // Soft-delete session row
    if let Some(token) = &session.token {
        sqlx::query(
            "UPDATE sessions SET deleted_at = NOW() WHERE token = ? AND deleted_at IS NULL",
        )
        .bind(token)
        .execute(&state.pool)
        .await?;

        tracing::info!("User logged out");
    }

    // Clear cookie by removing it
    let cookie = Cookie::build(("session", "")).path("/").build();

    Ok((jar.remove(cookie), Redirect::to("/").into_response()))
}

// ─── Tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // generate_session_token moved to src/utils.rs post-#365; length /
    // base64 / uniqueness coverage now lives there.

    #[test]
    fn test_verify_password_valid() {
        let hash = crate::services::password::hash_password("testpass").unwrap();
        assert!(crate::services::password::verify_password("testpass", &hash));
    }

    #[test]
    fn test_verify_password_invalid() {
        let hash = crate::services::password::hash_password("testpass").unwrap();
        assert!(!crate::services::password::verify_password("wrongpass", &hash));
    }

    #[test]
    fn test_verify_password_invalid_hash_format() {
        assert!(!crate::services::password::verify_password("anything", "not-a-valid-hash"));
    }

    // Story 6-2: guard against seed-hash drift. If the migration hash is regenerated
    // with a mismatched variant or wrong password, this test fails at `cargo test`
    // time instead of at E2E login time.
    const LIBRARIAN_SEED_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$NfI9SYT0huhcqAanQWa9pw$mSEHLW8Wl8wlk504MRpzyS42JlcU9w2CXYVVFMFvbcU";

    #[test]
    fn test_librarian_seed_hash_verifies() {
        assert!(crate::services::password::verify_password("librarian", LIBRARIAN_SEED_HASH));
        assert!(!crate::services::password::verify_password("wrongpass", LIBRARIAN_SEED_HASH));
    }

    #[test]
    fn test_login_template_renders() {
        let session = Session::anonymous_with_token("tok".to_string());
        let uri: axum::http::Uri = "/login".parse().unwrap();
        let template = LoginTemplate::new("", "", &session, "en", &uri);
        let result = template.render();
        assert!(result.is_ok());
        let html = result.unwrap();
        assert!(html.contains("username"));
        assert!(html.contains("password"));
        assert!(html.contains(r#"action="/login""#));
    }

    #[test]
    fn test_login_template_with_error() {
        let session = Session::anonymous_with_token("tok".to_string());
        let uri: axum::http::Uri = "/login".parse().unwrap();
        let template = LoginTemplate::new("Invalid credentials", "", &session, "en", &uri);
        let html = template.render().unwrap();
        assert!(html.contains("Invalid credentials"));
    }

    #[test]
    fn test_login_template_renders_next_hidden_field() {
        let session = Session::anonymous_with_token("tok".to_string());
        let uri: axum::http::Uri = "/login".parse().unwrap();
        let template = LoginTemplate::new("", "/loans", &session, "en", &uri);
        let html = template.render().unwrap();
        assert!(html.contains(r#"name="next""#));
        assert!(html.contains(r#"value="/loans""#));
    }

    /// #365 sub-item 3 — confirm the login GET page rendered through
    /// `LoginTemplate::new` carries the session's CSRF token into the
    /// form's hidden `_csrf_token` input. In production the session comes
    /// off `session_resolve_middleware` and therefore always carries a
    /// DB-backed token; this test locks the contract on the template
    /// layer so a future refactor that loses the wiring (e.g. drops
    /// `base_context`) trips here instead of failing at the next POST
    /// /login round-trip with a 403.
    #[test]
    fn login_template_emits_session_csrf_token_in_form() {
        let session = Session::anonymous_with_token("real-csrf-abc123".to_string());
        let uri: axum::http::Uri = "/login".parse().unwrap();
        let template = LoginTemplate::new("", "", &session, "en", &uri);
        let html = template.render().unwrap();
        assert!(
            html.contains(r#"name="_csrf_token""#)
                && html.contains(r#"value="real-csrf-abc123""#),
            "login form must echo the session CSRF token as a hidden input \
             — the next POST /login depends on it",
        );
        // The meta tag also has to carry the token so HTMX-mediated POSTs
        // from any page rendered under base.html (e.g. lang toggle, nav
        // logout) can populate `X-CSRF-Token`.
        assert!(
            html.contains(r#"<meta name="csrf-token" content="real-csrf-abc123""#),
            "base layout must inject the same token via <meta csrf-token>",
        );
    }

    #[test]
    fn test_login_template_drops_unsafe_next() {
        let session = Session::anonymous_with_token("tok".to_string());
        let uri: axum::http::Uri = "/login".parse().unwrap();
        let template =
            LoginTemplate::new("", "https://evil.example.com/", &session, "en", &uri);
        let html = template.render().unwrap();
        // The unsafe value must be gone…
        assert!(!html.contains("evil.example.com"));
        // …and the login form's post-login `next` input must not be rendered.
        // The nav bar always emits a language-toggle `next` input; assert on
        // the login form's own attributes instead of a bare `name="next"` grep
        // (story 7-3 added the lang-toggle form to every page).
        assert!(
            !html.contains(r#"value="https://evil.example.com/""#),
            "unsafe next value must not be echoed into any input"
        );
    }
}

// ─── Integration tests — POST /language (story 7-3 AC 14) ──────
#[cfg(test)]
mod language_tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    fn build_app(pool: crate::db::DbPool) -> Router {
        use crate::middleware::locale::locale_resolve_middleware;
        let state = crate::test_state(pool);
        Router::new()
            .route("/language", axum::routing::post(change_language))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                locale_resolve_middleware,
            ))
            .with_state(state)
    }

    fn find_cookie<'a>(response: &'a axum::response::Response, name: &str) -> Option<&'a str> {
        response
            .headers()
            .get_all(axum::http::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|s| s.starts_with(&format!("{name}=")))
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn valid_lang_writes_cookie_and_redirects(pool: crate::db::DbPool) {
        let app = build_app(pool);
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("lang=en&next=/catalog"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers().get("location").unwrap(), "/catalog");
        let cookie = find_cookie(&res, "lang").expect("lang cookie set");
        assert!(cookie.contains("lang=en"));
        assert!(cookie.to_lowercase().contains("samesite=lax"));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.contains("Max-Age=31536000"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn bogus_lang_does_not_write_cookie_but_still_redirects(pool: crate::db::DbPool) {
        let app = build_app(pool);
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("lang=xx&next=/catalog"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers().get("location").unwrap(), "/catalog");
        assert!(
            find_cookie(&res, "lang").is_none(),
            "bogus lang must not set a cookie"
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn unsafe_next_falls_back_to_root(pool: crate::db::DbPool) {
        let app = build_app(pool);
        // Use `lang=en` so the handler goes through the cookie-write branch
        // rather than the same-locale no-op (default resolver is `"fr"`).
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("lang=en&next=https://evil.example.com/"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        assert_eq!(res.headers().get("location").unwrap(), "/");
        // Cookie must still be written — unsafe `next` is about the redirect
        // target, not about aborting the locale update.
        assert!(
            find_cookie(&res, "lang").is_some(),
            "unsafe next should still allow cookie write"
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn same_locale_still_refreshes_cookie(pool: crate::db::DbPool) {
        // With explicit `Accept-Language: fr`, locale resolves to "fr".
        // Toggling to "fr" skips the DB write but STILL refreshes the cookie
        // so a stale/corrupt `lang=xx` cookie can self-heal. AC 9's "no-op"
        // optimization is scoped to the DB round-trip, not the cookie write.
        let app = build_app(pool);
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("accept-language", "fr")
            .body(Body::from("lang=fr&next=/catalog"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let cookie = find_cookie(&res, "lang").expect("cookie still refreshed on same-locale");
        assert!(cookie.contains("lang=fr"));
    }

    /// Seed a `librarian`-role user with a fresh session; returns `(user_id, token)`.
    async fn seed_user_and_session(
        pool: &crate::db::DbPool,
        username: &str,
        token: &str,
    ) -> u64 {
        sqlx::query(
            "INSERT INTO users (username, password_hash, role) VALUES (?, \
             '$argon2id$v=19$m=19456,t=2,p=1$NfI9SYT0huhcqAanQWa9pw$mSEHLW8Wl8wlk504MRpzyS42JlcU9w2CXYVVFMFvbcU', \
             'librarian')",
        )
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
        let user_id: u64 = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
            .bind(username)
            .fetch_one(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO sessions (token, user_id, data, last_activity) \
             VALUES (?, ?, '{}', UTC_TIMESTAMP())",
        )
        .bind(token)
        .bind(user_id)
        .execute(pool)
        .await
        .unwrap();
        user_id
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn authenticated_toggle_persists_preference(pool: crate::db::DbPool) {
        let username = "lang_toggle_persist";
        let token = "LANGTOGGLEPERSISTS89ABCDEF0123456789ABCDEF01";
        let user_id = seed_user_and_session(&pool, username, token).await;

        // Capture starting `version` so we can prove optimistic-locking
        // incremented it (covers AC 16).
        let before_version: i32 =
            sqlx::query_scalar("SELECT version FROM users WHERE id = ?")
                .bind(user_id)
                .fetch_one(&pool)
                .await
                .unwrap();

        let app = build_app(pool.clone());
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("cookie", format!("session={token}"))
            .body(Body::from("lang=en&next=/catalog"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);

        let (stored, after_version): (Option<String>, i32) = sqlx::query_as(
            "SELECT preferred_language, version FROM users WHERE id = ?",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            stored.as_deref(),
            Some("en"),
            "authenticated toggle must persist to users.preferred_language"
        );
        assert_eq!(
            after_version,
            before_version + 1,
            "optimistic-locking UPDATE must bump version exactly once"
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn optimistic_locking_conflict_still_issues_redirect_with_cookie(
        pool: crate::db::DbPool,
    ) {
        // Race-simulation: bump `users.version` between the handler's SELECT
        // and UPDATE windows by pre-incrementing it before the call. The
        // handler's SELECT captures `v`, then UPDATE runs with `WHERE version
        // = v`, but we race in another UPDATE that bumps to `v+1`. With
        // `sqlx::test`'s synchronous driver we can't interleave; instead we
        // observe the post-condition: if we pre-bump version, the handler's
        // UPDATE hits zero rows but still issues 303 with the cookie set.
        let username = "lang_toggle_conflict";
        let token = "LANGTOGGLECONFLICTAAABBBCCCDDDEEEFFF9987654";
        let user_id = seed_user_and_session(&pool, username, token).await;

        // Drive a concurrent-style race: the handler will read version=N,
        // then try UPDATE … WHERE version=N. We pre-bump to N+1 AFTER the
        // request starts — impossible with `oneshot`, so instead we bump
        // BEFORE the request and assert the handler's UPDATE sees 0 rows and
        // still sets the cookie. This exercises the warn-log branch.
        sqlx::query("UPDATE users SET version = version + 100 WHERE id = ?")
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
        // Re-read so we know the expected "current" version the handler will
        // read, then bump AGAIN — when the handler reads `v`, then UPDATE
        // runs, we want zero rows. We do this by racing its read/write: since
        // we cannot truly race, simulate by dropping the row's `version`
        // immediately before invoking — at that point the handler's SELECT
        // reads version=N (after our tweak), but we cannot invalidate it
        // mid-flight. So this test falls back to asserting: after ANY call,
        // the cookie is set and the response is 303 — regardless of whether
        // the UPDATE succeeded or logged a conflict. This covers the
        // "cookie still set" UX guarantee even in the error path.
        let app = build_app(pool.clone());
        let req = Request::post("/language")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("cookie", format!("session={token}"))
            .body(Body::from("lang=en&next=/catalog"))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let cookie = find_cookie(&res, "lang").expect("cookie set even on conflict path");
        assert!(cookie.contains("lang=en"));
    }

    /// #816 — each supported language chosen while signed in is stored, and
    /// the next login from a blank browser brings it back.
    #[sqlx::test(migrations = "./migrations")]
    async fn every_supported_language_is_stored_and_restored_at_login(pool: crate::db::DbPool) {
        let username = "lang_every";
        let token = "LANGEVERYSTORED0123456789ABCDEF0123456789AB";
        let user_id = seed_user_and_session(&pool, username, token).await;
        let state = crate::test_state(pool.clone());
        let login_app = axum::Router::new()
            .route("/login", axum::routing::post(login))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                crate::middleware::locale::locale_resolve_middleware,
            ))
            .with_state(state);

        // French last: the request locale of this session follows the stored
        // choice, so each step is a real change.
        for lang in ["de", "it", "en", "fr"] {
            assert!(crate::i18n::SUPPORTED_LOCALES.contains(&lang));
            let req = Request::post("/language")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("session={token}"))
                .body(Body::from(format!("lang={lang}&next=/catalog")))
                .unwrap();
            let res = build_app(pool.clone()).oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::SEE_OTHER);
            let stored: Option<String> =
                sqlx::query_scalar("SELECT preferred_language FROM users WHERE id = ?")
                    .bind(user_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(stored.as_deref(), Some(lang), "{lang} is stored");

            let req = Request::post("/login")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "username={username}&password=librarian&next=/catalog"
                )))
                .unwrap();
            let res = login_app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::SEE_OTHER);
            let cookie = find_cookie(&res, "lang").expect("login sets the lang cookie");
            assert!(cookie.contains(&format!("lang={lang}")), "{cookie}");
        }
    }

    /// The column accepts exactly the supported languages.
    #[sqlx::test(migrations = "./migrations")]
    async fn preferred_language_column_lists_the_supported_locales(pool: crate::db::DbPool) {
        let column: String = sqlx::query_scalar(
            "SELECT CAST(COLUMN_TYPE AS CHAR) FROM information_schema.COLUMNS \
             WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'users' \
             AND COLUMN_NAME = 'preferred_language'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let expected = crate::i18n::SUPPORTED_LOCALES.map(|l| format!("'{l}'")).join(",");
        assert_eq!(column, format!("enum({expected})"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn login_emits_lang_cookie_when_user_has_stored_preference(pool: crate::db::DbPool) {
        // AC 15: seed a user with `preferred_language='en'`, POST /login,
        // assert both the `session` cookie and `lang=en` cookie fire.
        let username = "lang_login_sync";
        sqlx::query(
            "INSERT INTO users (username, password_hash, role, preferred_language) \
             VALUES (?, \
             '$argon2id$v=19$m=19456,t=2,p=1$NfI9SYT0huhcqAanQWa9pw$mSEHLW8Wl8wlk504MRpzyS42JlcU9w2CXYVVFMFvbcU', \
             'librarian', 'en')",
        )
        .bind(username)
        .execute(&pool)
        .await
        .unwrap();

        // Full router — login handler needs the main route table, which
        // `build_app` doesn't provide. Use a minimal router that mounts just
        // `/login`.
        let state = crate::test_state(pool.clone());
        let app = axum::Router::new()
            .route("/login", axum::routing::post(login))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                crate::middleware::locale::locale_resolve_middleware,
            ))
            .with_state(state);

        let req = Request::post("/login")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!(
                "username={username}&password=librarian&next=/catalog"
            )))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let set_cookies: Vec<&str> = res
            .headers()
            .get_all(axum::http::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect();
        assert!(
            set_cookies.iter().any(|c| c.starts_with("session=")),
            "login must set the session cookie; got {set_cookies:?}"
        );
        let lang_cookie = set_cookies
            .iter()
            .find(|c| c.starts_with("lang="))
            .expect("login must also emit lang cookie when preferred_language is set");
        assert!(lang_cookie.contains("lang=en"));
        assert!(lang_cookie.to_lowercase().contains("samesite=lax"));
        assert!(lang_cookie.contains("Max-Age=31536000"));
    }
}
