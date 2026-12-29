// Story 13-4 (#578) — HTML descriptions to plain text.
mod plain_text;
pub use plain_text::{decode_char_references, description_paragraphs, html_to_plain_text};
// Story 14-1 (#547) — the single source of the navigation entries.
mod nav;
pub use nav::{NavEntry, nav_groups};
pub mod local_time;
mod isbn;
pub use isbn::{IsbnError, isbn_lookup_form, normalize_isbn_input, parse_isbn};

/// Lowercase hex of a byte string.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Generate a STANDARD-base64-encoded 32-byte session token (44 chars
/// w/ padding). Canonical implementation for `sessions.token`. Earlier
/// versions of the codebase duplicated this function across
/// `routes/auth.rs`, `services/auth.rs`, and `middleware/auth.rs`; the
/// three copies drifted with comments and contracts. Centralized here
/// (the `utils` layer depends on nothing else inside the crate, so no
/// module dependency cycle is introduced).
///
/// STANDARD (not URL-safe) base64 matches the historic on-disk format;
/// the `+`/`/`/`=` chars get percent-encoded inside `Set-Cookie` values
/// and decoded by the session resolver on the way back in. CSRF tokens
/// use URL_SAFE_NO_PAD — see `generate_csrf_token` below.
pub fn generate_session_token() -> String {
    use base64::Engine;
    let bytes: [u8; 32] = rand::random();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Generate a URL_SAFE_NO_PAD-base64-encoded 32-byte CSRF token (43
/// chars). Canonical implementation for `sessions.csrf_token`. Previously
/// duplicated across `middleware/auth.rs` (canonical) and re-exported
/// from `middleware/csrf.rs`; centralizing in `utils` lets callers
/// (`services/auth.rs`, `services/setup.rs`, `routes/auth.rs`) import
/// directly instead of routing through middleware modules.
pub fn generate_csrf_token() -> String {
    use base64::Engine;
    let bytes: [u8; 32] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Return `/path` or `/path?query` from an `axum::http::Uri`, stripping the
/// scheme, host, and fragment. Used to populate the `current_url` hidden
/// field on the language-toggle form (story 7-3 AC 8) so clicking FR/EN
/// returns the user to the exact same path + query.
///
/// Pass `OriginalUri` (not the plain `Uri` extractor) — in nested routers
/// the plain `Uri` returns the post-nest sub-path, while `OriginalUri`
/// preserves the full request path.
pub fn current_url(uri: &axum::http::Uri) -> String {
    match uri.query() {
        Some(q) if !q.is_empty() => format!("{}?{}", uri.path(), q),
        _ => uri.path().to_string(),
    }
}

/// Percent-encode a string for use in URL query parameter values.
pub fn url_encode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            _ => {
                result.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    result
}

/// EAN-13 check digit (modulo 10, alternating weights 1 and 3) of the first
/// 12 characters of `code`. Returns `None` unless those 12 characters are
/// ASCII digits. Shared by the ISBN-13 / ISSN-EAN validators and the
/// ISBN-10 → ISBN-13 conversion (story 11-1).
pub fn ean13_check_digit(code: &str) -> Option<u32> {
    let first12 = code.get(..12)?;
    let mut sum = 0;
    for (i, c) in first12.chars().enumerate() {
        let d = c.to_digit(10)?;
        sum += if i % 2 == 0 { d } else { d * 3 };
    }
    Some((10 - (sum % 10)) % 10)
}

/// Convert a valid ISBN-10 to its ISBN-13 (story 11-1, #497).
///
/// Accepts exactly 10 characters: 9 ASCII digits then a check digit `0-9`
/// or `X`/`x` (worth 10). The ISBN-10 is valid when
/// Σ dᵢ · (10 − i) ≡ 0 (mod 11). Every ISBN-10 maps to the `978` prefix:
/// `978` + the 9 body digits + a recomputed EAN-13 check digit.
/// Returns `None` for anything that is not a valid ISBN-10, so callers keep
/// their current classification for it.
pub fn isbn10_to_isbn13(code: &str) -> Option<String> {
    let bytes = code.as_bytes();
    if bytes.len() != 10 || !bytes[..9].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let check = match bytes[9] {
        b @ b'0'..=b'9' => u32::from(b - b'0'),
        b'X' | b'x' => 10,
        _ => return None,
    };
    let body_sum: u32 = bytes[..9]
        .iter()
        .enumerate()
        .map(|(i, b)| u32::from(b - b'0') * (10 - i as u32))
        .sum();
    if !(body_sum + check).is_multiple_of(11) {
        return None;
    }
    let mut isbn13 = format!("978{}", &code[..9]);
    let ean_check = ean13_check_digit(&isbn13)?;
    isbn13.push(char::from_digit(ean_check, 10)?);
    Some(isbn13)
}

/// Whether `c` separates the groups of an ISBN as it is printed, typed or
/// copied: any whitespace (non-breaking spaces included), `-`, the Unicode
/// hyphens and dashes U+2010..=U+2015, the minus sign U+2212, the small
/// and fullwidth hyphen-minus U+FE63 / U+FF0D, and the invisible
/// characters a web page leaves in copied text (soft hyphen U+00AD,
/// zero-width space U+200B, word joiner U+2060, BOM U+FEFF).
fn is_isbn_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '-' | '\u{2010}'..='\u{2015}'
                | '\u{2212}'
                | '\u{FE63}'
                | '\u{FF0D}'
                | '\u{00AD}'
                | '\u{200B}'
                | '\u{2060}'
                | '\u{FEFF}'
        )
}

/// Whether `code` has the shape `/catalog/scan` treats as an ISBN-13: 13
/// characters starting `978` / `979` (the checksum is checked downstream,
/// by `TitleService::create_from_isbn`). Story 12-1.
pub fn is_isbn13_shaped(code: &str) -> bool {
    (code.starts_with("978") || code.starts_with("979")) && code.len() == 13
}

/// `input` without its ISBN separators ([`is_isbn_separator`]) — the one
/// separator rule shared by every ISBN entry point (story 12-1, #502).
pub fn strip_isbn_separators(input: &str) -> String {
    input.chars().filter(|c| !is_isbn_separator(*c)).collect()
}

/// A typed identifier (ISBN, UPC) without its separators; `None` when
/// nothing is left — the title edit form's "clear the column" (CR #272,
/// story 12-1 review).
pub fn identifier_without_separators(input: &str) -> Option<String> {
    Some(strip_isbn_separators(input)).filter(|s| !s.is_empty())
}

/// An ISSN as stored: without separators, its check letter in capitals, so
/// that a typed `2434-561x` is the one a scan computes (#828).
pub fn normalize_issn_input(input: &str) -> Option<String> {
    identifier_without_separators(input).map(|s| s.to_ascii_uppercase())
}

/// 9 digits then a digit or `X`: the shape of an ISBN-10, valid or not.
pub fn is_isbn10_shaped(code: &str) -> bool {
    code.len() == 10
        && code.as_bytes()[..9].iter().all(u8::is_ascii_digit)
        && code.ends_with(|c: char| c.is_ascii_digit() || c == 'X' || c == 'x')
}

/// An identifier as printed on a book or copied from a page —
/// `978-2-07-036024-6`, `2 07 036024 X`, Unicode hyphens or dashes,
/// non-breaking spaces — without those separators, when what remains is
/// shaped like an ISBN-10/13; any other input is returned unchanged (a
/// title containing a hyphen stays text). The shape test is loose (any 13
/// digits): a caller that classifies must still check the compact form.
/// Story 11-7 (MCP search), shared with the scan and the web search by
/// story 12-1 (FR148, #502).
pub fn compact_isbn(input: &str) -> String {
    let compact = strip_isbn_separators(input);
    let isbn_shaped = (compact.len() == 13 && compact.chars().all(|c| c.is_ascii_digit()))
        || is_isbn10_shaped(&compact);
    if compact.len() != input.len() && isbn_shaped {
        compact
    } else {
        input.to_string()
    }
}

/// Whether a Dewey code is made only of digits, `.` and `/` (the
/// lite rule of the API v1 metadata PATCH, reused by the metadata
/// proposal of story 11-13). An empty string passes: callers decide
/// whether empty means "clear".
pub fn dewey_code_chars_valid(code: &str) -> bool {
    code.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '/')
}

