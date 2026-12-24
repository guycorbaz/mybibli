use axum::extract::FromRequestParts;
use axum::http::request;
use axum::response::{Html, IntoResponse, Response};
use std::convert::Infallible;

/// Extracts whether the current request is an HTMX request (HX-Request header).
pub struct HxRequest(pub bool);

impl<S: Send + Sync> FromRequestParts<S> for HxRequest {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        Ok(HxRequest(is_htmx(&parts.headers)))
    }
}

/// Whether a request was issued by HTMX (`HX-Request: true`, any case).
pub fn is_htmx(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get("hx-request")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// A redirect to `target` that works for both kinds of request: HTMX never
/// sees a 3xx (the browser follows it inside the XHR and HTMX swaps the
/// target page), so an HTMX request gets `200` + `HX-Redirect`; any other
/// request a `303` + `Location`.
pub fn redirect(target: &'static str, htmx: bool) -> Response {
    use axum::http::{HeaderValue, StatusCode, header};
    let value = HeaderValue::from_static(target);
    let (status, name) = if htmx {
        (StatusCode::OK, header::HeaderName::from_static("hx-redirect"))
    } else {
        (StatusCode::SEE_OTHER, header::LOCATION)
    };
    let mut response = status.into_response();
    response.headers_mut().insert(name, value);
    response
}

/// CR #87 — per-target swap-mode for an OOB update.
///
/// - `Replace` (default): emits `hx-swap-oob="true"` — flushes the entire
///   container on every save. Best for the per-form "latest feedback"
///   UX (admin-users save, reference-data save). On `feedback-list` it
///   emits `innerHTML` (story 19-4): the region element stays.
/// - `Append`: emits `hx-swap-oob="beforeend"` — stacks every entry in
///   the container so multi-action saves (e.g. the provider-keys form
///   updating Google Books + OMDb + TMDb in one submit) surface every
///   sub-action's result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OobSwapMode {
    #[default]
    Replace,
    Append,
}

impl OobSwapMode {
    /// The `hx-swap-oob` value for an update of `target`. Story 19-4
    /// (#689 item 3): a `Replace` of the feedback region swaps its
    /// **content** (`innerHTML`) — an outerHTML swap would put a bare
    /// `<div id="feedback-list">` in its place, dropping `aria-live`,
    /// `aria-relevant` and the page's classes, so later entries would no
    /// longer be announced.
    fn as_hx_attr(self, target: &str) -> &'static str {
        match self {
            OobSwapMode::Replace if target == FEEDBACK_REGION_ID => "innerHTML",
            OobSwapMode::Replace => "true",
            OobSwapMode::Append => "beforeend",
        }
    }
}

/// The id of every page's feedback region (`layouts/base.html`, story 18-5).
const FEEDBACK_REGION_ID: &str = "feedback-list";

/// An out-of-band update to be appended to the response.
#[derive(Debug, Clone, Default)]
pub struct OobUpdate {
    /// CSS-id selector for the target element. Server-controlled today
    /// (every call site passes a literal), but #370 sub-item 4 adds a
    /// defensive sanitization step in `HtmxResponse::body` — if a future
    /// change ever wires user input into a target field, the sanitizer
    /// strips the dangerous chars (`<`, `>`, `"`, `'`, `&`) so the
    /// resulting `<div id="…">` cannot be broken out of.
    pub target: String,
    /// Pre-rendered HTML fragment that replaces (or appends to) the
    /// target. Must already be HTML-safe — callers build it through the
    /// same templates / `feedback_html` helpers as the main response body
    /// and are responsible for escaping any user data they interpolate.
    pub content: String,
    /// CR #87 — defaults to `Replace` to preserve the project-wide pattern
    /// (story 8-3 / 8-4 admin saves). Opt into `Append` per save handler
    /// where a feedback log makes sense.
    pub swap_mode: OobSwapMode,
}

/// Defensive sanitizer for `OobUpdate::target` — strips the five
/// HTML-significant chars so the surrounding `<div id="…">` cannot be
/// broken out of even if a regression ever lets user input flow into a
/// target field. Server-only data today; the sanitizer is belt-and-
/// braces defense in depth (#370 sub-item 4).
fn sanitize_oob_target(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(c, '<' | '>' | '"' | '\'' | '&'))
        .collect()
}

/// Response type for HTMX handlers that may include OOB swaps.
pub struct HtmxResponse {
    pub main: String,
    pub oob: Vec<OobUpdate>,
}

impl HtmxResponse {
    /// Build the response body as HTML — main fragment followed by
    /// `<div id="..." hx-swap-oob="true">` markers for each OOB update.
    /// Factored out of `into_response` so the same body shape can be
    /// re-used by `into_response_with_hx_trigger` (polish-1 AC2).
    ///
    /// #370 sub-item 4: every OOB target is run through
    /// `sanitize_oob_target` so the rendered `id="…"` attribute stays
    /// scalar even if a future caller wires user input through. `content`
    /// stays unsanitized by design — it IS HTML and goes through the
    /// templates / `feedback_html` helpers that escape their own
    /// interpolated data.
    fn body(self) -> String {
        let mut body = self.main;
        for update in &self.oob {
            let target = sanitize_oob_target(&update.target);
            let mode = update.swap_mode.as_hx_attr(&target);
            body.push_str(&format!(
                r#"<div id="{target}" hx-swap-oob="{mode}">{}</div>"#,
                update.content
            ));
        }
        body
    }

    /// Convert into a `Response` with an `HX-Trigger` header attached.
    /// Handlers that want to fire a server-driven client event
    /// (e.g. `modal-close` per polish-1 AC2) use this builder instead
    /// of the bare `IntoResponse` impl. Body shape is identical —
    /// only the response carries the extra header.
    ///
    /// `trigger` is `&'static str` (HeaderValue::from_static) — caller
    /// passes a literal, not user-derived data. No HX-Trigger injection
    /// vector by construction.
    pub fn into_response_with_hx_trigger(self, trigger: &'static str) -> Response {
        self.into_response_with_trigger_header("hx-trigger", trigger)
    }

    /// Story 11-16 — like [`Self::into_response_with_hx_trigger`], but the
    /// event fires **after the swap** (`HX-Trigger-After-Swap`). Needed
    /// when a Pattern A modal Confirm (`#modal-slot`, `static/js/modal.js`)
    /// answers with OOB updates: `HX-Trigger` fires as soon as the
    /// response arrives, `modal.js` then wipes the slot, the Confirm form
    /// (HTMX's context element) is detached, and every OOB target lookup
    /// fails (`htmx:oobErrorNoTarget`).
    pub fn into_response_with_hx_trigger_after_swap(self, trigger: &'static str) -> Response {
        self.into_response_with_trigger_header("hx-trigger-after-swap", trigger)
    }

    /// Story 22-7 — like [`Self::into_response_with_hx_trigger_after_swap`],
    /// with an `HX-Trigger-After-Swap` JSON object naming several events
    /// and their details. htmx fires them in the object's key order, which
    /// is `events`' order here (serde_json would sort a map's keys). The
    /// JSON is written in ASCII (`\uXXXX` escapes): a header is read by
    /// the browser as Latin-1, so a raw "é" in a detail would arrive
    /// garbled.
    pub fn into_response_with_hx_trigger_after_swap_events(
        self,
        events: &[(&str, serde_json::Value)],
    ) -> Response {
        let header = trigger_events_json(events);
        let body = self.body();
        match axum::http::HeaderValue::from_str(&header) {
            Ok(value) => (
                [(
                    axum::http::HeaderName::from_static("hx-trigger-after-swap"),
                    value,
                )],
                Html(body),
            )
                .into_response(),
            // Unreachable: `trigger_events_json` emits printable ASCII only.
            Err(_) => Html(body).into_response(),
        }
    }

    fn into_response_with_trigger_header(
        self,
        header: &'static str,
        trigger: &'static str,
    ) -> Response {
        let body = self.body();
        (
            [(
                axum::http::HeaderName::from_static(header),
                axum::http::HeaderValue::from_static(trigger),
            )],
            Html(body),
        )
            .into_response()
    }
}