/// `query` with the LIKE metacharacters (`\\`, `%`, `_`) escaped, so a
/// user typing them matches those characters literally.
fn like_escape(query: &str) -> String {
    query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// `%query%` with the LIKE metacharacters of `query` escaped, so a user
/// typing `_` or `%` matches those characters literally.
pub fn like_contains_pattern(query: &str) -> String {
    format!("%{}%", like_escape(query))
}

/// `query%` with the LIKE metacharacters of `query` escaped (story 22-6):
/// the "starts with" half of a prefix-first search.
pub fn like_prefix_pattern(query: &str) -> String {
    format!("{}%", like_escape(query))
}

/// The alt text of a title's cover in the reader's locale
/// (`cover.alt_text`, story 22-8, #773). Plain text: the template escapes it.
pub fn cover_alt(lang: &str, title: &str) -> String {
    rust_i18n::t!("cover.alt_text", locale = lang, title = title).to_string()
}

/// Escape HTML special characters to prevent XSS.
pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Render a FeedbackEntry HTML fragment for HTMX swap into `#feedback-list`.
///
/// Re-homed from `src/routes/catalog.rs` (#370 sub-item 2) — the prior
/// `pub fn feedback_html_pub` was a thin wrapper that crossed module
/// boundaries (the error layer depended on a `routes::catalog::` symbol
/// just to render its body). Centralizing in `utils` matches the layering
/// of `html_escape` above and removes the spurious dependency.
///
/// `variant` ∈ `{"success", "info", "warning", "error"}` (anything else
/// renders as `error`). `message` and `suggestion` are HTML-escaped here
/// — callers MUST NOT pre-escape. `suggestion = ""` suppresses the second
/// paragraph. `warning` / `error` carry a dismiss button bound to the
/// CSP-clean `data-action="dismiss-feedback"` delegated handler in
/// `static/js/mybibli.js`; `success` / `info` are auto-fade only.
pub fn feedback_html(variant: &str, message: &str, suggestion: &str) -> String {
    feedback_html_action(variant, message, suggestion, "")
}

/// Like [`feedback_html`] but renders an "Undo" affordance inside the entry
/// (polish-2 / #9). The button posts to `POST /catalog/undo` via HTMX —
/// CSRF is auto-injected by `static/js/csrf.js`; `static/js/mybibli.js`
/// disables it on click and removes it once the server-side undo window
/// elapses. CSP-clean: no inline JS, no `hx-confirm`. `undo_label` is
/// HTML-escaped here — callers MUST NOT pre-escape.
pub fn feedback_html_undoable(
    variant: &str,
    message: &str,
    suggestion: &str,
    undo_label: &str,
) -> String {
    let label = html_escape(undo_label);
    let button = format!(
        r##"<button type="button" data-action="undo-scan" hx-post="/catalog/undo" hx-target="#feedback-list" hx-swap="afterbegin" class="mt-2 inline-flex items-center gap-1 text-sm font-medium text-blue-600 dark:text-blue-400 hover:underline disabled:opacity-50 disabled:no-underline min-h-[44px] md:min-h-0" aria-label="{label}"><svg class="w-4 h-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path fill-rule="evenodd" d="M7.793 2.232a.75.75 0 01-.026 1.06L3.622 7.25h10.003a5.375 5.375 0 010 10.75H10.75a.75.75 0 010-1.5h2.875a3.875 3.875 0 000-7.75H3.622l4.145 3.957a.75.75 0 01-1.036 1.085l-5.5-5.25a.75.75 0 010-1.085l5.5-5.25a.75.75 0 011.062.026z" clip-rule="evenodd" /></svg>{label}</button>"##
    );
    feedback_html_action(variant, message, suggestion, &button)
}

/// Like [`feedback_html`] with a link inside the entry (story 11-11: the
/// wishlist item an expected tome was sent to). `href` and `link_label`
/// are HTML-escaped here — callers MUST NOT pre-escape; `href` must be a
/// server-built same-origin path.
pub fn feedback_html_with_link(
    variant: &str,
    message: &str,
    suggestion: &str,
    href: &str,
    link_label: &str,
) -> String {
    let link = format!(
        r#"<a href="{}" class="mt-1 inline-block text-sm font-medium text-indigo-600 dark:text-indigo-400 hover:underline">{}</a>"#,
        html_escape(href),
        html_escape(link_label)
    );
    feedback_html_action(variant, message, suggestion, &link)
}

/// Story 19-4 (#679 item 7) — the stand-in a localized message carries
/// where [`message_with_link_html`] puts its link: pass it as the value of
/// the name argument (`t!("error.isbn.already_used", title =
/// LINK_PLACEHOLDER)`), so the name shows once, as the link.
pub const LINK_PLACEHOLDER: &str = "[[link]]";

/// Story 19-4 (#679 item 7) — `message` HTML-escaped, with its
/// [`LINK_PLACEHOLDER`] replaced by `<a href="{href}">{link_text}</a>`
/// (`link_text` escaped too; `href` must be a server-built same-origin
/// path, e.g. `/title/{id}` from an integer). Everything is escaped except
/// the `<a>` built here. A message without the placeholder gets the link
/// appended.
pub fn message_with_link_html(message: &str, href: &str, link_text: &str) -> String {
    let link = format!(
        r#"<a href="{}" class="underline font-semibold">{}</a>"#,
        html_escape(href),
        html_escape(link_text)
    );
    let escaped = html_escape(message);
    if escaped.contains(LINK_PLACEHOLDER) {
        escaped.replacen(LINK_PLACEHOLDER, &link, 1)
    } else {
        format!("{escaped} {link}")
    }
}

/// Story 19-4 (#679 item 7) — a feedback entry whose message names a
/// record as a link, inline (see [`message_with_link_html`]): the manual
/// title form's ISBN refusal names the title that holds the ISBN.
pub fn feedback_html_with_inline_link(variant: &str, message: &str, href: &str, link_text: &str) -> String {
    feedback_html_entry(
        "",
        variant,
        &message_with_link_html(message, href, link_text),
        "",
        "",
        crate::i18n::current_locale(),
    )
}

/// Shared renderer behind [`feedback_html`] and [`feedback_html_undoable`].
/// `extra_action_html` is injected verbatim inside the entry body after the
/// suggestion paragraph — callers are responsible for its safety (the only
/// caller passes a server-built, escaped button).
fn feedback_html_action(
    variant: &str,
    message: &str,
    suggestion: &str,
    extra_action_html: &str,
) -> String {
    feedback_html_entry(
        "",
        variant,
        &html_escape(message),
        suggestion,
        extra_action_html,
        crate::i18n::current_locale(),
    )
}

/// The entry markup, written here (#701; the wish list's "you now own this"
/// panel, `routes/wishlist.rs`, has its own frame): the entries the
/// browser builds are copies of [`build_js_i18n_bundle`]'s, rendered here.
///
/// `attrs` (attributes of the root element, e.g. an id and `hx-swap-oob`),
/// `message_html` and `extra_action_html` are inserted verbatim: callers
/// escape what they put in them. `loc` names the dismiss button.
pub fn feedback_html_entry(
    attrs: &str,
    variant: &str,
    message_html: &str,
    suggestion: &str,
    extra_action_html: &str,
    loc: &str,
) -> String {
    let (border_color, bg_color, icon_color, icon_path) = match variant {
        "success" => (
            "border-green-500",
            "bg-green-50 dark:bg-green-900/20",
            "text-green-600 dark:text-green-400",
            r#"<path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zm3.857-9.809a.75.75 0 00-1.214-.882l-3.483 4.79-1.88-1.88a.75.75 0 10-1.06 1.061l2.5 2.5a.75.75 0 001.137-.089l4-5.5z" clip-rule="evenodd" />"#,
        ),
        "info" => (
            "border-blue-500",
            "bg-blue-50 dark:bg-blue-900/20",
            "text-blue-600 dark:text-blue-400",
            r#"<path fill-rule="evenodd" d="M18 10a8 8 0 11-16 0 8 8 0 0116 0zm-7-4a1 1 0 11-2 0 1 1 0 012 0zM9 9a.75.75 0 000 1.5h.253a.25.25 0 01.244.304l-.459 2.066A1.75 1.75 0 0010.747 15H11a.75.75 0 000-1.5h-.253a.25.25 0 01-.244-.304l.459-2.066A1.75 1.75 0 009.253 9H9z" clip-rule="evenodd" />"#,
        ),
        "warning" => (
            "border-amber-500",
            "bg-amber-50 dark:bg-amber-900/20",
            "text-amber-600 dark:text-amber-400",
            r#"<path fill-rule="evenodd" d="M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.17 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 5a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 5zm0 9a1 1 0 100-2 1 1 0 000 2z" clip-rule="evenodd" />"#,
        ),
        _ => (
            "border-red-500",
            "bg-red-50 dark:bg-red-900/20",
            "text-red-600 dark:text-red-400",
            r#"<path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zM8.28 7.22a.75.75 0 00-1.06 1.06L8.94 10l-1.72 1.72a.75.75 0 101.06 1.06L10 11.06l1.72 1.72a.75.75 0 101.06-1.06L11.06 10l1.72-1.72a.75.75 0 00-1.06-1.06L10 8.94 8.28 7.22z" clip-rule="evenodd" />"#,
        ),
    };

    let suggestion_html = if suggestion.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p class="text-sm text-stone-600 dark:text-stone-400 mt-1">{}</p>"#,
            html_escape(suggestion)
        )
    };

    let dismiss_html = if variant == "warning" || variant == "error" {
        let name = html_escape(&rust_i18n::t!(
            "feedback.dismiss_aria",
            locale = loc
        ));
        format!(r#"<button type="button" class="text-stone-500 dark:text-stone-400 hover:text-stone-600 dark:hover:text-stone-200 p-1 min-w-[44px] min-h-[44px] md:min-w-[36px] md:min-h-[36px] flex items-center justify-center" aria-label="{name}" data-action="dismiss-feedback"><svg class="w-4 h-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z" /></svg></button>"#)
    } else {
        String::new()
    };

    format!(
        r#"<div {}class="p-3 border-l-4 {} {} rounded-r feedback-entry" role="status" data-feedback-variant="{}">
  <div class="flex items-start gap-2">
    <svg class="{} w-5 h-5 shrink-0 mt-0.5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">{}</svg>
    <div class="flex-1">
      <p data-feedback-message class="text-stone-700 dark:text-stone-300">{}</p>
      {}
      {}
    </div>
    {}
  </div>
</div>"#,
        if attrs.is_empty() { String::new() } else { format!("{attrs} ") },
        border_color,
        bg_color,
        variant,
        icon_color,
        icon_path,
        message_html,
        suggestion_html,
        extra_action_html,
        dismiss_html
    )
}