/// `value` as compact JSON with every non-ASCII or control character
/// (DEL included, which serde_json leaves raw and a header refuses)
/// escaped as `\uXXXX` (UTF-16, surrogate pairs above the BMP), so it
/// travels in an HTTP header unchanged. Outside strings serde_json emits
/// no control character, so the escapes only ever land inside strings.
pub fn ascii_json(value: &serde_json::Value) -> String {
    let raw = value.to_string();
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c.is_ascii() && !c.is_ascii_control() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

/// `{"<name>": <detail>, …}` in `events`' order, in ASCII (see
/// [`ascii_json`]).
pub fn trigger_events_json(events: &[(&str, serde_json::Value)]) -> String {
    let members: Vec<String> = events
        .iter()
        .map(|(name, detail)| {
            format!(
                "{}:{}",
                ascii_json(&serde_json::Value::String((*name).to_string())),
                ascii_json(detail)
            )
        })
        .collect();
    format!("{{{}}}", members.join(","))
}

impl IntoResponse for HtmxResponse {
    fn into_response(self) -> Response {
        Html(self.body()).into_response()
    }
}

/// Issue #676 — the hint of a refused form field, as it shows in the
/// field's slot. `message` is HTML-escaped here — callers MUST NOT
/// pre-escape.
pub fn field_refusal_html(message: &str) -> String {
    format!(
        r#"<p data-field-error class="mt-1 text-sm font-medium text-red-700 dark:text-red-300">{}</p>"#,
        crate::utils::html_escape(message)
    )
}

/// Issue #676 — a form refusal shown next to the field it is about: the
/// title edit form (ISBN, UPC), the manual title form (UPC) and the wish
/// list's "By ISBN" preview. A form whose own target is not the field
/// adopts it by giving the field a slot.
///
/// The body is the terse hint (Rule #9) for the empty slot `#<slot_id>`
/// under the field (`<div id="…" data-field-slot aria-live="polite">`,
/// named by the field's `aria-describedby`). `HX-Retarget` + `HX-Reswap:
/// innerHTML` put it there, so the form is not re-rendered: what was
/// typed stays and focus is not moved (Rule #21). `HX-Trigger:
/// validation-error` makes `static/js/csrf.js` swap a 400 / 409 body,
/// which HTMX 2 drops by default (#91); the global `responseHandling` is
/// left alone. `static/js/title-form.js` empties the slot as soon as the
/// field changes. `slot_id` is a literal (no header injection by
/// construction).
pub fn field_refusal(status: axum::http::StatusCode, slot_id: &'static str, message: &str) -> Response {
    (
        status,
        [
            ("HX-Retarget", format!("#{slot_id}")),
            ("HX-Reswap", "innerHTML".to_string()),
            ("HX-Trigger", "validation-error".to_string()),
        ],
        Html(field_refusal_html(message)),
    )
        .into_response()
}

pub use crate::utils::{LINK_PLACEHOLDER, message_with_link_html};

/// Story 19-4 (#679 item 7) — [`field_refusal_html`] whose message names
/// a record as a link (see [`message_with_link_html`]).
pub fn field_refusal_html_with_link(message: &str, href: &str, link_text: &str) -> String {
    format!(
        r#"<p data-field-error class="mt-1 text-sm font-medium text-red-700 dark:text-red-300">{}</p>"#,
        crate::utils::message_with_link_html(message, href, link_text)
    )
}

/// Story 19-4 (#679 item 7) — [`field_refusal`] whose message names a
/// record as a link: the ISBN held by another title, on the edit form.
pub fn field_refusal_with_link(
    status: axum::http::StatusCode,
    slot_id: &'static str,
    message: &str,
    href: &str,
    link_text: &str,
) -> Response {
    (
        status,
        [
            ("HX-Retarget", format!("#{slot_id}")),
            ("HX-Reswap", "innerHTML".to_string()),
            ("HX-Trigger", "validation-error".to_string()),
        ],
        Html(field_refusal_html_with_link(message, href, link_text)),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_json_escapes_every_non_ascii_character() {
        let value = serde_json::json!({"series-created": {"id": 7, "name": "Astérix “1” 😀"}});
        let header = ascii_json(&value);
        assert!(header.is_ascii(), "{header}");
        assert!(header.contains("Ast\\u00e9rix \\u201c1\\u201d \\ud83d\\ude00"), "{header}");
        let del = ascii_json(&serde_json::json!("a\u{7f}b"));
        assert_eq!(del, "\"a\\u007fb\"");
        assert!(axum::http::HeaderValue::from_str(&del).is_ok());
        let back: serde_json::Value = serde_json::from_str(&header).unwrap();
        assert_eq!(back, value);
    }

    #[test]
    fn trigger_events_keep_their_order() {
        let header = trigger_events_json(&[
            ("series-created", serde_json::json!({"id": 3, "name": "Zoé"})),
            ("modal-close", serde_json::Value::Null),
        ]);
        assert_eq!(
            header,
            "{\"series-created\":{\"id\":3,\"name\":\"Zo\\u00e9\"},\"modal-close\":null}"
        );
    }

    /// #370 sub-item 4: defensive sanitization on OobUpdate.target.
    /// Server-controlled today (every call site passes a literal), but
    /// the sanitizer protects against a future regression that wires
    /// user input through — the resulting `<div id="…">` attribute
    /// cannot be broken out of with `<`, `>`, `"`, `'`, or `&`.
    #[test]
    fn sanitize_oob_target_strips_html_meta_chars() {
        assert_eq!(
            sanitize_oob_target("feedback-list"),
            "feedback-list",
            "safe ids pass through unchanged",
        );
        assert_eq!(
            sanitize_oob_target(r#"x"><script>"#),
            "xscript",
            "html meta chars stripped",
        );
        assert_eq!(
            sanitize_oob_target("a&b'c"),
            "abc",
            "single quote + ampersand stripped",
        );
    }

    /// Regression guard: a hostile `target` value cannot inject anything
    /// outside the `id` attribute. The rendered fragment for an unsafe
    /// target must still be a single well-formed `<div>`.
    #[test]
    fn oob_body_neutralizes_injection_in_target() {
        let resp = HtmxResponse {
            main: String::new(),
            oob: vec![OobUpdate {
                target: r#"x"><script>alert(1)</script><div id="y"#.to_string(),
                content: "<span>ok</span>".to_string(),
                swap_mode: OobSwapMode::Replace,
            }],
        };
        let body = resp.body();
        assert!(
            body.contains(r#"<div id="xscriptalert(1)/scriptdiv id=y" hx-swap-oob="true">"#),
            "target sanitized — no raw `<`/`>`/`\"` survive into the id attr; got: {body}",
        );
        assert!(
            !body.contains("<script>"),
            "no script tag survives in the rendered fragment: {body}",
        );
    }

    /// CR #87 — Replace mode emits `hx-swap-oob="true"` (project-wide
    /// default, preserves story 8-3 / 8-4 behavior); Append emits
    /// `hx-swap-oob="beforeend"` so the OOB content stacks into the target
    /// container instead of replacing it. Locks the per-target opt-in.
    #[test]
    fn test_oob_swap_mode_emits_correct_hx_attribute() {
        let resp = HtmxResponse {
            main: String::new(),
            oob: vec![
                OobUpdate { swap_mode: OobSwapMode::Replace,
                    target: "context-banner".to_string(),
                    content: "<span>R</span>".to_string(),
                },
                OobUpdate { swap_mode: OobSwapMode::Append,
                    target: "feedback-list".to_string(),
                    content: "<span>A</span>".to_string(),
                },
            ],
        };
        let body = resp.body();
        assert!(
            body.contains(r#"<div id="context-banner" hx-swap-oob="true"><span>R</span></div>"#),
            "Replace mode must emit hx-swap-oob=\"true\""
        );
        assert!(
            body.contains(r#"<div id="feedback-list" hx-swap-oob="beforeend"><span>A</span></div>"#),
            "Append mode must emit hx-swap-oob=\"beforeend\""
        );
    }

    /// Story 19-4 (#689 item 3) — a `Replace` of the feedback region
    /// swaps its content, so the region keeps `aria-live`,
    /// `aria-relevant` and its classes; no feedback-list update ever
    /// renders `hx-swap-oob="true"`. Other targets keep outerHTML.
    #[test]
    fn feedback_list_replace_swaps_the_content_not_the_region() {
        let resp = HtmxResponse {
            main: String::new(),
            oob: vec![
                OobUpdate {
                    target: "feedback-list".to_string(),
                    content: "<span>F</span>".to_string(),
                    swap_mode: OobSwapMode::Replace,
                },
                OobUpdate {
                    target: "admin-users-table".to_string(),
                    content: "<span>T</span>".to_string(),
                    swap_mode: OobSwapMode::Replace,
                },
            ],
        };
        let body = resp.body();
        assert!(
            body.contains(r#"<div id="feedback-list" hx-swap-oob="innerHTML"><span>F</span></div>"#),
            "feedback-list Replace must swap innerHTML: {body}"
        );
        assert!(
            !body.contains(r#"id="feedback-list" hx-swap-oob="true""#),
            "no feedback-list OOB update renders hx-swap-oob=\"true\": {body}"
        );
        assert!(
            body.contains(r#"<div id="admin-users-table" hx-swap-oob="true"><span>T</span></div>"#),
            "other targets keep the outerHTML swap: {body}"
        );
    }

    /// Story 19-4 (#679 item 7) — the holder's name is the link, escaped;
    /// only the `<a>` built by the helper is markup.
    #[test]
    fn field_refusal_with_link_escapes_everything_but_its_link() {
        let html = field_refusal_html_with_link(
            "“[[link]]” already has this ISBN. <i>Check</i>",
            "/title/42",
            "<b>Bold</b> & co",
        );
        assert!(
            html.contains(r#"“<a href="/title/42" class="underline font-semibold">&lt;b&gt;Bold&lt;/b&gt; &amp; co</a>” already has this ISBN. &lt;i&gt;Check&lt;/i&gt;"#),
            "{html}"
        );
        assert!(!html.contains("<b>") && !html.contains("[[link]]"), "{html}");
        // A message without the placeholder keeps the link, appended.
        let plain = message_with_link_html("Taken.", "/title/7", "Dune");
        assert_eq!(plain, r#"Taken. <a href="/title/7" class="underline font-semibold">Dune</a>"#);
    }

    #[test]
    fn test_htmx_response_no_oob() {
        let resp = HtmxResponse {
            main: "<p>Hello</p>".to_string(),
            oob: vec![],
        };
        // Just verify it doesn't panic when converting
        let _ = resp.into_response();
    }

    #[test]
    fn test_htmx_response_with_oob() {
        let resp = HtmxResponse {
            main: "<p>Main</p>".to_string(),
            oob: vec![
                OobUpdate { swap_mode: Default::default(),
                    target: "counter".to_string(),
                    content: "42".to_string(),
                },
                OobUpdate { swap_mode: Default::default(),
                    target: "banner".to_string(),
                    content: "Updated".to_string(),
                },
            ],
        };
        let response = resp.into_response();
        assert_eq!(response.status(), 200);
    }

    /// Story 8-4 P24: empty-content OOB swaps must still produce a valid
    /// `<div id="..." hx-swap-oob="true"></div>` marker so HTMX
    /// outerHTML-swaps the matching element to an empty container — the
    /// idiom the admin delete handlers use to dismiss the modal slot. A
    /// regression that drops the marker (e.g., skipping zero-length
    /// content) would silently leave the modal on screen after delete.
    #[tokio::test]
    async fn test_oob_empty_content_renders_clear_marker() {
        use axum::body::to_bytes;
        let resp = HtmxResponse {
            main: "<p>Main</p>".to_string(),
            oob: vec![OobUpdate { swap_mode: Default::default(),
                target: "admin-modal-slot".to_string(),
                content: String::new(),
            }],
        };
        let response = resp.into_response();
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        let body = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            body.contains(r#"<div id="admin-modal-slot" hx-swap-oob="true"></div>"#),
            "expected the empty-content clear marker to be present in body, got: {body}"
        );
    }

    /// Story 11-16 — the after-swap variant carries the event in
    /// `HX-Trigger-After-Swap` only (an `HX-Trigger` would fire before
    /// the OOB updates are placed).
    #[test]
    fn hx_trigger_after_swap_uses_its_own_header() {
        let response = HtmxResponse {
            main: String::new(),
            oob: vec![],
        }
        .into_response_with_hx_trigger_after_swap("modal-close");
        assert_eq!(response.headers()["hx-trigger-after-swap"], "modal-close");
        assert!(response.headers().get("hx-trigger").is_none());
        let before = HtmxResponse {
            main: String::new(),
            oob: vec![],
        }
        .into_response_with_hx_trigger("modal-close");
        assert_eq!(before.headers()["hx-trigger"], "modal-close");
    }

    /// Issue #676 — a field refusal keeps its status, lands in the field's
    /// slot (not the form, not `#feedback-list`) and opts into the 4xx swap.
    #[tokio::test]
    async fn field_refusal_targets_the_slot_and_opts_into_the_swap() {
        use axum::body::to_bytes;
        use axum::http::StatusCode;
        for status in [StatusCode::BAD_REQUEST, StatusCode::CONFLICT] {
            let response = field_refusal(status, "edit-isbn-error", "Bad <ISBN>");
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()["hx-retarget"], "#edit-isbn-error");
            assert_eq!(response.headers()["hx-reswap"], "innerHTML");
            assert_eq!(response.headers()["hx-trigger"], "validation-error");
            let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
            let body = String::from_utf8(bytes.to_vec()).unwrap();
            assert!(body.starts_with("<p data-field-error"), "{body}");
            assert!(body.contains("Bad &lt;ISBN&gt;") || body.contains("Bad &#60;ISBN&#62;"), "{body}");
            assert!(!body.contains("<ISBN>"), "the message is escaped: {body}");
        }
    }
}