/// A number already written with a decimal point, in the convention of
/// `locale` (#630 item 2): a comma in French, German and Italian (also for
/// Switzerland, decided 2026-12-29), the point otherwise. The one place that
/// knows the separator.
pub fn localize_decimal(number: &str, locale: &str) -> String {
    match locale {
        "fr" | "de" | "it" => number.replace('.', ","),
        _ => number.to_string(),
    }
}

/// An amount with two decimals, in the convention of `locale`.
pub fn format_amount(value: f64, locale: &str) -> String {
    localize_decimal(&format!("{value:.2}"), locale)
}

/// Locale-aware percentage formatter (story 9-3).
///
/// EN: `"33.3%"`; IT: `"33,3%"`; FR and DE: `"33,3 %"` with a non-breaking
/// space (`U+00A0`) before the `%`, so no line break falls between the number
/// and the sign. The `_uses_nbsp` test guards against a regular space.
///
/// One decimal is always emitted (`100.0%`, never `100%`) for visual row
/// alignment; the dashboard rows scan more cleanly when the decimals line
/// up. Unknown locales read like EN.
pub fn format_percent(value: f64, locale: &str) -> String {
    let number = localize_decimal(&format!("{value:.1}"), locale);
    match locale {
        "fr" | "de" => format!("{number}\u{00A0}%"),
        _ => format!("{number}%"),
    }
}

/// Locale-aware singular/plural selector for `_one` / `_other` keys (story
/// 9-1; shared since story 21-4, #737).
///
/// CLDR rule: French treats 0 as singular ("0 titre", not "0 titres"); English,
/// German and Italian use the singular only for 1. Extend the match arms for a
/// new locale here, never at a call site.
pub fn is_singular(locale: &str, count: i64) -> bool {
    match locale {
        "fr" => count == 0 || count == 1,
        _ => count == 1,
    }
}

/// Story 13-7 (#586) — a calendar date in the numeric convention of
/// `locale`: `2026-11-03` (en, ISO 8601), `03/11/2026` (fr, it),
/// `03.11.2026` (de). Unknown locales fall back to ISO 8601.
pub fn format_date_localized(date: chrono::NaiveDate, locale: &str) -> String {
    let pattern = match locale {
        "fr" | "it" => "%d/%m/%Y",
        "de" => "%d.%m.%Y",
        _ => "%Y-%m-%d",
    };
    date.format(pattern).to_string()
}

/// Story 13-7 (#586) — a bare calendar date `YYYY-MM-DD` (the value of an
/// `<input type="date">` and of the browse `added_since` URL parameter).
pub fn parse_iso_date(value: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

/// Story 13-7 (#586) — the lower bound of an "added since" filter, as a
/// UTC instant: `YYYY-MM-DD` (midnight UTC that day), an RFC 3339 /
/// ISO 8601 instant with offset or `Z` (converted to UTC), or a naive
/// `YYYY-MM-DDTHH:MM[:SS]` (read as UTC). `None` for anything else.
pub fn parse_added_since(value: &str) -> Option<chrono::NaiveDateTime> {
    let value = value.trim();
    if let Some(date) = parse_iso_date(value) {
        return date.and_hms_opt(0, 0, 0);
    }
    if let Ok(instant) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(instant.naive_utc());
    }
    ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|f| chrono::NaiveDateTime::parse_from_str(value, f).ok())
}

/// Story 13-7 (#586) — the localized "Added on …" / "Modified on …" lines
/// of the title and volume pages (`templates/components/record_dates.html`),
/// as days of the instance zone `tz` (story 15-1). Empty strings when the
/// dates are unknown; the component then renders nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordDates {
    pub added_on: String,
    pub modified_on: String,
}

impl RecordDates {
    pub fn new(
        timestamps: Option<crate::models::date_added::RecordTimestamps>,
        locale: &str,
        tz: chrono_tz::Tz,
    ) -> Self {
        let Some(ts) = timestamps else {
            return Self::default();
        };
        RecordDates {
            added_on: rust_i18n::t!(
                "record_dates.added_on",
                locale = locale,
                date = format_date_localized(local_time::local_date(ts.created_at, tz), locale)
            )
            .to_string(),
            modified_on: rust_i18n::t!(
                "record_dates.modified_on",
                locale = locale,
                date = format_date_localized(local_time::local_date(ts.updated_at, tz), locale)
            )
            .to_string(),
        }
    }
}

/// Story 9-16 — base-layout connection-lost overlay i18n bundle.
///
/// Page templates that extend `layouts/base.html` carry the 4 strings
/// the overlay needs (heading, body, retry button, restored toast).
/// Bundled into a single struct field on each page-context struct so
/// per-page ctors gain ONE line (`connection_status:
/// ConnectionStatusContext::new(loc)`) instead of four — keeps the
/// blast radius across ~20 page structs minimal.
///
/// Read by `templates/layouts/base.html` via Askama's nested-field
/// access (`{{ connection_status.lost_heading }}` etc.). The
/// `restored_toast` string is also exposed as a `data-i18n-restored-
/// toast` attribute on the overlay div for `static/js/connection-
/// monitor.js` to read when it spawns the on-success toast.
pub struct ConnectionStatusContext {
    pub lost_heading: String,
    pub lost_body: String,
    pub lost_retry: String,
    pub restored_toast: String,
}

impl ConnectionStatusContext {
    pub fn new(loc: &str) -> Self {
        Self {
            lost_heading: rust_i18n::t!("connection.lost_heading", locale = loc).to_string(),
            lost_body: rust_i18n::t!("connection.lost_body", locale = loc).to_string(),
            lost_retry: rust_i18n::t!("connection.lost_retry", locale = loc).to_string(),
            restored_toast: rust_i18n::t!("connection.restored_toast", locale = loc).to_string(),
        }
    }
}

/// Story 9-19 — bundles the strings each contextual-help tooltip surface
/// needs. Two ctors: `with_icon` (the typical help-icon button + tooltip
/// span pair) and `placeholder_only` (sr-only span only, for surfaces like
/// the catalog scan field where the input's existing `placeholder` IS the
/// visible affordance and aria-describedby covers the screen-reader layer).
///
/// Read by `templates/components/tooltip.html` via Askama's `{% let
/// tooltip = self.<surface>_help %}{% include %}` pattern. When `summary`
/// is `None`, the fragment renders only the hidden `<span>` (no
/// help-icon button).
pub struct TooltipData {
    pub id: String,
    pub summary: Option<String>,
    pub text: String,
}

impl TooltipData {
    /// Help-icon surface: both `summary` (icon aria-label) and `text` are
    /// rendered. The fragment emits the `<button class="help-icon">` plus
    /// the hidden `<span role="tooltip">`.
    pub fn with_icon(id: &str, summary: &str, text: &str) -> Self {
        Self {
            id: id.to_string(),
            summary: Some(summary.to_string()),
            text: text.to_string(),
        }
    }

    /// Placeholder-only surface: the fragment renders only a hidden
    /// `<span class="sr-only">` linked via `aria-describedby` from the
    /// input. No help-icon button is generated. Sighted users rely on
    /// the input's existing `placeholder` text for the visible hint.
    pub fn placeholder_only(id: &str, text: &str) -> Self {
        Self {
            id: id.to_string(),
            summary: None,
            text: text.to_string(),
        }
    }
}

/// Story 9-20 — bundles all 16 strings the cheat-sheet `<dialog>` and the
/// "Press ? for shortcuts" footer link need. One field per page-route
/// struct (mirror of 9-16's `ConnectionStatusContext` rollout); each
/// ctor populates the bundle from the request locale.
///
/// Read by `templates/layouts/base.html` via `{{ shortcuts_cheat_sheet.* }}`.
pub struct ShortcutsCheatSheetContext {
    pub heading: String,
    pub category_navigation: String,
    pub category_catalog: String,
    pub category_modal: String,
    pub shortcut_help: String,
    pub shortcut_escape: String,
    pub shortcut_go_home: String,
    pub shortcut_go_catalog: String,
    pub shortcut_go_loans: String,
    pub shortcut_go_borrowers: String,
    pub shortcut_go_admin: String,
    pub shortcut_focus_scan: String,
    pub shortcut_new_title: String,
    pub then_label: String,
    pub close_label: String,
    pub footer_link: String,
}

impl ShortcutsCheatSheetContext {
    pub fn new(loc: &str) -> Self {
        Self {
            heading: rust_i18n::t!("shortcuts.cheat_sheet.heading", locale = loc).to_string(),
            category_navigation: rust_i18n::t!("shortcuts.cheat_sheet.category_navigation", locale = loc).to_string(),
            category_catalog: rust_i18n::t!("shortcuts.cheat_sheet.category_catalog", locale = loc).to_string(),
            category_modal: rust_i18n::t!("shortcuts.cheat_sheet.category_modal", locale = loc).to_string(),
            shortcut_help: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_help", locale = loc).to_string(),
            shortcut_escape: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_escape", locale = loc).to_string(),
            shortcut_go_home: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_go_home", locale = loc).to_string(),
            shortcut_go_catalog: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_go_catalog", locale = loc).to_string(),
            shortcut_go_loans: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_go_loans", locale = loc).to_string(),
            shortcut_go_borrowers: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_go_borrowers", locale = loc).to_string(),
            shortcut_go_admin: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_go_admin", locale = loc).to_string(),
            shortcut_focus_scan: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_focus_scan", locale = loc).to_string(),
            shortcut_new_title: rust_i18n::t!("shortcuts.cheat_sheet.shortcut_new_title", locale = loc).to_string(),
            then_label: rust_i18n::t!("shortcuts.cheat_sheet.then_label", locale = loc).to_string(),
            close_label: rust_i18n::t!("shortcuts.cheat_sheet.close_label", locale = loc).to_string(),
            footer_link: rust_i18n::t!("shortcuts.footer_link", locale = loc).to_string(),
        }
    }
}

/// Issue #35 — shared fields carried by every full-page template struct,
/// centralizing the i18n key lookups + `connection_status` / `shortcuts`
/// constructor calls so a future global addition (a feature-flag field, a
/// new nav entry) is a single-site edit here instead of a per-handler
/// rewrite.
///
/// Issue #398 — page-template structs now **embed** this as a single
/// `base: BaseContextFields` field instead of flattening its ~20 fields,
/// and `layouts/base.html` + `components/nav_bar.html` read them via
/// `{{ base.lang }}` etc. (Askama nested-field access). Adding a
/// document-wide field is now one line in this struct + one in
/// `base_context()` — zero per-page churn. The handler still calls
/// `base_context()` and assigns the result as the page struct's `base`
/// field via field-init shorthand (`base,`).
pub struct BaseContextFields {
    pub lang: String,
    pub role: String,
    pub current_page: &'static str,
    pub skip_label: String,
    pub connection_status: ConnectionStatusContext,
    pub shortcuts_cheat_sheet: ShortcutsCheatSheetContext,
    pub session_timeout_secs: u64,
    /// Story 14-2 review — `AppSettings::scanner_burst_threshold_ms`,
    /// emitted once as `<body data-scanner-threshold>` for client modules
    /// that tell a scanner burst from human typing (static/js/nav.js).
    pub scanner_burst_threshold_ms: u64,
    pub csrf_token: String,
    /// Story 14-1 (#547) — the navigation entries of the session's role,
    /// grouped (Home · browsing · Librarian+ management · Admin), built
    /// once by [`nav_groups`] and rendered by `components/nav_entries.html`
    /// in the sidebar, which is also the small-screen drawer (story 14-2).
    pub nav_groups: Vec<Vec<NavEntry>>,
    pub nav_login: String,
    pub nav_logout: String,
    /// Story 23-2 (#818) — the landmark's and the logo link's names.
    pub nav_main_label: String,
    pub nav_home_label: String,
    pub nav_menu_open: String,
    /// Story 14-2 (#547, UX-DR39) — the drawer's close button name and the
    /// accessible name of the drawer while it is open (a modal dialog).
    pub nav_menu_close: String,
    pub nav_menu_dialog: String,
    /// Story 14-1 — the sidebar collapse toggle's two names.
    pub nav_collapse: String,
    pub nav_expand: String,
    /// Story 14-1 (AC9) — the theme toggle's name, localized (it was a
    /// hard-coded English `aria-label`).
    pub nav_theme_toggle: String,
    /// Story 14-1 — the visible label of the sidebar's language row.
    pub nav_language_label: String,
    pub current_url: String,
    pub lang_toggle_aria: String,
    /// Issue #386 — JSON i18n bundle for client-side JS modules, emitted
    /// by `layouts/base.html` as a `<script type="application/json"
    /// id="i18n-bundle">` data island. See [`build_js_i18n_bundle`].
    pub js_i18n: String,
}

/// Issue #386 — build the per-request i18n bundle that
/// `layouts/base.html` emits as a `<script type="application/json"
/// id="i18n-bundle">` data island. Client JS reads it once via
/// `JSON.parse(document.getElementById("i18n-bundle").textContent)`
/// instead of carrying hand-synced `{en: …, fr: …}` objects (which
/// silently drifted from `locales/*.yml` and never covered de/it).
///
/// Strings are resolved server-side in the REQUEST locale, so JS picks
/// up de/it for free. `%{minutes}`-style placeholders are preserved
/// verbatim for client-side substitution.
///
/// `<`, `>`, and `&` in the serialized JSON are replaced with their
/// `\uXXXX` escapes so a translated value containing `</script>` (or
/// `<!--`) cannot break out of the data island — defense in depth on top
/// of `tests/locale_html_safety.rs` (which already refuses markup in
/// locale values).
pub fn build_js_i18n_bundle(locale: &str) -> String {
    let bundle = serde_json::json!({
        "session": {
            "expiry_soon": rust_i18n::t!("session.expiry_soon", locale = locale).to_string(),
            "expiry_in_minutes": rust_i18n::t!("session.expiry_in_minutes", locale = locale).to_string(),
            "stay_connected": rust_i18n::t!("session.stay_connected", locale = locale).to_string(),
            "dismiss_aria": rust_i18n::t!("session.dismiss_aria", locale = locale).to_string(),
        },
        // Issue #403 — the two modules that still carried hand-synced
        // {en, fr} objects after the #386 PoC. `%{status}` is preserved
        // verbatim for client-side substitution (same contract as
        // `%{minutes}` above).
        "inline_form": {
            "modal_busy": rust_i18n::t!("inline_form.modal_busy", locale = locale).to_string(),
            "save": rust_i18n::t!("admin.reference_data.btn_save", locale = locale).to_string(),
            "cancel": rust_i18n::t!("common.cancel", locale = locale).to_string(),
        },
        "errors": {
            "server_error_retry": rust_i18n::t!("error.server_error_retry", locale = locale).to_string(),
            // Story 23-10 (#805, #796).
            "no_answer": rust_i18n::t!("error.no_answer", locale = locale).to_string(),
            "search_session_expired": rust_i18n::t!("error.search_session_expired", locale = locale).to_string(),
            "log_in_again": rust_i18n::t!("error.log_in_again", locale = locale).to_string(),
        },
        // #701 — the entries the browser shows by itself: the server's own
        // markup with an empty message, filled by `feedback-shape.js`.
        "feedback": {
            "error": feedback_html_entry("", "error", "", "", "", locale),
            "warning": feedback_html_entry("", "warning", "", "", "", locale),
        },
        // Camera scan — the button, dialog and status lines that
        // `static/js/camera-scan.js` builds.
        "camera_scan": camera_scan_bundle(locale),
    });
    serde_json::to_string(&bundle)
        .unwrap_or_else(|_| "{}".to_string())
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

/// The keys of the `camera_scan` group of the JS i18n bundle — every one is
/// read by `static/js/camera-scan.js` (`text(key)`).
pub const CAMERA_SCAN_BUNDLE_KEYS: [&str; 10] = [
    "button",
    "title",
    "hint",
    "close",
    "starting",
    "scanning",
    "error_denied",
    "error_no_camera",
    "error_busy",
    "error_failed",
];

fn camera_scan_bundle(locale: &str) -> serde_json::Value {
    let map: serde_json::Map<String, serde_json::Value> = CAMERA_SCAN_BUNDLE_KEYS
        .iter()
        .map(|key| {
            let full_key = format!("camera_scan.{key}");
            let value = rust_i18n::t!(&full_key, locale = locale).to_string();
            ((*key).to_string(), serde_json::Value::String(value))
        })
        .collect();
    serde_json::Value::Object(map)
}

/// Story 11-21 — above this many pending proposals the nav badge reads
/// `99+`, so the widest badge is known and fits the navigation row in
/// every locale (sidebar, drawer). The accessible name keeps the exact
/// count.
pub const PROPOSALS_BADGE_CAP: u64 = 99;

/// The nav badge text for `count` pending proposals: `None` at zero or
/// when the count was not taken (anonymous, HTMX fragment, failure).
pub fn proposals_badge_text(count: Option<u64>) -> Option<String> {
    match count {
        None | Some(0) => None,
        Some(n) if n > PROPOSALS_BADGE_CAP => Some(format!("{PROPOSALS_BADGE_CAP}+")),
        Some(n) => Some(n.to_string()),
    }
}

/// The screen-reader-only text that follows the nav entry's visible label
/// when a badge shows: the exact count (the badge caps at 99+). The
/// accessible name is built from the content — label, then this text —
/// never from an `aria-label`: an `aria-label` lets the visible text
/// ("Proposals" + badge) drift out of the name, which axe 4.14 flags as
/// `label-content-name-mismatch` (WCAG 2.5.3, story 18-1). No leading
/// comma: Chromium puts a space around the `sr-only` span, so ", 3"
/// would read "Proposals , 3"; the template puts a literal space instead
/// so other engines do not glue "Proposals3".
pub fn proposals_pending_sr(count: Option<u64>, locale: &str) -> Option<String> {
    match count {
        None | Some(0) => None,
        Some(n) => Some(
            rust_i18n::t!("nav.proposals_pending_sr", locale = locale, count = n).to_string(),
        ),
    }
}

/// Story 14-2 review — the settings scalars every full page carries.
/// Handlers get them from `AppState::page_settings()` (one read of the
/// settings cache) and hand them to [`base_context`], which stays pool-
/// and state-free so it is unit-testable.
#[derive(Debug, Clone, Copy)]
pub struct PageSettings {
    pub session_timeout_secs: u64,
    pub scanner_burst_threshold_ms: u64,
}

impl Default for PageSettings {
    fn default() -> Self {
        let s = crate::config::AppSettings::default();
        PageSettings {
            session_timeout_secs: s.session_timeout_secs,
            scanner_burst_threshold_ms: s.scanner_burst_threshold_ms,
        }
    }
}

/// Build the shared fields for a full-page render. Caller provides the
/// page-specific `current_page` slug + the original request URI (used
/// for the language-toggle hidden input and the lang-toggle aria label),
/// plus the [`PageSettings`] (handler reads them off
/// `AppState::page_settings()` and passes them in — keeping the helper
/// pool-free so it stays unit-testable without a live DbPool).
pub fn base_context(
    session: &crate::middleware::auth::Session,
    locale: &str,
    current_page: &'static str,
    uri: &axum::http::Uri,
    page: PageSettings,
) -> BaseContextFields {
    BaseContextFields {
        lang: locale.to_string(),
        role: session.role.to_string(),
        current_page,
        skip_label: rust_i18n::t!("nav.skip_to_content", locale = locale).to_string(),
        connection_status: ConnectionStatusContext::new(locale),
        shortcuts_cheat_sheet: ShortcutsCheatSheetContext::new(locale),
        session_timeout_secs: page.session_timeout_secs,
        scanner_burst_threshold_ms: page.scanner_burst_threshold_ms,
        csrf_token: session.csrf_token.clone(),
        nav_groups: nav_groups(
            &session.role.to_string(),
            current_page,
            locale,
            session.pending_proposals,
        ),
        nav_login: rust_i18n::t!("nav.login", locale = locale).to_string(),
        nav_logout: rust_i18n::t!("nav.logout", locale = locale).to_string(),
        nav_main_label: rust_i18n::t!("nav.main_label", locale = locale).to_string(),
        nav_home_label: rust_i18n::t!("nav.home_label", locale = locale).to_string(),
        nav_menu_open: rust_i18n::t!("nav.menu_open", locale = locale).to_string(),
        nav_menu_close: rust_i18n::t!("nav.menu_close", locale = locale).to_string(),
        nav_menu_dialog: rust_i18n::t!("nav.menu_dialog", locale = locale).to_string(),
        nav_collapse: rust_i18n::t!("nav.collapse_menu", locale = locale).to_string(),
        nav_expand: rust_i18n::t!("nav.expand_menu", locale = locale).to_string(),
        nav_theme_toggle: rust_i18n::t!("nav.theme_toggle", locale = locale).to_string(),
        nav_language_label: rust_i18n::t!("nav.language_label", locale = locale).to_string(),
        current_url: current_url(uri),
        lang_toggle_aria: rust_i18n::t!("nav.language_toggle_aria", locale = locale).to_string(),
        js_i18n: build_js_i18n_bundle(locale),
    }
}

/// Test-only constructor for [`BaseContextFields`]. Issue #398 collapsed
/// the per-test flat base-field blocks (lang / role / nav_* / …) into this
/// single call: callers pass the role, current_page slug, and
/// session-timeout that matter to their assertions; the nav labels +
/// skip_label + lang_toggle_aria resolve from the real `en` locale (so a
/// label tweak doesn't silently desync a hand-copied test literal),
/// csrf_token is the conventional `"tok"` stub, and current_url is `"/"`
/// (no test asserts on it — it only feeds the nav language-toggle form).
#[cfg(test)]
pub(crate) fn test_base_context(
    role: &str,
    current_page: &'static str,
    session_timeout_secs: u64,
) -> BaseContextFields {
    let locale = "en";
    BaseContextFields {
        lang: locale.to_string(),
        role: role.to_string(),
        current_page,
        skip_label: rust_i18n::t!("nav.skip_to_content", locale = locale).to_string(),
        connection_status: ConnectionStatusContext::new(locale),
        shortcuts_cheat_sheet: ShortcutsCheatSheetContext::new(locale),
        session_timeout_secs,
        scanner_burst_threshold_ms: PageSettings::default().scanner_burst_threshold_ms,
        csrf_token: "tok".to_string(),
        nav_groups: nav_groups(role, current_page, locale, None),
        nav_login: rust_i18n::t!("nav.login", locale = locale).to_string(),
        nav_logout: rust_i18n::t!("nav.logout", locale = locale).to_string(),
        nav_main_label: rust_i18n::t!("nav.main_label", locale = locale).to_string(),
        nav_home_label: rust_i18n::t!("nav.home_label", locale = locale).to_string(),
        nav_menu_open: rust_i18n::t!("nav.menu_open", locale = locale).to_string(),
        nav_menu_close: rust_i18n::t!("nav.menu_close", locale = locale).to_string(),
        nav_menu_dialog: rust_i18n::t!("nav.menu_dialog", locale = locale).to_string(),
        nav_collapse: rust_i18n::t!("nav.collapse_menu", locale = locale).to_string(),
        nav_expand: rust_i18n::t!("nav.expand_menu", locale = locale).to_string(),
        nav_theme_toggle: rust_i18n::t!("nav.theme_toggle", locale = locale).to_string(),
        nav_language_label: rust_i18n::t!("nav.language_label", locale = locale).to_string(),
        current_url: "/".to_string(),
        lang_toggle_aria: rust_i18n::t!("nav.language_toggle_aria", locale = locale).to_string(),
        js_i18n: build_js_i18n_bundle(locale),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_alt_is_in_the_readers_locale() {
        assert_eq!(cover_alt("en", "Dune"), "Cover of Dune");
        assert_eq!(cover_alt("fr", "Dune"), "Couverture de Dune");
        assert_eq!(cover_alt("de", "Dune"), "Cover von Dune");
        assert_eq!(cover_alt("it", "Dune"), "Copertina di Dune");
    }

    #[test]
    fn like_prefix_pattern_escapes_metacharacters() {
        assert_eq!(like_prefix_pattern("Astérix"), "Astérix%");
        assert_eq!(like_prefix_pattern(""), "%");
        assert_eq!(like_prefix_pattern("50%_a\\b"), "50\\%\\_a\\\\b%");
        assert_eq!(like_contains_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }

    // ─── Story 11-21 — proposals nav badge ─────────────────────────

    #[test]
    fn proposals_badge_hidden_at_zero_or_uncounted() {
        assert_eq!(proposals_badge_text(None), None);
        assert_eq!(proposals_badge_text(Some(0)), None);
        assert_eq!(proposals_pending_sr(None, "en"), None);
        assert_eq!(proposals_pending_sr(Some(0), "fr"), None);
    }

    #[test]
    fn proposals_badge_caps_at_99_plus() {
        assert_eq!(proposals_badge_text(Some(1)).as_deref(), Some("1"));
        assert_eq!(proposals_badge_text(Some(99)).as_deref(), Some("99"));
        assert_eq!(proposals_badge_text(Some(100)).as_deref(), Some("99+"));
        assert_eq!(proposals_badge_text(Some(12_345)).as_deref(), Some("99+"));
    }

    #[test]
    fn proposals_pending_sr_states_the_exact_count() {
        assert_eq!(
            proposals_pending_sr(Some(3), "en").as_deref(),
            Some("3 pending")
        );
        assert_eq!(
            proposals_pending_sr(Some(150), "fr").as_deref(),
            Some("150 en attente")
        );
        for (loc, expected) in [
            ("en", "7 pending"),
            ("fr", "7 en attente"),
            ("de", "7 ausstehend"),
            ("it", "7 in attesa"),
        ] {
            let sr = proposals_pending_sr(Some(7), loc).unwrap();
            assert_eq!(sr, expected, "{loc}");
            // The label is not repeated: it is the visible text before it.
            let label = rust_i18n::t!("nav.proposals", locale = loc).to_string();
            assert!(!sr.contains(&label), "{loc}: {sr}");
        }
    }

    // ─── Story 11-1 (#497) — ISBN-10 → ISBN-13 ────────────────────

    #[test]
    fn isbn10_to_isbn13_converts_production_examples() {
        assert_eq!(isbn10_to_isbn13("2205001213").as_deref(), Some("9782205001211"));
        assert_eq!(isbn10_to_isbn13("2205011502").as_deref(), Some("9782205011500"));
        assert_eq!(isbn10_to_isbn13("0201633612").as_deref(), Some("9780201633610"));
    }

    #[test]
    fn isbn10_to_isbn13_accepts_x_check_digit_in_either_case() {
        assert_eq!(isbn10_to_isbn13("080442957X").as_deref(), Some("9780804429573"));
        assert_eq!(isbn10_to_isbn13("080442957x").as_deref(), Some("9780804429573"));
    }

    #[test]
    fn isbn10_to_isbn13_rejects_bad_checksum() {
        assert_eq!(isbn10_to_isbn13("2205001214"), None);
        assert_eq!(isbn10_to_isbn13("2205001210"), None);
        // `X` where the checksum wants a digit.
        assert_eq!(isbn10_to_isbn13("220500121X"), None);
    }

    #[test]
    fn isbn10_to_isbn13_rejects_wrong_shape() {
        assert_eq!(isbn10_to_isbn13(""), None);
        assert_eq!(isbn10_to_isbn13("220500121"), None); // 9 chars
        assert_eq!(isbn10_to_isbn13("22050012130"), None); // 11 chars
        assert_eq!(isbn10_to_isbn13("9782205001211"), None); // already ISBN-13
        assert_eq!(isbn10_to_isbn13("X205001213"), None); // X outside last position
        assert_eq!(isbn10_to_isbn13("22050O1213"), None); // letter O
        assert_eq!(isbn10_to_isbn13("2205-01213"), None);
        assert_eq!(isbn10_to_isbn13("22050012é"), None); // multi-byte, 10 bytes
    }

    #[test]
    fn isbn10_to_isbn13_output_passes_ean13_validation() {
        let isbn13 = isbn10_to_isbn13("2205001213").unwrap();
        assert_eq!(
            ean13_check_digit(&isbn13),
            isbn13[12..].parse::<u32>().ok()
        );
    }

    #[test]
    fn compact_isbn_strips_separators_from_isbn_shapes_only() {
        assert_eq!(compact_isbn("978-2-07-036024-6"), "9782070360246");
        assert_eq!(compact_isbn("978 2 07 036024 6"), "9782070360246");
        assert_eq!(compact_isbn("2-07-036024-x"), "207036024x");
        assert_eq!(
            compact_isbn("978\u{2011}2\u{2013}07\u{a0}036024\t6"),
            "9782070360246"
        );
        assert_eq!(compact_isbn("9782070360246"), "9782070360246");
        assert_eq!(compact_isbn("Spider-Man"), "Spider-Man");
        assert_eq!(compact_isbn("1984 - 2001"), "1984 - 2001");
        assert_eq!(compact_isbn("V0042"), "V0042");
        // Multi-byte input never panics on the byte slice.
        assert_eq!(compact_isbn("é-é-é-é-é"), "é-é-é-é-é");
    }

    #[test]
    fn strip_isbn_separators_removes_every_separator_kind() {
        assert_eq!(
            strip_isbn_separators(" 978-2\u{2010}205\u{202f}00121\u{2014}1 "),
            "9782205001211"
        );
        assert_eq!(
            strip_isbn_separators("978\u{00ad}2\u{200b}07\u{2060}036024\u{2212}6\u{feff}"),
            "9782070360246"
        );
        assert_eq!(strip_isbn_separators("978\u{ff0d}2\u{fe63}07036024-6"), "9782070360246");
        assert_eq!(strip_isbn_separators("Spider-Man 3"), "SpiderMan3");
        assert_eq!(strip_isbn_separators(""), "");
    }

    #[test]
    fn a_typed_issn_is_stored_as_a_scan_computes_it() {
        for typed in ["2434-561x", "2434 561X", "2434561X", " 2434\u{2013}561x "] {
            assert_eq!(normalize_issn_input(typed).as_deref(), Some("2434561X"), "{typed:?}");
        }
        assert_eq!(normalize_issn_input(" - "), None);
    }

    #[test]
    fn identifier_without_separators_clears_a_separator_only_value() {
        assert_eq!(
            identifier_without_separators("978\u{2013}2\u{a0}07 036024-6").as_deref(),
            Some("9782070360246")
        );
        assert_eq!(identifier_without_separators(" 0 12345 67890 5 ").as_deref(), Some("012345678905"));
        for blank in ["", "  ", "-", "\u{2014}", "\u{00ad}"] {
            assert_eq!(identifier_without_separators(blank), None, "{blank:?}");
        }
    }

    #[test]
    fn ean13_check_digit_computes_known_values() {
        assert_eq!(ean13_check_digit("978207036024"), Some(6));
        assert_eq!(ean13_check_digit("9782070360246"), Some(6)); // ignores char 13
        assert_eq!(ean13_check_digit("977000000000"), Some(3));
        assert_eq!(ean13_check_digit("97820703602"), None); // too short
        assert_eq!(ean13_check_digit("97820703602A"), None); // non-digit
    }

    #[test]
    fn hex_is_lowercase_with_two_digits_per_byte() {
        assert_eq!(hex(&[0, 9, 10, 255]), "00090aff");
        assert_eq!(hex(&[]), "");
    }

    #[test]
    fn generate_session_token_length_is_44() {
        // 32 bytes → STANDARD base64 with padding → 44 chars. Locks the
        // wire format expected by the `sessions.token` schema (VARCHAR(64))
        // and by `tasks/anonymous_session_purge.rs` (which assumes 44-char
        // tokens when crafting LIKE patterns).
        assert_eq!(generate_session_token().len(), 44);
    }

    #[test]
    fn generate_session_token_is_unique() {
        assert_ne!(generate_session_token(), generate_session_token());
    }

    #[test]
    fn generate_csrf_token_length_is_43() {
        // 32 bytes → URL_SAFE_NO_PAD base64 → 43 chars (no `=` padding).
        // Matches the existing CSRF wire format read by
        // `templates/layouts/base.html` (the `<meta name="csrf-token">`
        // value) and `static/js/csrf.js` (the `X-CSRF-Token` header).
        assert_eq!(generate_csrf_token().len(), 43);
    }

    #[test]
    fn generate_csrf_token_is_unique() {
        assert_ne!(generate_csrf_token(), generate_csrf_token());
    }

    #[test]
    fn generate_csrf_token_is_url_safe_charset() {
        // Sanity: URL_SAFE base64 uses `[A-Za-z0-9_-]` only — no `+`/`/`/`=`.
        // A regression that swapped to STANDARD here would silently break
        // the `X-CSRF-Token` header on Set-Cookie + Cookie round-trips.
        let tok = generate_csrf_token();
        assert!(
            tok.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
            "CSRF token must use URL-safe charset: {tok:?}"
        );
    }

    #[test]
    fn test_current_url_path_only() {
        let uri: axum::http::Uri = "/catalog".parse().unwrap();
        assert_eq!(current_url(&uri), "/catalog");
    }

    #[test]
    fn test_current_url_with_query() {
        let uri: axum::http::Uri = "/catalog?q=tintin&sort=title".parse().unwrap();
        assert_eq!(current_url(&uri), "/catalog?q=tintin&sort=title");
    }

    #[test]
    fn test_current_url_root() {
        let uri: axum::http::Uri = "/".parse().unwrap();
        assert_eq!(current_url(&uri), "/");
    }

    #[test]
    fn test_current_url_empty_query_drops_question_mark() {
        let uri: axum::http::Uri = "/foo".parse().unwrap();
        assert_eq!(current_url(&uri), "/foo");
    }

    #[test]
    fn test_url_encode_simple() {
        assert_eq!(url_encode("hello"), "hello");
    }

    #[test]
    fn test_url_encode_spaces() {
        assert_eq!(url_encode("hello world"), "hello%20world");
    }

    #[test]
    fn test_url_encode_ampersand() {
        assert_eq!(url_encode("rock&roll"), "rock%26roll");
    }

    #[test]
    fn test_url_encode_special() {
        assert_eq!(url_encode("a=b&c=d"), "a%3Db%26c%3Dd");
    }

    #[test]
    fn test_html_escape_special_chars() {
        assert_eq!(
            html_escape("<script>alert('xss')</script>"),
            "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;"
        );
    }

    #[test]
    fn test_html_escape_ampersand() {
        assert_eq!(html_escape("Tom & Jerry"), "Tom &amp; Jerry");
    }

    #[test]
    fn test_html_escape_quotes() {
        assert_eq!(
            html_escape(r#"He said "hello""#),
            "He said &quot;hello&quot;"
        );
    }

    #[test]
    fn test_html_escape_clean_string() {
        assert_eq!(html_escape("Hello World"), "Hello World");
    }

    #[test]
    fn test_html_escape_empty() {
        assert_eq!(html_escape(""), "");
    }

    #[test]
    fn format_percent_en_basic() {
        assert_eq!(format_percent(33.3, "en"), "33.3%");
    }

    #[test]
    fn format_percent_fr_basic() {
        assert_eq!(format_percent(33.3, "fr"), "33,3\u{00A0}%");
    }

    /// AC9 NBSP invariant: French typography requires `U+00A0` between the
    /// digit run and the `%` sign (not a regular U+0020 space). A future
    /// "simplification" that swaps `\u{00A0}` for a regular space would
    /// allow visual line-wrap between the number and the unit — wrong.
    #[test]
    fn format_percent_fr_uses_nbsp() {
        let s = format_percent(50.0, "fr");
        let bytes = s.as_bytes();
        // The character before the trailing '%' must be NBSP (U+00A0,
        // encoded as 2 bytes 0xC2 0xA0 in UTF-8), NOT a regular space.
        let pct_pos = s.rfind('%').expect("percent sign present");
        // pct_pos is a byte index pointing at '%'; the two preceding bytes
        // are the UTF-8 encoding of NBSP.
        assert!(
            pct_pos >= 2,
            "string too short to carry NBSP before '%': {s:?}"
        );
        assert_eq!(
            &bytes[pct_pos - 2..pct_pos],
            &[0xC2, 0xA0],
            "expected NBSP (0xC2 0xA0) immediately before '%' in {s:?}"
        );
        // Negative assertion: the byte right before '%' must NOT be a
        // regular ASCII space (0x20) — proves the previous assertion is
        // not satisfied accidentally by some other 2-byte sequence.
        assert_ne!(bytes[pct_pos - 1], 0x20);
    }

    #[test]
    fn format_percent_one_decimal_kept_en() {
        assert_eq!(format_percent(100.0, "en"), "100.0%");
        assert_eq!(format_percent(0.0, "en"), "0.0%");
    }

    #[test]
    fn format_percent_one_decimal_kept_fr() {
        assert_eq!(format_percent(100.0, "fr"), "100,0\u{00A0}%");
    }

    #[test]
    fn format_percent_rounds_to_one_decimal() {
        // 1/3 → 33.333... → 33.3
        assert_eq!(format_percent((1.0 / 3.0) * 100.0, "en"), "33.3%");
        // 2/3 → 66.666... → 66.7
        assert_eq!(format_percent((2.0 / 3.0) * 100.0, "en"), "66.7%");
        assert_eq!(format_percent((2.0 / 3.0) * 100.0, "fr"), "66,7\u{00A0}%");
    }

    #[test]
    fn format_percent_unknown_locale_falls_back_to_en() {
        assert_eq!(format_percent(42.5, "xx"), "42.5%");
        assert_eq!(format_percent(42.5, ""), "42.5%");
    }

    /// #630 item 2 — a decimal comma in German and Italian, as in French.
    #[test]
    fn decimals_follow_the_reader_language() {
        assert_eq!(format_percent(42.5, "de"), "42,5\u{00A0}%");
        assert_eq!(format_percent(42.5, "it"), "42,5%");
        for loc in ["fr", "de", "it"] {
            assert_eq!(format_amount(123.4, loc), "123,40");
            assert_eq!(format_amount(1_234_567.89, loc), "1234567,89");
        }
        for loc in ["en", "xx"] {
            assert_eq!(format_amount(123.4, loc), "123.40");
            assert_eq!(format_amount(0.0, loc), "0.00");
        }
    }

    // ─── #35 slice — base_context helper coverage ──────────────────

    fn test_uri() -> axum::http::Uri {
        "/some/path?q=test".parse().expect("valid uri")
    }

    #[test]
    fn base_context_carries_session_role_and_csrf_token() {
        let session = crate::middleware::auth::Session::anonymous_with_token(
            "csrf-token-abc".to_string(),
        );
        let page = PageSettings {
            session_timeout_secs: 7200,
            scanner_burst_threshold_ms: 35,
        };
        let ctx = base_context(&session, "en", "loans", &test_uri(), page);
        assert_eq!(ctx.role, "anonymous");
        assert_eq!(ctx.csrf_token, "csrf-token-abc");
        assert_eq!(ctx.current_page, "loans");
        assert_eq!(ctx.session_timeout_secs, 7200);
        assert_eq!(ctx.scanner_burst_threshold_ms, 35);
    }

    #[test]
    fn base_context_current_url_reflects_uri() {
        let session = crate::middleware::auth::Session::anonymous_with_token(String::new());
        let ctx = base_context(&session, "en", "x", &test_uri(), PageSettings::default());
        assert_eq!(ctx.current_url, "/some/path?q=test");
    }

    #[test]
    fn base_context_resolves_i18n_keys_per_locale() {
        let session = crate::middleware::auth::Session::anonymous_with_token(String::new());
        let en = base_context(&session, "en", "x", &test_uri(), PageSettings::default());
        let fr = base_context(&session, "fr", "x", &test_uri(), PageSettings::default());
        // lang field reflects the requested locale.
        assert_eq!(en.lang, "en");
        assert_eq!(fr.lang, "fr");
        // The nav.* keys exist in every locale; the EN + FR strings differ
        // for at least one of them (nav.borrowers is "Borrowers" vs
        // "Emprunteurs"). If both came back identical, the i18n key
        // lookup is failing silently.
        assert_ne!(
            en.nav_groups[1][0].label, fr.nav_groups[1][0].label,
            "EN and FR translations must differ — check that locale files \
             ship the nav.catalog key in both"
        );
        // skip_to_content + language_toggle_aria similarly differ.
        assert_ne!(en.skip_label, fr.skip_label);
        assert_ne!(en.lang_toggle_aria, fr.lang_toggle_aria);
    }

    #[test]
    fn base_context_populates_all_nav_fields() {
        // Regression guard: if a future refactor drops a nav field from
        // base_context, this test fails because the field would be empty.
        // Every nav.* i18n key exists in en.yml — silent miss would
        // surface as empty string here.
        let session = crate::middleware::auth::Session::anonymous_with_token(String::new());
        let ctx = base_context(&session, "en", "x", &test_uri(), PageSettings::default());
        let entry_labels: Vec<(&str, &String)> = ctx
            .nav_groups
            .iter()
            .flatten()
            .map(|e| (e.key, &e.label))
            .collect();
        assert!(!entry_labels.is_empty(), "the anonymous navigation has entries");
        for (name, value) in entry_labels.into_iter().chain([
            ("nav_login", &ctx.nav_login),
            ("nav_logout", &ctx.nav_logout),
            ("nav_menu_open", &ctx.nav_menu_open),
            ("nav_menu_close", &ctx.nav_menu_close),
            ("nav_menu_dialog", &ctx.nav_menu_dialog),
            ("nav_collapse", &ctx.nav_collapse),
            ("nav_expand", &ctx.nav_expand),
            ("nav_theme_toggle", &ctx.nav_theme_toggle),
            ("nav_language_label", &ctx.nav_language_label),
        ]) {
            assert!(!value.is_empty(), "{name} must not be empty");
            assert!(
                !value.contains('.'),
                "{name} resolved to the raw i18n key {value} — missing en.yml entry?"
            );
        }
    }

    // ─── #386 — JS i18n bundle ─────────────────────────────────────

    #[test]
    fn js_i18n_bundle_carries_session_keys_as_valid_json() {
        let json = build_js_i18n_bundle("en");
        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("bundle must be valid JSON");
        let session = &parsed["session"];
        for key in [
            "expiry_soon",
            "expiry_in_minutes",
            "stay_connected",
            "dismiss_aria",
        ] {
            assert!(
                session[key].as_str().is_some_and(|s| !s.is_empty()),
                "session.{key} must be a non-empty string in the bundle"
            );
        }
        // The parameterized string keeps its client-substituted placeholder.
        assert!(
            session["expiry_in_minutes"]
                .as_str()
                .unwrap()
                .contains("%{minutes}"),
            "expiry_in_minutes must preserve the %{{minutes}} placeholder for client-side substitution"
        );
    }

    #[test]
    fn js_i18n_bundle_resolves_per_locale() {
        let en = build_js_i18n_bundle("en");
        let de = build_js_i18n_bundle("de");
        // de/it were the gap the hand-synced JS objects never covered —
        // prove the server-side bundle resolves them and differs from en.
        let en_v: serde_json::Value = serde_json::from_str(&en).unwrap();
        let de_v: serde_json::Value = serde_json::from_str(&de).unwrap();
        assert_ne!(
            en_v["session"]["stay_connected"], de_v["session"]["stay_connected"],
            "de bundle must carry the German string, not the English fallback"
        );
    }

    // ─── #403 — i18n-bundle sweep (inline-form.js + mybibli.js) ───

    #[test]
    fn js_i18n_bundle_carries_403_sweep_keys() {
        let json = build_js_i18n_bundle("en");
        let parsed: serde_json::Value =
            serde_json::from_str(&json).expect("bundle must be valid JSON");
        assert!(
            parsed["inline_form"]["modal_busy"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "inline_form.modal_busy must be a non-empty string in the bundle"
        );
        let retry = parsed["errors"]["server_error_retry"]
            .as_str()
            .expect("errors.server_error_retry must be a string");
        assert!(!retry.is_empty());
        // The parameterized string keeps its client-substituted placeholder.
        assert!(
            retry.contains("%{status}"),
            "server_error_retry must preserve the %{{status}} placeholder for client-side substitution"
        );
    }

    #[test]
    fn js_i18n_bundle_403_keys_resolve_in_de_and_it() {
        // de/it copy is the net-new content of #403 — prove both resolve
        // to a translated string, not the English fallback or the raw key.
        let en: serde_json::Value =
            serde_json::from_str(&build_js_i18n_bundle("en")).unwrap();
        for loc in ["de", "it"] {
            let v: serde_json::Value =
                serde_json::from_str(&build_js_i18n_bundle(loc)).unwrap();
            for (a, b) in [
                (&v["inline_form"]["modal_busy"], &en["inline_form"]["modal_busy"]),
                (
                    &v["errors"]["server_error_retry"],
                    &en["errors"]["server_error_retry"],
                ),
                (&v["errors"]["no_answer"], &en["errors"]["no_answer"]),
                (&v["errors"]["search_session_expired"], &en["errors"]["search_session_expired"]),
                (&v["errors"]["log_in_again"], &en["errors"]["log_in_again"]),
            ] {
                assert_ne!(a, b, "{loc} bundle must differ from en");
                assert!(
                    !a.as_str().unwrap().contains("inline_form.")
                        && !a.as_str().unwrap().contains("error."),
                    "{loc} value must not be a raw i18n key: {a}"
                );
            }
        }
    }

    /// #701 — the entries the browser shows by itself are the server's own
    /// markup, dismiss name included, in the request locale.
    #[test]
    fn js_i18n_bundle_carries_the_empty_feedback_entries_in_each_locale() {
        for loc in ["en", "fr", "de", "it"] {
            let v: serde_json::Value = serde_json::from_str(&build_js_i18n_bundle(loc)).unwrap();
            let name = rust_i18n::t!("feedback.dismiss_aria", locale = loc).to_string();
            for variant in ["error", "warning"] {
                let entry = v["feedback"][variant].as_str().unwrap();
                assert_eq!(entry, feedback_html_entry("", variant, "", "", "", loc));
                assert!(entry.contains(&format!("aria-label=\"{}\"", html_escape(&name))), "{loc}: {entry}");
                assert_eq!(entry.matches("data-feedback-message").count(), 1);
            }
        }
    }

    /// #701 — the markup is written once: no other source file, template or
    /// script builds an entry's frame by hand.
    #[test]
    fn the_feedback_entry_markup_is_written_once() {
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if entry.is_dir() {
                    if !entry.ends_with("vendor") {
                        walk(&entry, found);
                    }
                } else if let Ok(text) = std::fs::read_to_string(&entry)
                    && text.contains(concat!("rounded-r", " feedback-entry"))
                {
                    found.push(entry.display().to_string());
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = Vec::new();
        for dir in ["src", "templates", "static/js"] {
            walk(&root.join(dir), &mut found);
        }
        assert_eq!(found, [root.join("src/utils.rs").display().to_string()]);
    }

    /// Camera scan — every string `camera-scan.js` reads travels in the
    /// bundle, translated in each locale (never the raw key, never the
    /// English text in fr / de / it).
    #[test]
    fn js_i18n_bundle_carries_the_camera_scan_strings_in_each_locale() {
        let en: serde_json::Value = serde_json::from_str(&build_js_i18n_bundle("en")).unwrap();
        for loc in ["en", "fr", "de", "it"] {
            let v: serde_json::Value = serde_json::from_str(&build_js_i18n_bundle(loc)).unwrap();
            for key in CAMERA_SCAN_BUNDLE_KEYS {
                let value = v["camera_scan"][key]
                    .as_str()
                    .unwrap_or_else(|| panic!("{loc}: camera_scan.{key} missing"));
                assert!(!value.is_empty(), "{loc}: camera_scan.{key} empty");
                assert!(
                    !value.starts_with("camera_scan."),
                    "{loc}: camera_scan.{key} is the raw key"
                );
                if loc != "en" {
                    assert_ne!(
                        value,
                        en["camera_scan"][key].as_str().unwrap(),
                        "{loc}: camera_scan.{key} is the English text"
                    );
                }
            }
        }
    }

    /// Every key the camera module reads is listed in the bundle, and the
    /// bundle carries no key the module never reads.
    #[test]
    fn camera_scan_bundle_keys_match_what_the_module_reads() {
        let js = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("static/js/camera-scan.js"),
        )
        .unwrap();
        let re = regex::Regex::new(r#"(?:text|setStatus)\("([a-z_]+)""#).unwrap();
        let mut read: Vec<&str> = re
            .captures_iter(&js)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        // errorKey() returns the four error keys by name.
        let err_re = regex::Regex::new(r#"return "(error_[a-z_]+)""#).unwrap();
        read.extend(err_re.captures_iter(&js).map(|c| c.get(1).unwrap().as_str()));
        read.sort_unstable();
        read.dedup();
        let mut listed: Vec<&str> = CAMERA_SCAN_BUNDLE_KEYS.to_vec();
        listed.sort_unstable();
        assert_eq!(read, listed);
    }

    #[test]
    fn js_i18n_bundle_escapes_angle_brackets_for_safe_embedding() {
        // The serialized bundle must never contain a literal `<` or `>` —
        // they're \uXXXX-escaped so a future translated value containing
        // `</script>` can't break out of the data island.
        let json = build_js_i18n_bundle("en");
        assert!(
            !json.contains('<') && !json.contains('>'),
            "bundle must escape < and > to \\u003c / \\u003e: {json}"
        );
    }

    // Story 13-7 (#586) — dates.

    #[test]
    fn format_date_localized_follows_the_locale_convention() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 11, 3).unwrap();
        assert_eq!(format_date_localized(d, "en"), "2026-11-03");
        assert_eq!(format_date_localized(d, "fr"), "03/11/2026");
        assert_eq!(format_date_localized(d, "it"), "03/11/2026");
        assert_eq!(format_date_localized(d, "de"), "03.11.2026");
        assert_eq!(format_date_localized(d, "xx"), "2026-11-03");
    }

    #[test]
    fn parse_added_since_accepts_a_date_or_an_instant() {
        let at = |y, m, d, h, mi, s| {
            chrono::NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(h, mi, s)
                .unwrap()
        };
        assert_eq!(parse_added_since("2026-10-31"), Some(at(2026, 10, 31, 0, 0, 0)));
        assert_eq!(parse_added_since(" 2026-10-31 "), Some(at(2026, 10, 31, 0, 0, 0)));
        assert_eq!(
            parse_added_since("2026-10-31T08:15:00Z"),
            Some(at(2026, 10, 31, 8, 15, 0))
        );
        // An offset is converted to UTC.
        assert_eq!(
            parse_added_since("2026-10-31T08:15:00+01:00"),
            Some(at(2026, 10, 31, 7, 15, 0))
        );
        assert_eq!(
            parse_added_since("2026-10-31T08:15:30"),
            Some(at(2026, 10, 31, 8, 15, 30))
        );
        assert_eq!(parse_added_since("2026-10-31T08:15"), Some(at(2026, 10, 31, 8, 15, 0)));
        for bad in ["", "yesterday", "31/10/2026", "2026-13-01", "2026-02-30", "2026-10-31 08:15"] {
            assert_eq!(parse_added_since(bad), None, "{bad}");
        }
    }

    #[test]
    fn parse_iso_date_requires_year_month_day() {
        assert_eq!(
            parse_iso_date("2026-11-03"),
            chrono::NaiveDate::from_ymd_opt(2026, 11, 3)
        );
        assert_eq!(parse_iso_date("03.11.2026"), None);
        assert_eq!(parse_iso_date(""), None);
    }

    #[test]
    fn record_dates_are_localized_and_empty_when_unknown() {
        let ts = crate::models::date_added::RecordTimestamps {
            created_at: chrono::NaiveDate::from_ymd_opt(2026, 10, 31)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap(),
            updated_at: chrono::NaiveDate::from_ymd_opt(2026, 11, 3)
                .unwrap()
                .and_hms_opt(18, 30, 0)
                .unwrap(),
        };
        let utc = chrono_tz::UTC;
        let en = RecordDates::new(Some(ts), "en", utc);
        assert_eq!(en.added_on, "Added on 2026-10-31");
        assert_eq!(en.modified_on, "Modified on 2026-11-03");
        let fr = RecordDates::new(Some(ts), "fr", utc);
        assert_eq!(fr.added_on, "Ajouté le 31/10/2026");
        assert_eq!(RecordDates::new(None, "en", utc), RecordDates::default());
        // Story 15-1 — the day is the instance zone's: 23:30 UTC on
        // 3 Nov is 00:30 on 4 Nov in Zurich.
        let late = crate::models::date_added::RecordTimestamps {
            updated_at: chrono::NaiveDate::from_ymd_opt(2026, 11, 3)
                .unwrap()
                .and_hms_opt(23, 30, 0)
                .unwrap(),
            ..ts
        };
        let zurich = RecordDates::new(Some(late), "en", chrono_tz::Europe::Zurich);
        assert_eq!(zurich.added_on, "Added on 2026-10-31");
        assert_eq!(zurich.modified_on, "Modified on 2026-11-04");
    }
}
