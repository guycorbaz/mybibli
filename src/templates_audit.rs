//! CSP regression gate — fails the build if any inline `<script>`,
//! `<style>`, `style="..."`, or inline event-handler attribute appears
//! in the `templates/` tree.
//!
//! Story 7.4 / NFR15 / AR16 — strict CSP (`script-src 'self'`,
//! `style-src 'self'`) blocks every form of inline executable / inline
//! style. Eyeballing the diff is not a reliable gate; this test is.
//!
//! Allowances:
//! - `<script src="...">` — external script, fine under `script-src 'self'`.
//! - `<script type="application/json">` / `application/ld+json` /
//!   `text/x-template` — non-executable data islands, not blocked by CSP.
//! - Empty `<script></script>` (whitespace only) — no executable body.
//!
//! The test scopes its walk to the project's `templates/` directory and
//! ignores anything else (e.g. `_bmad-output/` notes that may quote
//! template snippets in markdown).
//!
//! Story 7.5 — a fifth regex freezes the `hx-confirm=` attribute at the
//! five grandfathered sites. Any new occurrence must route through the
//! UX-DR8 Modal component (Epic 9) so it automatically inherits scanner
//! burst protection via `scanner-guard.js`.

#![cfg(test)]

use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

/// `hx-confirm=` is FORBIDDEN in all templates (post Epic 9 close).
/// The empty allowlist is the steady-state contract: any new occurrence
/// in `templates/` fails `hx_confirm_matches_allowlist` outright. The
/// audit infrastructure is preserved on purpose — re-introducing a
/// destructive flow with `hx-confirm=` requires editing this constant
/// (an explicit, reviewable act), not just adding the attribute.
const ALLOWED_HX_CONFIRM_SITES: &[(&str, usize)] = &[];

/// Issue #138 — companion allowlist for `hx-confirm=` literals emitted
/// from Rust `format!()` calls in `src/**/*.rs`. Same fail-closed
/// contract as `ALLOWED_HX_CONFIRM_SITES`: any NEW Rust-emitted
/// `hx-confirm=` must be migrated to the UX-DR8 Modal component before
/// landing. Empty since story 19-1 (#698) moved the location tree's
/// delete to the modal — the steady state, like the template allowlist.
const ALLOWED_HX_CONFIRM_RUST_SITES: &[(&str, usize)] = &[];

/// Issue #424 — sites where `text-stone-400` legitimately applies in LIGHT
/// mode, with the count locked so the exception cannot widen silently.
///
/// `text-stone-400` (#a8a29e) is 2.41:1 on the `bg-stone-50` page background
/// and 2.31:1 on the `bg-stone-100` hover shade — far below the WCAG 2.2 AA
/// 4.5:1 threshold for normal text. The house convention for dimmed text is
/// `text-stone-500 dark:text-stone-400` (4.59:1 light / 6.93:1 dark); rows
/// that turn `bg-stone-100` on hover need `text-stone-600` (6.99:1).
///
/// Each entry below is exempt for a reason that a contrast rule does not
/// reach, NOT because it is inconvenient to fix:
///
/// - `admin_health_panel.html` (2) — the two `disabled` bulk-action buttons.
///   WCAG 1.4.3 exempts inactive controls and axe skips `disabled` elements.
///   Darkening them would make a disabled button read as available.
/// - `catalog.rs` (1) and `catalog_contributors.rs` (1) — a decorative `·` separator whose only child is
///   `aria-hidden`, and the `animate-spin` skeleton SVG, likewise
///   `aria-hidden`. Neither carries text for a contrast rule to evaluate.
///
/// `locations.rs` and `titles.rs` are deliberately absent: both were migrated
/// by #424 and now carry zero. Prose mentions of the class inside `//`
/// comments do not count — the scan requires the token to follow whitespace,
/// a quote or `>`, so a backticked mention in documentation is not a match.
const ALLOWED_LIGHT_STONE_400_SITES: &[(&str, usize)] = &[
    ("templates/fragments/admin_health_panel.html", 2),
    ("src/routes/catalog.rs", 1),
    ("src/routes/catalog_contributors.rs", 1),
];

#[test]
fn no_inline_markup_in_templates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("templates");
    assert!(
        root.is_dir(),
        "templates directory not found at {}",
        root.display()
    );

    // Inline event handler attribute, anchored on a word boundary so unrelated
    // tokens like `python-on-foo=` or `iron-on=` don't match.
    let handler = Regex::new(
        r#"\bon(click|change|submit|focus|blur|input|key(down|up|press))\s*=\s*""#,
    )
    .unwrap();
    // Inline executable <script> block. Allow:
    //   - src="..."   → external script
    //   - type="application/json" / "application/ld+json" / "text/x-template" → data island, not executed
    //   - empty / whitespace-only block → no body to execute
    // Requires at least one non-whitespace char after the opening tag.
    //
    // Fix #24 (v1.7.9) sub-item 5: the `attrs` group walks attribute
    // chars as either a non-special char, a complete double-quoted
    // value, or a complete single-quoted value. Without this, a
    // literal `>` inside a quoted attr (e.g. `<script attr="a > b">`)
    // would terminate the match prematurely and the regex would
    // re-anchor on the next `<script>` token. No current template
    // hits this, but the regex now matches the HTML spec.
    let inline_script = Regex::new(
        r#"<script\b(?P<attrs>(?:[^>"']|"[^"]*"|'[^']*')*)>(?P<body>\s*\S[\s\S]*?)</script>"#,
    )
    .unwrap();
    let script_src_or_safe_type = Regex::new(
        r#"\bsrc\s*=|\btype\s*=\s*"(application/json|application/ld\+json|text/x-template)""#,
    )
    .unwrap();
    // Same quote-aware attrs grammar as inline_script (sub-item 5).
    let style_block = Regex::new(r#"<style\b(?:[^>"']|"[^"]*"|'[^']*')*>"#).unwrap();
    let style_attr = Regex::new(r#"\bstyle\s*=\s*""#).unwrap();

    let mut violations: Vec<(PathBuf, usize, &'static str, String)> = Vec::new();
    visit(&root, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        // Strip HTML comments before scanning so prose mentions of
        // `<style>` / `onclick=` / etc. inside `<!-- ... -->` don't trip
        // the regexes. Then mask SVG inner content so an inline
        // `<svg><style>...</style></svg>` (sub-item 4) doesn't false-
        // positive the bare-`<style>` check. Whitespace replacement keeps
        // line numbers aligned with the original file in both passes.
        let content = strip_svg_inner_blocks(&strip_html_comments(&raw));

        // Inline scripts: regex spans multiple lines, so we map match
        // start offset → 1-indexed line number for reporting.
        for m in inline_script.captures_iter(&content) {
            let attrs = m.name("attrs").map(|x| x.as_str()).unwrap_or("");
            // Skip scripts with src="..." or whitelisted type="..." (data islands).
            if script_src_or_safe_type.is_match(attrs) {
                continue;
            }
            let pos = m.get(0).unwrap().start();
            let line = 1 + content[..pos].matches('\n').count();
            let snippet = m
                .get(0)
                .unwrap()
                .as_str()
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            violations.push((path.to_path_buf(), line, "inline <script>", snippet));
        }

        for (line_idx, line) in content.lines().enumerate() {
            let line_no = line_idx + 1;
            if handler.is_match(line) {
                violations.push((
                    path.to_path_buf(),
                    line_no,
                    "inline event handler",
                    line.trim().to_string(),
                ));
            }
            if style_block.is_match(line) {
                violations.push((
                    path.to_path_buf(),
                    line_no,
                    "inline <style> block",
                    line.trim().to_string(),
                ));
            }
            if style_attr.is_match(line) {
                violations.push((
                    path.to_path_buf(),
                    line_no,
                    "inline style= attribute",
                    line.trim().to_string(),
                ));
            }
        }
    });

    if !violations.is_empty() {
        let mut report = String::from(
            "CSP-blocking inline markup found in templates/ — refactor required:\n",
        );
        for (path, line, kind, snippet) in &violations {
            let rel = path
                .strip_prefix(env!("CARGO_MANIFEST_DIR"))
                .unwrap_or(path);
            report.push_str(&format!(
                "  {}:{} [{}] {}\n",
                rel.display(),
                line,
                kind,
                snippet
            ));
        }
        panic!("{report}");
    }
}

/// Replace every `<!-- ... -->` block with same-width whitespace
/// (preserving newlines), so the rest of the audit scans only live markup
/// while line-number reporting still maps back to the original file.
///
/// Fix #24 (v1.7.9):
///   * Unterminated `<!--` no longer consumes the rest of the file —
///     pre-fix any inline-markup violation past an accidentally-truncated
///     comment was invisible to the audit.
///   * Operates on `&str` slices instead of byte-by-byte `as char`, so
///     accented characters in the failure-report snippets render
///     correctly instead of producing `Ã©`-style mojibake.
fn strip_html_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 4..];
        match after_open.find("-->") {
            Some(end) => {
                let span = &rest[start..start + 4 + end + 3];
                for ch in span.chars() {
                    out.push(if ch == '\n' { '\n' } else { ' ' });
                }
                rest = &rest[start + 4 + end + 3..];
            }
            None => {
                // Unterminated comment: keep the rest verbatim. The
                // template will fail to render anyway, but the audit
                // must not silently swallow later violations on top.
                out.push_str(&rest[start..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Replace every `<svg ...>...</svg>` block's inner content with same-width
/// whitespace so an inline `<svg><style>...</style></svg>` does not false-
/// positive the bare-`<style>` check. The opening `<svg>` tag itself is
/// preserved unchanged so its attributes (`class="..."` etc.) still scan.
/// Fix #24 (v1.7.9) sub-item 4 — defensive; no current SVG ships inline
/// `<style>`, but a future contributor pasting one in would land a CSP
/// hole that the audit silently misses.
fn strip_svg_inner_blocks(input: &str) -> String {
    let open_re = Regex::new(r"<svg\b[^>]*>").unwrap();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(m) = open_re.find(rest) {
        out.push_str(&rest[..m.end()]);
        let after_open = &rest[m.end()..];
        match after_open.find("</svg>") {
            Some(end) => {
                for ch in after_open[..end].chars() {
                    out.push(if ch == '\n' { '\n' } else { ' ' });
                }
                out.push_str("</svg>");
                rest = &after_open[end + 6..];
            }
            None => {
                out.push_str(after_open);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

fn visit(dir: &Path, f: &mut impl FnMut(&Path)) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            visit(&path, f);
        } else {
            f(&path);
        }
    }
}

/// Story 19-1 (#698, retro v1.28.1 A2) — literal accessible names left in
/// Rust-built markup, with their exact count. `src/utils.rs`: the dismiss
/// button of `feedback_html_action`, which has no request locale (127
/// callers) — localized when the four feedback renderers merge (#701).
const ALLOWED_LITERAL_NAMES_RUST_SITES: &[(&str, usize)] = &[("src/utils.rs", 1)];

/// The production part of a Rust source file, for the audits of
/// Rust-built markup (story 19-1), line count preserved: inline test
/// modules (`#[cfg(test)]`, possibly more attributes, then `mod … {`) are
/// blanked up to their closing brace — production code may follow one
/// (`config.rs`) —, out-of-line ones (`mod foo_tests;`, whose file is
/// skipped by name) and line comments too (doc comments quote markup on
/// purpose). A `#[cfg(test)]` on any other item does not hide anything else.
/// A test-only file (`#![cfg(test)]`) has no production part. Braces are
/// counted naively: a test module holding an unbalanced brace in a string
/// would end early (its rest scanned: false positives) or late (the
/// production code after it hidden). No such module exists today
/// (checked over `src/` in review 19-1); keep test strings balanced.
fn production_code(raw: &str) -> String {
    if raw.lines().any(|l| l.trim() == "#![cfg(test)]") {
        return String::new();
    }
    let lines: Vec<&str> = raw.lines().collect();
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "#[cfg(test)]" {
            // The declaration: the next line that is neither blank nor an attribute.
            let decl_at = lines[i + 1..]
                .iter()
                .position(|l| {
                    let t = l.trim();
                    !t.is_empty() && !t.starts_with("#[")
                })
                .map(|k| i + 1 + k);
            if let Some(j) = decl_at {
                let decl = lines[j].trim();
                let is_mod = decl.starts_with("mod ") || decl.contains(" mod ");
                if is_mod && decl.ends_with(';') {
                    out.extend(std::iter::repeat_n("", j + 1 - i));
                    i = j + 1;
                    continue;
                }
                if is_mod && decl.contains('{') {
                    let mut depth: i64 = 0;
                    let mut end = j;
                    for (k, l) in lines.iter().enumerate().skip(j) {
                        depth += l.matches('{').count() as i64 - l.matches('}').count() as i64;
                        end = k;
                        if depth <= 0 {
                            break;
                        }
                    }
                    out.extend(std::iter::repeat_n("", end + 1 - i));
                    i = end + 1;
                    continue;
                }
            }
        }
        let line = lines[i];
        out.push(if line.trim_start().starts_with("//") { "" } else { line });
        i += 1;
    }
    out.join("\n")
}

/// Production Rust sources under `src/` (story 19-1): `(repo-relative path,
/// production code)`, the audit itself and `*_tests.rs` files left out.
fn production_rust_sources(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    visit(&root.join("src"), &mut |path| {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if path.extension().and_then(|e| e.to_str()) != Some("rs")
            || name == "templates_audit.rs"
            || name.ends_with("_tests.rs")
        {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        out.push((rel, production_code(&raw)));
    });
    out.sort();
    out
}

/// `style="`, `on<event>="` in Rust-built markup (escaped or raw string,
/// any case). HTML spelling only — the attribute after a space or a quote,
/// no space around `=` — so Rust code (`let style = "…"`) and `data-…`
/// attributes are not taken for it.
fn inline_style_or_handler_re() -> Regex {
    Regex::new(r#"(?i)(?:^|[\s"'\\])(style|on[a-z]+)=\\?["']"#).unwrap()
}

/// A literal (not interpolated) accessible name or hint in Rust-built markup:
/// a letter (accented ones included) before any interpolation, after
/// optional symbols (`"← Back"`). Same HTML-spelling rule as above. Not
/// caught: a value that starts with an interpolation and goes on with
/// words (`"{n} volumes"`), and a literal passed as a `format!` argument
/// (`aria-label=\"{}\"`, "Close") — review those by eye.
fn literal_accessible_name_re() -> Regex {
    Regex::new(r#"(?i)(?:^|[\s"'\\])(aria-label|title|alt|placeholder)=\\?["'][^"'{\\]*?\p{L}"#).unwrap()
}

/// Story 19-1 (#698, retro v1.28.1 A2) — the CSP rule of
/// `no_inline_markup_in_templates`, for markup built in Rust: no inline
/// `style=` and no inline event handler, anywhere in production code.
#[test]
fn rust_markup_has_no_inline_style_or_handlers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let re = inline_style_or_handler_re();
    let mut violations = Vec::new();
    for (path, code) in production_rust_sources(&root) {
        for (n, line) in code.lines().enumerate() {
            if let Some(m) = re.find(line) {
                violations.push(format!("  {path}:{}: `{}`", n + 1, m.as_str()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "CSP-blocking inline style / handler in Rust-built markup (use a class, \
         or a `data-action` handled by a JS module):\n{}",
        violations.join("\n")
    );
}

/// Story 19-1 (#698) — accessible names and hints built in Rust go through
/// `t!()` in the request locale: a literal `aria-label`, `title`, `alt` or
/// `placeholder` value fails, except the counted sites of
/// `ALLOWED_LITERAL_NAMES_RUST_SITES`.
#[test]
fn rust_markup_accessible_names_are_localized() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let re = literal_accessible_name_re();
    let mut violations = Vec::new();
    let mut seen: std::collections::BTreeMap<String, usize> = Default::default();
    for (path, code) in production_rust_sources(&root) {
        let n = re.find_iter(&code).count();
        if n > 0 {
            seen.insert(path, n);
        }
    }
    for (path, n) in &seen {
        match ALLOWED_LITERAL_NAMES_RUST_SITES.iter().find(|(p, _)| p == path) {
            Some((_, expected)) if expected == n => {}
            Some((_, expected)) => violations.push(format!("  {path}: {n} literal name(s), expected {expected}")),
            None => violations.push(format!("  {path}: {n} literal name(s) — use t!() in the request locale")),
        }
    }
    for (path, _) in ALLOWED_LITERAL_NAMES_RUST_SITES {
        if !seen.contains_key(*path) {
            violations.push(format!("  {path}: allowlisted, none found — remove the stale entry"));
        }
    }
    assert!(
        violations.is_empty(),
        "Literal accessible names in Rust-built markup (#698):\n{}",
        violations.join("\n")
    );
}

#[test]
fn production_code_stops_at_the_test_module_only() {
    let raw = "fn a() {}\n#[cfg(test)]\nconst X: &str = \"aria-label=\\\"Kept\";\n// style=\"x\"\n#[cfg(test)]\n\nmod tests {\n    // aria-label=\"Gone\"\n}\n";
    let code = production_code(raw);
    assert!(code.contains("Kept"), "a #[cfg(test)] item does not end production code");
    assert!(!code.contains("style="), "line comments are blanked");
    assert!(!code.contains("Gone"), "the test module is left out");
    assert_eq!(production_code("#![cfg(test)]\nfn f() {}\n"), "");
    // An out-of-line test module declared at the top does not hide the rest.
    let decl = production_code("#[cfg(test)]\nmod foo_tests;\nfn prod() { \"aria-label=\\\"X\\\"\" }\n");
    assert!(decl.contains("aria-label"), "{decl}");
    assert!(!decl.contains("foo_tests"));
    // Production code after an inline test module is kept; an attribute
    // between `#[cfg(test)]` and `mod` does not hide the module.
    let after = production_code(
        "#[cfg(test)]\n#[allow(dead_code)]\nmod t {\n    fn f() { \"Hidden\" }\n}\nfn prod() { \"Visible\" }\n",
    );
    assert!(after.contains("Visible") && !after.contains("Hidden"), "{after}");
    assert_eq!(after.lines().count(), 6, "line numbers are preserved");
}

#[test]
fn rust_markup_patterns_match_markup_not_code() {
    let names = literal_accessible_name_re();
    assert!(names.is_match(r#"<nav aria-label="Pagination">"#));
    assert!(names.is_match(r#"<nav aria-label=\"Pagination\">"#));
    assert!(!names.is_match(r#"<nav aria-label="{label}">"#));
    assert!(!names.is_match(r#"let title = "Foo";"#));
    assert!(!names.is_match(r#"<div data-title="Foo">"#));
    assert!(names.is_match(r#"<img alt="Échec">"#));
    assert!(names.is_match(r#"<button ARIA-LABEL="Close">"#));
    assert!(names.is_match(r#"<a title="← Back">"#));
    assert!(!names.is_match(r#"<a title="{back}">"#));
    let inline = inline_style_or_handler_re();
    assert!(inline.is_match(r#"<div style="color:red">"#));
    assert!(inline.is_match(r#"<button onclick=\"x()\">"#));
    assert!(!inline.is_match(r#"<button data-action="dismiss">"#));
    assert!(!inline.is_match("let style = Style::new();"));
    assert!(!inline.is_match(r#"let one = "x";"#));
    assert!(inline.is_match(r#"<button onClick="x()">"#));
    assert!(inline.is_match(r#"<div STYLE='x'>"#));
    assert!(!inline.is_match(r#"<div data-onload="x">"#));
}

/// Story 21-4 (#761, D7) — `format!`-built markup whose text node holds a
/// literal word next to an interpolation, left on purpose: `(file, excerpt
/// of the format string)`, each with a comment saying why. A stale entry
/// (no hit any more) fails the check.
const ALLOWED_FORMAT_TEXT_SITES: &[(&str, &str)] = &[
    // The media-type question after an irregular scan: "UPC" names the
    // code type, written the same in the four locales (as "ISBN"); the
    // question itself is `scan.select_media_type`.
    ("src/routes/catalog.rs", "UPC {escaped_code} — {select_label}"),
    // The title card fragment's ISBN line mirrors `title_detail.html`
    // ("ISBN: {{ isbn }}"): the code type's name, the same in the four
    // locales.
    ("src/routes/titles.rs", "ISBN: {}"),
];

/// The formatting macros whose first string literal is a format string.
const FORMAT_MACROS: &[&str] = &["format!(", "write!(", "writeln!(", "format_args!("];

/// The first string literal after `from` in `code` — a raw (`r"…"`,
/// `r#"…"#`) or a plain one, its source text without the quotes —, with
/// whether it is raw. For `write!(out, "…")` the writer comes
/// first; a writer expression holding a string literal is not expected.
fn first_string_literal(code: &str, from: usize) -> Option<(&str, bool)> {
    let bytes = code.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        let c = bytes[i];
        let ident_before = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if c == b'r' && !ident_before && matches!(bytes.get(i + 1), Some(b'"') | Some(b'#')) {
            let mut j = i + 1;
            let mut hashes = 0;
            while bytes.get(j) == Some(&b'#') {
                hashes += 1;
                j += 1;
            }
            if bytes.get(j) != Some(&b'"') {
                i += 1;
                continue;
            }
            let close = format!("\"{}", "#".repeat(hashes));
            let start = j + 1;
            let end = start + code[start..].find(&close)?;
            return Some((&code[start..end], true));
        }
        if c == b'"' {
            let start = i + 1;
            let mut k = start;
            while k < bytes.len() {
                match bytes[k] {
                    b'\\' => k += 2,
                    b'"' => return Some((&code[start..k], false)),
                    _ => k += 1,
                }
            }
            return None;
        }
        if c == b')' || c == b';' {
            return None;
        }
        i += 1;
    }
    None
}

/// The text nodes of a format string that hold a literal word next to an
/// interpolation (story 21-4, #761). Positive shape (Rule #20): the string
/// holds markup (a `<` opening a tag), a text node is what follows a `>` up
/// to the next `<` (or the end), and it is a hit when it holds both an
/// interpolation (`{…}`, not `{{`) and a word of two letters or more.
/// Escapes, line continuations and character references (`&nbsp;`) are
/// not words; codes, numbers and punctuation (`L{n}`, `—`, `·`) neither.
/// Returned: each hit node, the interpolations shown as `{…}`.
fn format_text_node_hits(literal: &str, raw: bool) -> Vec<String> {
    let mut s = literal.to_string();
    if !raw {
        s = Regex::new(r"\\\n\s*").unwrap().replace_all(&s, "").into_owned();
        s = Regex::new(r#"\\(?:u\{[0-9a-fA-F]+\}|[nrt0"'\\])"#).unwrap().replace_all(&s, " ").into_owned();
    }
    let s = s.replace("{{", "").replace("}}", "");
    let s = Regex::new(r"\{[^{}]*\}").unwrap().replace_all(&s, "\u{1}");
    let s = Regex::new(r"&(?:#[0-9]+|#[xX][0-9a-fA-F]+|[a-zA-Z]+);").unwrap().replace_all(&s, " ");
    if !Regex::new(r"<[a-zA-Z/!]").unwrap().is_match(&s) {
        return Vec::new();
    }
    let word = Regex::new(r"\p{L}{2,}").unwrap();
    let mut hits = Vec::new();
    // The text before the first tag is a text node too (`"{n} vol</span>"`),
    // then every text after a `>`.
    let lead = &s[..s.find('<').unwrap_or(s.len())];
    let after_tags = s.match_indices('>').map(|(at, _)| {
        let rest = &s[at + 1..];
        &rest[..rest.find('<').unwrap_or(rest.len())]
    });
    for node in std::iter::once(lead).chain(after_tags) {
        if node.contains('\u{1}') && word.is_match(node) {
            hits.push(node.trim().replace('\u{1}', "{…}"));
        }
    }
    hits
}

/// Every hit of `format_text_node_hits` in one file's production code:
/// `(line of the macro, format string source, text node)`.
fn format_text_hits_in(code: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    for mac in FORMAT_MACROS {
        for (at, _) in code.match_indices(mac) {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue; // `eprintln_format!(`, `my_write!(` …
            }
            let Some((lit, raw)) = first_string_literal(code, at + mac.len()) else { continue };
            let line = code[..at].matches('\n').count() + 1;
            for node in format_text_node_hits(lit, raw) {
                out.push((line, lit.to_string(), node));
            }
        }
    }
    out.sort();
    out
}

/// The verdict on the hits of every file against an allowlist: a hit no
/// entry covers is a violation, an entry no hit uses is stale.
fn format_text_violations(
    hits: &[(String, usize, String, String)],
    allowlist: &[(&str, &str)],
) -> Vec<String> {
    // An entry covers one text node, not the whole literal: its excerpt,
    // interpolations written `{…}`, is the node the check reports.
    let as_node = |ex: &str| Regex::new(r"\{[^{}]*\}").unwrap().replace_all(ex, "{…}").into_owned();
    let covers = |p: &str, ex: &str, path: &str, node: &str| p == path && as_node(ex) == node;
    let mut violations = Vec::new();
    for (path, line, _, node) in hits {
        if !allowlist.iter().any(|(p, ex)| covers(p, ex, path, node)) {
            violations.push(format!("  {path}:{line}: text node `{node}`"));
        }
    }
    for (p, ex) in allowlist {
        if !hits.iter().any(|(path, _, _, node)| covers(p, ex, path, node)) {
            violations.push(format!("  {p}: allowlisted `{ex}`, none found — remove the stale entry"));
        }
    }
    violations
}

/// Story 21-4 (#761, D7) — visible text built in Rust with `format!` goes
/// through `t!()` in the request locale: a literal word next to an
/// interpolation in an HTML text node fails (`<span>{n} vol</span>`),
/// except the sites of `ALLOWED_FORMAT_TEXT_SITES`. Not caught: a text node
/// with words and no interpolation, and a literal passed as an argument —
/// review those by eye.
#[test]
fn rust_markup_text_is_localized() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut hits = Vec::new();
    for (path, code) in production_rust_sources(&root) {
        for (line, lit, node) in format_text_hits_in(&code) {
            hits.push((path.clone(), line, lit, node));
        }
    }
    let violations = format_text_violations(&hits, ALLOWED_FORMAT_TEXT_SITES);
    assert!(
        violations.is_empty(),
        "Literal words next to an interpolation in Rust-built markup (#761) — \
         build the text with t!() in the request locale:\n{}",
        violations.join("\n")
    );
}

#[test]
fn format_text_check_refuses_literal_words_and_accepts_translated_text() {
    let lead = format_text_hits_in(r#"fn f(n: u64) -> String { format!("{n} vol</span>") }"#);
    assert_eq!(lead.len(), 1, "the text before the first tag is read: {lead:?}");
    let planted = r#"fn f(n: u64) -> String { format!("<span>{n} vol</span>") }"#;
    let hits = format_text_hits_in(planted);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].2, "{…} vol");
    let translated = r#"fn f(loc: &str) -> String { format!("<span>{}</span>", t!("location.tree.volume_count_other", locale = loc)) }"#;
    assert!(format_text_hits_in(translated).is_empty());
    // Raw strings and `write!` are read too.
    let raw = "fn f() { write!(out, r#\"<td class=\"x\">Total: {n}</td>\"#).ok(); }";
    assert_eq!(format_text_hits_in(raw).len(), 1);
    // Not words: codes, numbers, punctuation, character references, escapes.
    for neutral in [
        r#"format!("<code>L{n:04}</code>")"#,
        r#"format!("<span>{a} — {b} · {c}</span>")"#,
        r#"format!("<span>({kind})</span>")"#,
        r#"format!("<span>{n}&nbsp;%</span>")"#,
        r#"format!("<p>\n{x}\n</p>")"#,
        r#"format!("<span>{n}x{m}</span>")"#,
    ] {
        assert!(format_text_hits_in(neutral).is_empty(), "{neutral}");
    }
    // Attribute values and strings without markup are not text nodes.
    assert!(format_text_hits_in("format!(r#\"<div class=\"{cls} hidden\">\"#)").is_empty());
    assert!(format_text_hits_in(r#"format!("<div class=\"{cls} hidden\">")"#).is_empty());
    assert!(format_text_hits_in(r#"format!("{n} volumes")"#).is_empty());
    assert!(format_text_hits_in(r#"format!("{a} > {b} items")"#).is_empty());
    // A word without interpolation, or an interpolation alone, passes.
    assert!(format_text_hits_in(r#"format!("<span>{label}</span><b>Total</b>")"#).is_empty());
    // A multi-line literal reports the line of its macro.
    let multi = "fn f() {}\nfn g() {\n    format!(\n        \"<p>{n} items</p>\"\n    )\n}\n";
    assert_eq!(format_text_hits_in(multi)[0].0, 3);
}

#[test]
fn format_text_allowlist_covers_listed_sites_and_flags_stale_entries() {
    let hits = vec![(
        "src/routes/x.rs".to_string(),
        12,
        "<span>{n} vol</span>".to_string(),
        "{…} vol".to_string(),
    )];
    assert_eq!(format_text_violations(&hits, &[]).len(), 1, "an unlisted hit fails");
    assert!(format_text_violations(&hits, &[("src/routes/x.rs", "{n} vol")]).is_empty());
    let other_file = format_text_violations(&hits, &[("src/routes/y.rs", "{n} vol")]);
    assert_eq!(other_file.len(), 2, "wrong file: the hit fails and the entry is stale: {other_file:?}");
    assert_eq!(format_text_violations(&[], &[("src/routes/x.rs", "{n} vol")]).len(), 1);
    // An entry covers its node only: another node of the same literal fails.
    let two = vec![
        hits[0].clone(),
        ("src/routes/x.rs".to_string(), 12, "<span>{n} vol</span>".to_string(), "{…} boutons".to_string()),
    ];
    assert_eq!(format_text_violations(&two, &[("src/routes/x.rs", "{n} vol")]).len(), 1);
}

#[test]
fn hx_confirm_matches_allowlist() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let templates = root.join("templates");
    assert!(
        templates.is_dir(),
        "templates directory not found at {}",
        templates.display()
    );

    let re = Regex::new(r#"\bhx-confirm\s*=\s*""#).unwrap();

    // Grouped count of `hx-confirm=` occurrences per path (relative to
    // repo root, using forward slashes so the allowlist entries match
    // verbatim on Linux and on Windows).
    let mut counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    visit(&templates, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let content = strip_html_comments(&raw);
        let n = re.find_iter(&content).count();
        if n == 0 {
            return;
        }
        let rel = path.strip_prefix(&root).unwrap_or(path);
        let rel_str = rel
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        counts.insert(rel_str, n);
    });

    let mut violations: Vec<String> = Vec::new();

    // (a) new file with hx-confirm=, OR (b) allowlisted file's count differs.
    for (path, actual) in &counts {
        match ALLOWED_HX_CONFIRM_SITES.iter().find(|(p, _)| *p == path) {
            Some((_, expected)) => {
                if expected != actual {
                    violations.push(format!(
                        "  {}: {} hx-confirm= attribute(s), expected {}",
                        path, actual, expected
                    ));
                }
            }
            None => {
                violations.push(format!(
                    "  {}: {} hx-confirm= attribute(s) — file not in allowlist",
                    path, actual
                ));
            }
        }
    }

    // (c) stale allowlist entry — allowlisted file no longer exists or now
    // has zero occurrences.
    for (path, expected) in ALLOWED_HX_CONFIRM_SITES {
        let present = counts.contains_key(*path);
        let on_disk = root.join(path).is_file();
        if !on_disk {
            violations.push(format!(
                "  {}: allowlisted file missing from disk — remove the stale entry",
                path
            ));
        } else if !present && *expected > 0 {
            violations.push(format!(
                "  {}: expected {} hx-confirm= attribute(s), found 0 — remove the stale entry",
                path, expected
            ));
        }
    }

    if !violations.is_empty() {
        let header = "hx-confirm= audit failed (Story 7.5):\n\
                      A count change in a grandfathered file means either a new destructive \
                      button was added (use the UX-DR8 Modal component — Epic 9 — not \
                      `hx-confirm=`), or an Epic-9 migration removed one; in either case \
                      update `ALLOWED_HX_CONFIRM_SITES` in the same PR.\n";
        let report = format!("{}{}", header, violations.join("\n"));
        panic!("{report}");
    }
}

#[test]
fn hx_confirm_in_rust_strings_matches_allowlist() {
    // Issue #138: extend the `hx-confirm=` audit to Rust-emitted markup.
    // `templates_audit::hx_confirm_matches_allowlist` only walks `templates/`;
    // Rust `format!()` strings producing `hx-confirm=` previously slipped
    // through. Fail-closed contract: every Rust-emitted `hx-confirm=` MUST
    // appear in `ALLOWED_HX_CONFIRM_RUST_SITES` with an exact count.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src = root.join("src");
    assert!(
        src.is_dir(),
        "src directory not found at {}",
        src.display()
    );

    // Require the attribute value to start with a letter or whitespace —
    // a real `hx-confirm="Delete…"` qualifies, but a test assertion like
    // `html.contains("hx-confirm=")` (where the next char after the opening
    // `"` is `)`) does not. The optional backslash supports both Rust
    // string literals (`hx-confirm=\"…\"`) and raw strings (`hx-confirm="…"`).
    let re = Regex::new(r#"\bhx-confirm\s*=\s*\\?"[A-Za-z ]"#).unwrap();

    let mut counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    visit(&src, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            return;
        }
        // Skip the audit itself — its source contains the literal
        // `\bhx-confirm` in the regex pattern.
        if path.file_name().and_then(|s| s.to_str()) == Some("templates_audit.rs") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let n = re.find_iter(&raw).count();
        if n == 0 {
            return;
        }
        let rel = path.strip_prefix(&root).unwrap_or(path);
        let rel_str = rel
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        counts.insert(rel_str, n);
    });

    let mut violations: Vec<String> = Vec::new();

    for (path, actual) in &counts {
        match ALLOWED_HX_CONFIRM_RUST_SITES.iter().find(|(p, _)| *p == path) {
            Some((_, expected)) => {
                if expected != actual {
                    violations.push(format!(
                        "  {}: {} hx-confirm= literal(s), expected {}",
                        path, actual, expected
                    ));
                }
            }
            None => {
                violations.push(format!(
                    "  {}: {} hx-confirm= literal(s) — file not in allowlist",
                    path, actual
                ));
            }
        }
    }

    for (path, expected) in ALLOWED_HX_CONFIRM_RUST_SITES {
        let present = counts.contains_key(*path);
        let on_disk = root.join(path).is_file();
        if !on_disk {
            violations.push(format!(
                "  {}: allowlisted file missing from disk — remove the stale entry",
                path
            ));
        } else if !present && *expected > 0 {
            violations.push(format!(
                "  {}: expected {} hx-confirm= literal(s), found 0 — remove the stale entry",
                path, expected
            ));
        }
    }

    if !violations.is_empty() {
        let header = "hx-confirm= Rust-emitted audit failed (Issue #138):\n\
                      A new Rust `format!()` string containing `hx-confirm=` was added \
                      (use the UX-DR8 Modal component — Epic 9 — not `hx-confirm=`), \
                      or a migration removed one; in either case update \
                      `ALLOWED_HX_CONFIRM_RUST_SITES` in the same PR.\n";
        let report = format!("{}{}", header, violations.join("\n"));
        panic!("{report}");
    }
}

/// CR #354 — every full-page handler in `src/routes/` must build the 20 shared
/// base fields (lang, role, csrf_token, nav_*, current_url, …) via
/// `crate::utils::base_context()`, never inline. The tell of an inline builder
/// is a template-struct literal assigning `nav_logout: rust_i18n::t!(...)`
/// directly (story 14-1 moved the entry labels into `nav_groups`, so the
/// tell moved from `nav_catalog` to `nav_logout`). After the migration that
/// pattern lives ONLY in `base_context()` itself (`src/utils.rs`, outside
/// this walk), so any match under `src/routes/` is a regression — a new page handler hand-rolling the shared fields.
#[test]
fn routes_build_base_context_via_helper() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let routes = root.join("src").join("routes");
    assert!(
        routes.is_dir(),
        "src/routes directory not found at {}",
        routes.display()
    );

    let mut offenders: Vec<String> = Vec::new();
    visit(&routes, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let n = raw.matches("nav_logout: rust_i18n::t!").count();
        if n == 0 {
            return;
        }
        let rel = path.strip_prefix(&root).unwrap_or(path);
        offenders.push(format!(
            "  {}: {} inline base-field builder(s)",
            rel.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
            n
        ));
    });

    if !offenders.is_empty() {
        panic!(
            "CR #354 — inline base-context builder(s) found under src/routes/.\n\
             A full-page handler is hand-rolling the 20 shared fields instead of \
             calling crate::utils::base_context(). Build them via base_context() \
             and spread `base.*` into the template struct.\n{}",
            offenders.join("\n")
        );
    }
}

// ─── Story 8-2 — CSRF audit guards ─────────────────────────────────
//
// Two gates, one per audit target:
//   - `forms_include_csrf_token`: every `<form method="POST">` in
//     `templates/` must have `<input … name="_csrf_token" …>` as one of
//     its first inputs.
//   - `csrf_exempt_routes_frozen`: the only `CSRF_EXEMPT_ROUTES` entry
//     is `("POST", "/login")`. Adding a new exempt route requires a
//     visible edit to this constant — the PR cannot sneak past review.

#[test]
fn forms_include_csrf_token() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let templates = root.join("templates");

    // Match the opening <form> tag together with the text following it so
    // we can inspect the first few inputs inline. `(?s)` enables dot-matches-newline.
    // Accept `method="POST"`, `method='POST'`, or unquoted `method=POST`.
    // Strict bare-word form `method=post\b` avoids matching `method=post-junk`.
    let form_open = Regex::new(
        r#"(?is)<form\b[^>]*\bmethod\s*=\s*(?:["']post["']|post\b)[^>]*>"#,
    )
    .unwrap();
    // Must match BOTH `name="_csrf_token"` AND a `value="{{ csrf_token …"`
    // binding. Without the value check, a template regression that ships
    // `<input name="_csrf_token" value="">` or a hardcoded literal would
    // pass the audit while leaving every POST 403'd at runtime.
    //
    // Accepts either attribute order (`name` before `value` or vice
    // versa) and either `{{` or `{{-` (whitespace-control) template
    // delimiters.
    let csrf_token_input = Regex::new(
        r#"(?is)<input\b(?:[^>]*\bname\s*=\s*["']_csrf_token["'][^>]*\bvalue\s*=\s*["']\{\{-?\s*(?:base\.)?csrf_token\b|[^>]*\bvalue\s*=\s*["']\{\{-?\s*(?:base\.)?csrf_token\b[^>]*\bname\s*=\s*["']_csrf_token["'])"#,
    )
    .unwrap();
    let any_input = Regex::new(r#"(?is)<input\b"#).unwrap();
    let form_close = Regex::new(r#"(?is)</form>"#).unwrap();

    let mut violations: Vec<String> = Vec::new();
    visit(&templates, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let content = strip_html_comments(&raw);

        for open in form_open.find_iter(&content) {
            let after = &content[open.end()..];
            // Form body = everything up to the closing </form>. If no
            // close tag is found, fall back to the whole tail — that
            // still exercises the CSRF-input presence check.
            let body_end = form_close
                .find(after)
                .map(|m| m.start())
                .unwrap_or(after.len());
            let body = &after[..body_end];

            let has_csrf = csrf_token_input.is_match(body);
            if !has_csrf {
                let line = 1 + content[..open.start()].matches('\n').count();
                let rel = path.strip_prefix(&root).unwrap_or(path);
                let rel_str = rel
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                violations.push(format!("  {}:{} — POST form without `_csrf_token` hidden input", rel_str, line));
                continue;
            }
            // #42 — strict first-child placement. The FIRST <input> after
            // <form method="POST"> must be _csrf_token. Anything else
            // (hidden version, plain text input, etc.) coming before
            // _csrf_token is a violation: a future refactor that moves
            // the token mid-form would silently relax the contract
            // otherwise. Inspect ONLY the first input we encounter.
            let Some(first_m) = any_input.find(body) else {
                // No input in this form. Pure-button POST form with
                // no body fields — already caught above as missing
                // CSRF, would not reach here.
                continue;
            };
            let abs_end = first_m.end();
            let tag_end_rel = body[abs_end..].find('>').unwrap_or(0);
            let first_attrs = &body[first_m.start()..abs_end + tag_end_rel];
            if !csrf_token_input.is_match(first_attrs) {
                let line = 1 + content[..open.start()].matches('\n').count();
                let rel = path.strip_prefix(&root).unwrap_or(path);
                let rel_str = rel
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                violations.push(format!(
                    "  {}:{} — first <input> in this POST form is NOT `_csrf_token` (strict first-child rule, #42)",
                    rel_str, line
                ));
            }
        }
    });

    if !violations.is_empty() {
        let header = "CSRF form-input audit failed (Story 8-2):\n\
                      Every `<form method=\"POST\">` in templates/ must include \
                      `<input type=\"hidden\" name=\"_csrf_token\" value=\"{{ csrf_token|e }}\">` \
                      as one of its first children. Without it, the global CSRF \
                      middleware rejects the submission with 403.\n";
        let report = format!("{}{}", header, violations.join("\n"));
        panic!("{report}");
    }
}

/// #48 — companion to `forms_include_csrf_token`: scans `src/**/*.rs`
/// for `<form method="POST">` HTML literals emitted from Rust code
/// (`format!()`, `push_str()`, etc.) and panics if the same string
/// region does not also contain `name="_csrf_token"` nearby. The
/// runtime CSRF middleware would 403 a submission from such a form,
/// but without this audit the regression surfaces only at user
/// runtime — long after the offending change merged.
///
/// Skips `templates_audit.rs` itself (its own regex contains the
/// literal `<form method=…>` for documentation/audit purposes).
#[test]
fn rust_emitted_post_forms_include_csrf_token() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src = root.join("src");
    assert!(
        src.is_dir(),
        "src directory not found at {}",
        src.display()
    );

    // Match `<form` followed by attrs containing `method="POST"` in
    // any quoting style (Rust escaped `\"POST\"`, raw `"POST"`, single
    // quotes). Case-insensitive.
    let form_post = Regex::new(
        r#"(?is)<form\b[^>]*\bmethod\s*=\s*\\?["']post\\?["'][^>]*>"#,
    )
    .unwrap();
    // Window — give the form ~1500 bytes to declare its CSRF hidden
    // input. Real Rust-emitted forms are short (locations.rs:301 is
    // ~800 bytes), so 1500 is a comfortable margin without crossing
    // into unrelated literal regions.
    let csrf_input = Regex::new(
        r#"(?is)\bname\s*=\s*\\?["']_csrf_token\\?["']"#,
    )
    .unwrap();

    let mut violations: Vec<String> = Vec::new();
    visit(&src, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            return;
        }
        // Skip the audit module itself — its source contains a
        // documentation reference to `<form method="POST">`.
        if path.file_name().and_then(|s| s.to_str()) == Some("templates_audit.rs") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        for m in form_post.find_iter(&raw) {
            // Skip matches that live in a Rust line comment (`//`).
            // Doc comments (`///`, `//!`) frequently reference the
            // `<form method="POST">` shape in module-level docs and
            // would otherwise produce false positives.
            let line_start = raw[..m.start()].rfind('\n').map(|p| p + 1).unwrap_or(0);
            let line_prefix = &raw[line_start..m.start()];
            if line_prefix.trim_start().starts_with("//") {
                continue;
            }
            let window_end = (m.end() + 1500).min(raw.len());
            let window = &raw[m.start()..window_end];
            if csrf_input.is_match(window) {
                continue;
            }
            let line = 1 + raw[..m.start()].matches('\n').count();
            let rel = path.strip_prefix(&root).unwrap_or(path);
            let rel_str = rel
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            violations.push(format!(
                "  {}:{} — Rust-emitted <form method=\"POST\"> without `name=\"_csrf_token\"` within the next 1500 bytes",
                rel_str, line
            ));
        }
    });

    if !violations.is_empty() {
        let header = "Rust-emitted CSRF form-input audit failed (#48):\n\
                      Every `<form method=\"POST\">` literal in src/**/*.rs must \
                      declare `<input type=\"hidden\" name=\"_csrf_token\" value=\"…\">` \
                      within the same string region. Without it, the global CSRF \
                      middleware rejects the submission with 403 at user runtime.\n";
        let report = format!("{}{}", header, violations.join("\n"));
        panic!("{report}");
    }
}

/// What a page template says about the feedback region (story 18-5).
#[derive(Debug, PartialEq)]
enum FeedbackRegionIssue {
    /// Extends the base layout, overrides `feedback_region`, declares none.
    None,
    /// Extends the base layout, declares its own, keeps the default too.
    Duplicate,
    /// Another layout, targets `#feedback-list`, declares none (#325).
    TargetWithoutSlot,
}

/// Story 18-5 (#526) — exactly one `#feedback-list` per page. Pages on
/// `layouts/base.html` get the layout's default region unless they place
/// their own and override `{% block feedback_region %}` with nothing;
/// pages on other layouts that target the region must declare it (#325).
fn feedback_region_issue(page: &str) -> Option<FeedbackRegionIssue> {
    // HTML and Askama comments both hide markup.
    let content = Regex::new(r"(?s)\{#.*?#\}")
        .unwrap()
        .replace_all(&strip_html_comments(page), " ")
        .into_owned();
    let declares = Regex::new(r#"(?is)\bid\s*=\s*["']feedback-list["']"#)
        .unwrap()
        .is_match(&content);
    let on_base = content.contains(r#"{% extends "layouts/base.html" %}"#);
    if on_base {
        let overrides = content.contains("{% block feedback_region %}");
        return match (declares, overrides) {
            (true, false) => Some(FeedbackRegionIssue::Duplicate),
            (false, true) => Some(FeedbackRegionIssue::None),
            _ => None,
        };
    }
    let targets = Regex::new(r#"(?is)hx-target\s*=\s*["']#feedback-list["']"#)
        .unwrap()
        .is_match(&content);
    (targets && !declares).then_some(FeedbackRegionIssue::TargetWithoutSlot)
}

/// Story 18-5 (#526, extends #325) — every page has exactly one
/// `#feedback-list`: every `AppError` and the CSRF rejection retarget
/// there, so a page without one turns every failed HTMX action silent,
/// and a page with two has a duplicate id.
#[test]
fn every_base_page_has_one_feedback_region() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let base = fs::read_to_string(root.join("templates/layouts/base.html")).unwrap();
    let base = strip_html_comments(&base);
    assert!(
        base.contains("{% block feedback_region %}") && base.contains(r#"id="feedback-list""#),
        "layouts/base.html must hold the default feedback region"
    );

    let mut violations: Vec<String> = Vec::new();
    visit(&root.join("templates").join("pages"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        if let Some(issue) = feedback_region_issue(&raw) {
            let rel = path.strip_prefix(&root).unwrap_or(path);
            violations.push(format!("  {} — {issue:?}", rel.display()));
        }
    });
    assert!(
        violations.is_empty(),
        "feedback region audit failed (#526 / #325): a page on the base layout \
         either keeps the layout's region or overrides `{{% block feedback_region %}}` \
         and declares its own `<div id=\"feedback-list\">`; a page on another \
         layout that targets #feedback-list declares it.\n{}",
        violations.join("\n")
    );
}

#[test]
fn feedback_region_issue_reads_the_four_shapes() {
    let base = "{% extends \"layouts/base.html\" %}\n";
    let slot = r#"<div id="feedback-list"></div>"#;
    let block = "{% block feedback_region %}{% endblock %}";
    assert_eq!(feedback_region_issue(&format!("{base}<p>x</p>")), None);
    assert_eq!(feedback_region_issue(&format!("{base}{block}{slot}")), None);
    assert_eq!(
        feedback_region_issue(&format!("{base}{block}<p>x</p>")),
        Some(FeedbackRegionIssue::None)
    );
    assert_eq!(
        feedback_region_issue(&format!("{base}{slot}")),
        Some(FeedbackRegionIssue::Duplicate)
    );
    // A commented-out slot does not count.
    assert_eq!(
        feedback_region_issue(&format!("{base}{block}{{# {slot} #}}")),
        Some(FeedbackRegionIssue::None)
    );
    let other = r##"<button hx-target="#feedback-list">"##;
    assert_eq!(
        feedback_region_issue(other),
        Some(FeedbackRegionIssue::TargetWithoutSlot)
    );
    assert_eq!(feedback_region_issue(&format!("{other}{slot}")), None);
}

// ─── Fix #24 (v1.7.9) — strip_html_comments + SVG masking ─────────

#[test]
fn strip_html_comments_replaces_closed_blocks_with_whitespace() {
    let input = "a<!-- skip -->b\n<!-- also -->c";
    let out = strip_html_comments(input);
    // Each comment span becomes spaces (newlines preserved). Live chars
    // outside the comments survive verbatim.
    assert!(out.starts_with('a'));
    assert!(out.contains('b'));
    assert!(out.ends_with('c'));
    assert!(
        !out.contains("skip") && !out.contains("also"),
        "comment bodies must be masked"
    );
}

#[test]
fn strip_html_comments_preserves_line_count() {
    let input = "line1\n<!--\n still in comment\n-->line4";
    let out = strip_html_comments(input);
    // Output must carry the same 4 line breaks as the input so error
    // reports point at the right source line.
    assert_eq!(input.matches('\n').count(), out.matches('\n').count());
}

#[test]
fn strip_html_comments_does_not_consume_rest_on_unterminated_open() {
    // Regression for fix #24 sub-item 1: pre-fix this input would have
    // had the trailing `<script>` swallowed into whitespace because the
    // comment loop walked to end-of-file looking for `-->` and then
    // erased the whole tail.
    let input = "<!-- bad comment\n<script>alert(1)</script>";
    let out = strip_html_comments(input);
    assert!(
        out.contains("<script>"),
        "unterminated comment must NOT consume the rest of the file: {out:?}"
    );
}

#[test]
fn strip_html_comments_preserves_utf8_outside_comments() {
    // Regression for fix #24 sub-item 2: pre-fix the byte-by-byte
    // `as char` cast turned `é` (UTF-8 0xC3 0xA9) into `Ã©`. The new
    // implementation slices the source `&str` so the snippet stays
    // readable in the failure report.
    let input = "déjà <!-- skip --> vu";
    let out = strip_html_comments(input);
    assert!(out.starts_with("déjà"));
    assert!(out.ends_with(" vu"));
}

#[test]
fn strip_svg_inner_blocks_masks_inline_style_inside_svg() {
    let input = "<svg viewBox=\"0 0 1 1\"><style>g { fill: red }</style></svg>";
    let out = strip_svg_inner_blocks(input);
    // The opening tag survives (so its attributes still scan) but the
    // inner `<style>` is whitespace-erased, so the bare-`<style>` check
    // above won't false-positive on this fragment.
    assert!(out.starts_with("<svg viewBox=\"0 0 1 1\">"));
    assert!(out.ends_with("</svg>"));
    assert!(!out.contains("<style>"));
}

#[test]
fn strip_svg_inner_blocks_passes_through_when_no_svg() {
    let input = "<div>plain</div>";
    assert_eq!(strip_svg_inner_blocks(input), input);
}

/// Issue #345 (v1.7.11) — `bg-red-500` (Tailwind oklch `#fb2c36`) on
/// `text-white` is 3.8:1, below the WCAG 2.2 AA 4.5:1 threshold for normal
/// text. The trash count badge in `templates/components/admin_tabs.html`
/// hit this in `accessibility-full.spec.ts` whenever a prior spec
/// soft-deleted an entity so the badge rendered. Switching to `bg-red-700`
/// (#b91c1c, 6.61:1) is the canonical fix.
///
/// This audit pins the combination class-wide: any template that pairs
/// `bg-red-500` with `text-white` on the same element fails the test.
/// The combination is intrinsically inaccessible — there is no DB or
/// runtime state in which it becomes acceptable, so a static audit is the
/// right enforcement level.
#[test]
fn templates_forbid_bg_red_500_with_text_white() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tpl_dir = root.join("templates");
    // Match a class= attribute (single or double quoted) whose value
    // contains BOTH bg-red-500 and text-white in any order.
    let combo_re = Regex::new(
        r#"(?is)class\s*=\s*(?:"[^"]*\bbg-red-500\b[^"]*\btext-white\b[^"]*"|"[^"]*\btext-white\b[^"]*\bbg-red-500\b[^"]*"|'[^']*\bbg-red-500\b[^']*\btext-white\b[^']*'|'[^']*\btext-white\b[^']*\bbg-red-500\b[^']*')"#,
    )
    .unwrap();

    let mut violations: Vec<String> = Vec::new();
    visit(&tpl_dir, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let content = strip_html_comments(&raw);
        for m in combo_re.find_iter(&content) {
            let rel = path.strip_prefix(&root).unwrap_or(path);
            let rel_str = rel
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            let snippet: String = m.as_str().chars().take(120).collect();
            violations.push(format!("  {rel_str} — {snippet}"));
        }
    });

    if !violations.is_empty() {
        let header = "WCAG AA contrast audit failed (#345):\n\
                      `bg-red-500` paired with `text-white` is 3.8:1, below \
                      the WCAG 2.2 AA 4.5:1 threshold for normal text.\n\
                      Use `bg-red-700` (6.61:1) or darker for badge backgrounds \
                      with white text.\n";
        let report = format!("{}{}", header, violations.join("\n"));
        panic!("{report}");
    }
}

/// Issue #424 — `text-stone-400` must not apply in LIGHT mode.
///
/// The failure this pins was latent for two months: `accessibility-full.spec.ts`
/// only catches it when the E2E database already holds titles and locations,
/// because both offending elements render conditionally on non-empty data. CI
/// stayed green purely because that spec sorts first alphabetically and ran
/// before any journey spec seeded anything — meaning a worker-scheduling change
/// could have turned CI red with no code change at all.
///
/// A static audit does not depend on scheduling, on seed data, or on which
/// page a browser happened to visit, which is why it belongs here rather than
/// resting on the axe spec alone. The two enforcement levels are
/// complementary: axe catches computed contrast on rendered pages, this catches
/// the class before it ships.
///
/// Scope: a `text-stone-400` token that is NOT prefixed by `dark:`. The
/// `dark:text-stone-400` form is the correct half of the house convention and
/// is deliberately untouched — it is 6.93:1 on the dark background.
#[test]
fn light_mode_forbids_text_stone_400() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // A `text-stone-400` token not immediately preceded by `dark:`. Rust's
    // `regex` has no look-behind, so the preceding character is captured and
    // the `dark:` case is filtered out by inspecting the match instead.
    let re = Regex::new(r"(?:^|[\s\x22'>])text-stone-400\b").unwrap();

    let mut found: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for sub in ["templates", "src", "static/js"] {
        let dir = root.join(sub);
        if !dir.exists() {
            continue;
        }
        visit(&dir, &mut |path| {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !matches!(ext, "html" | "rs" | "js") {
                return;
            }
            // This audit file names the class in its own documentation.
            let rel_str = path
                .strip_prefix(&root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            if rel_str == "src/templates_audit.rs" {
                return;
            }
            let raw = match fs::read_to_string(path) {
                Ok(s) => s,
                Err(_) => return,
            };
            let content = if ext == "html" {
                strip_html_comments(&raw)
            } else {
                raw
            };
            let n = re.find_iter(&content).count();
            if n > 0 {
                *found.entry(rel_str).or_insert(0) += n;
            }
        });
    }

    let allowed: std::collections::BTreeMap<&str, usize> = ALLOWED_LIGHT_STONE_400_SITES.iter().copied().collect();
    let mut violations: Vec<String> = Vec::new();

    for (file, count) in &found {
        match allowed.get(file.as_str()) {
            None => violations.push(format!(
                "  {file}: {count} light-mode `text-stone-400` occurrence(s) — file not in allowlist"
            )),
            Some(&expected) if expected != *count => violations.push(format!(
                "  {file}: {count} occurrence(s), allowlist expects {expected}"
            )),
            Some(_) => {}
        }
    }
    // A stale allowlist entry is a violation too: it would silently absorb a
    // future regression in a file that no longer needs the exemption.
    for (file, expected) in &allowed {
        if !found.contains_key(*file) {
            violations.push(format!(
                "  {file}: allowlist expects {expected} occurrence(s), found none — remove the stale entry"
            ));
        }
    }

    if !violations.is_empty() {
        panic!(
            "WCAG AA contrast audit failed (#424):\n\
             `text-stone-400` is 2.41:1 on `bg-stone-50` and 2.31:1 on the \n\
             `bg-stone-100` hover shade, below the AA 4.5:1 threshold.\n\
             Use `text-stone-500 dark:text-stone-400` (4.59:1 / 6.93:1), or\n\
             `text-stone-600 dark:text-stone-400` on rows that hover to\n\
             `bg-stone-100` (6.99:1).\n{}",
            violations.join("\n")
        );
    }
}

/// Issue #108 — the TitleCard `<article class="title-card">` block was
/// extracted into the single `templates/components/title_card.html` partial
/// (previously duplicated across 3 home.html loops + the Rust search-fragment
/// builder). This audit pins the single-source-of-truth: any re-duplication
/// of the `<article class="title-card"` markup into another template fails
/// the test, catching silent structural/i18n drift before it ships.
#[test]
fn exactly_one_title_card_article_site() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tpl_dir = root.join("templates");
    let needle = "<article class=\"title-card";

    let mut sites: Vec<String> = Vec::new();
    visit(&tpl_dir, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return,
        };
        let content = strip_html_comments(&raw);
        let count = content.matches(needle).count();
        if count > 0 {
            let rel = path.strip_prefix(&root).unwrap_or(path);
            let rel_str = rel
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            sites.push(format!("  {rel_str} — {count} occurrence(s)"));
        }
    });

    assert_eq!(
        sites.len(),
        1,
        "Expected exactly ONE template with `<article class=\"title-card\"` \
         (the shared components/title_card.html partial, issue #108). Found:\n{}",
        sites.join("\n")
    );
    assert!(
        sites[0].contains("components/title_card.html"),
        "The single `<article class=\"title-card\"` site must be the shared \
         partial, got:\n{}",
        sites.join("\n")
    );
}

#[test]
fn csrf_exempt_routes_frozen() {
    use crate::middleware::csrf::CSRF_EXEMPT_ROUTES;
    // Full-slice equality: any addition, removal, reorder, or edit of an
    // exempt entry fails the assertion. Len-only + index-0 checks let a
    // second entry sneak in with a one-line len update.
    let expected: &[(&str, &str)] = &[("POST", "/login")];
    assert_eq!(
        CSRF_EXEMPT_ROUTES, expected,
        "CSRF exempt-route allowlist changed — this is a review signal. \
         If adding a new exempt route is genuinely required, update this \
         expected list in the same PR and justify in the review description."
    );
}

/// Story 11-4 (#496) — the navigation `<header>` is `sticky … z-40`, and so
/// is the wide-screen sidebar (story 14-1, `components/sidebar.html`,
/// `lg:z-40`). Every `position: fixed` surface — full-viewport overlays
/// (modals, the connection-lost overlay), the toasts built in `static/js`,
/// and since story 14-2 the small-screen drawer and its scrim (the same
/// `<nav>` below `lg`, `fixed … z-50`) — must sit above it, so its class
/// list must carry `z-50`. Among `z-50` surfaces document order decides:
/// the drawer comes first in `<body>`, so the connection-lost overlay and
/// the toasts paint above it (pinned by the drawer E2E). Modals promoted with
/// `showModal()` reach the top layer anyway; this pins the declarative
/// `<dialog open>` fallback and every non-dialog surface.
///
/// Scope: `class="…"` attributes in `templates/`, and multi-token,
/// single-line string literals (`"…"`, `'…'`, `` `…` ``) in the first-party `static/js/*.js`
/// modules (vendored, minified and nested files excluded) whose
/// whitespace-separated tokens include the exact token `fixed`. Not seen:
/// one-token-per-argument `classList.add("fixed", …)`, responsive
/// `md:fixed`, CSS files and HTML built in Rust — keep new fixed surfaces
/// to a single class string. Only the literal `z-50` is accepted.
#[test]
fn fixed_surfaces_stack_above_sticky_nav() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let class_attr_re = Regex::new(r#"\bclass\s*=\s*"([^"]*)""#).unwrap();
    let js_string_re = Regex::new(r#""([^"\n]*)"|'([^'\n]*)'|`([^`\n]*)`"#).unwrap();

    let mut fixed_surfaces = 0usize;
    let mut js_fixed_surfaces = 0usize;
    let mut violations: Vec<String> = Vec::new();
    let mut check = |path: &Path, classes: &str| {
        let tokens: Vec<&str> = classes.split_whitespace().collect();
        if tokens.contains(&"fixed") {
            fixed_surfaces += 1;
            if path.extension().and_then(|e| e.to_str()) == Some("js") {
                js_fixed_surfaces += 1;
            }
            if !tokens.contains(&"z-50") {
                let rel = path.strip_prefix(&root).unwrap_or(path);
                violations.push(format!("  {} — \"{classes}\"", rel.display()));
            }
        }
    };

    visit(&root.join("templates"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        let content = strip_html_comments(&raw);
        for cap in class_attr_re.captures_iter(&content) {
            check(path, &cap[1]);
        }
    });

    let js_dir = root.join("static/js");
    let entries = fs::read_dir(&js_dir).expect("static/js must exist");
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.ends_with(".js") || name.ends_with(".min.js") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for cap in js_string_re.captures_iter(&content) {
            let literal = cap
                .get(1)
                .or_else(|| cap.get(2))
                .or_else(|| cap.get(3))
                .map_or("", |m| m.as_str());
            // Class strings only: a lone `"fixed"` (e.g. a computed-style
            // comparison) is not a class list.
            if literal.split_whitespace().count() > 1 {
                check(&path, literal);
            }
        }
    }

    assert!(
        js_fixed_surfaces >= 2,
        "expected the two JS toasts (session-timeout.js, connection-monitor.js) \
         to be scanned (found {js_fixed_surfaces}) — has the JS scan stopped matching?"
    );
    assert!(
        fixed_surfaces >= 3,
        "expected the modal, overlay and toast `fixed` surfaces to be found \
         (found {fixed_surfaces}) — has the scan stopped matching?"
    );
    assert!(
        violations.is_empty(),
        "`fixed` surfaces must carry `z-50` to stay above the sticky nav bar \
         (`z-40`, story 11-4):\n{}",
        violations.join("\n")
    );
}

/// Story 11-4 (#496, D-11-4-8) — `<main>` gives every descendant a
/// `scroll-margin-top` equal to the sticky bar height so anchors land below
/// the bar. `scroll-margin` applies to EVERY scroll-container ancestor, so
/// inside an inner vertical scroller (dropdown list, saved-searches list) it
/// would keep a focused row 48/56 px below the list's own top and shift the
/// list. Each inner vertical scroller must reset it with `**:scroll-mt-0!`
/// (the `!` beats both breakpoints of the inherited rule). The sidebar
/// (story 14-1, also the small-screen drawer since 14-2), a sibling of
/// `<main>`, is exempt. Detected: the
/// `overflow-{,y-}{auto,scroll}` utilities (any variant, either `!` form);
/// not detected: a bounded `overflow-x-auto` / `overflow-hidden` box or a
/// `<dialog>` inside `<main>` (none exist — modals mount outside `<main>`).
#[test]
fn inner_vertical_scrollers_reset_the_bar_scroll_margin() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Every class attribute (both branches of an Askama if/else included).
    let class_attr_re = Regex::new(r#"\bclass\s*=\s*"([^"]*)""#).unwrap();

    let mut scrollers = 0usize;
    let mut violations: Vec<String> = Vec::new();
    visit(&root.join("templates"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        // The sidebar / drawer (stories 14-1, 14-2) is a sibling of <main>.
        if path.ends_with("components/sidebar.html") {
            return;
        }
        let content = strip_html_comments(&raw);
        for cap in class_attr_re.captures_iter(&content) {
            let tokens: Vec<&str> = cap[1].split_whitespace().collect();
            // Base utility of each token, variant prefixes and `!` removed,
            // so `md:overflow-y-auto` or `overflow-scroll!` count too.
            let is_vertical_scroller = tokens.iter().any(|t| {
                let base = t
                    .rsplit(':')
                    .next()
                    .unwrap_or(t)
                    .trim_end_matches('!')
                    .trim_start_matches(['!', '-']);
                matches!(
                    base,
                    "overflow-y-auto" | "overflow-auto" | "overflow-y-scroll" | "overflow-scroll"
                )
            });
            assert!(
                !(cap[1].contains("{%") && cap[1].contains("overflow")),
                "{}: a conditional overflow class cannot be audited — keep it literal: {}",
                path.display(),
                &cap[1]
            );
            if is_vertical_scroller {
                scrollers += 1;
                if !tokens.contains(&"**:scroll-mt-0!") {
                    let rel = path.strip_prefix(&root).unwrap_or(path);
                    violations.push(format!("  {} — class=\"{}\"", rel.display(), &cap[1]));
                }
            }
        }
    });

    assert!(
        scrollers >= 3,
        "expected the three inner scrollers, found {scrollers}"
    );
    assert!(
        violations.is_empty(),
        "inner vertical scrollers must reset the inherited bar scroll margin \
         with `**:scroll-mt-0!` (story 11-4, D-11-4-8):\n{}",
        violations.join("\n")
    );
}

/// Story 11-4 (D-11-4-8) — `**:scroll-mt-12` on `<main>` compiles to
/// `:is(.cls *)`, same specificity as a plain utility and emitted later, so
/// it silently beats any `scroll-m*` / `scroll-p*` utility written on an
/// element inside `<main>`. Keep the scroll-offset utilities to the four on
/// `<main>` (layouts/base.html) and the `**:scroll-mt-0!` reset on inner
/// scrollers; anything else must be a deliberate change of this test.
#[test]
fn scroll_offset_utilities_stay_on_main_and_inner_scrollers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let class_attr_re = Regex::new(r#"\bclass\s*=\s*"([^"]*)""#).unwrap();
    // Story 14-1 (AC6) — `lg:` resets: from `lg` no bar sits above the
    // content (the sidebar sits beside it).
    let main_set = [
        "scroll-mt-12",
        "md:scroll-mt-14",
        "lg:scroll-mt-0",
        "**:scroll-mt-12",
        "md:**:scroll-mt-14",
        "lg:**:scroll-mt-0",
    ];
    let mut violations: Vec<String> = Vec::new();
    visit(&root.join("templates"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        let content = strip_html_comments(&raw);
        let is_base = path.ends_with("layouts/base.html");
        for cap in class_attr_re.captures_iter(&content) {
            for t in cap[1].split_whitespace() {
                let base = t
                    .rsplit(':')
                    .next()
                    .unwrap_or(t)
                    .trim_end_matches('!')
                    .trim_start_matches(['!', '-']);
                if !(base.starts_with("scroll-m") || base.starts_with("scroll-p")) {
                    continue;
                }
                let allowed = t == "**:scroll-mt-0!" || (is_base && main_set.contains(&t));
                if !allowed {
                    let rel = path.strip_prefix(&root).unwrap_or(path);
                    violations.push(format!("  {} — `{t}`", rel.display()));
                }
            }
        }
    });
    assert!(
        violations.is_empty(),
        "scroll-offset utilities outside <main>'s set are overridden by its \
         `**:` rule (story 11-4, D-11-4-8):\n{}",
        violations.join("\n")
    );
}

/// Story 19-4 (#712) — Tailwind v3 utilities that v4 dropped or renamed
/// (`bg-opacity-*` and its siblings are gone: `bg-black bg-opacity-50`
/// gave a solid black backdrop; `flex-shrink-*`, `flex-grow-*` and
/// `overflow-ellipsis` are the deprecated spellings of `shrink-*`,
/// `grow-*` and `text-ellipsis`). Matched as a class token: after the
/// start, a space, a quote, a backslash or a variant's `:` / `!`, so
/// `shrink-0`, `grow` and `text-ellipsis` pass.
fn tailwind_v3_utility_re() -> Regex {
    Regex::new(
        r#"(?:^|[\s"'`\\:!])((?:bg|text|border|divide|ring|placeholder)-opacity-[\w./\[\]-]+|flex-(?:shrink|grow)-[\w./\[\]-]+|(?:overflow-ellipsis|decoration-slice|decoration-clone)(?:$|[\s"'`\\]))"#,
    )
    .unwrap()
}

/// Story 19-4 (#712) — no template, Rust-built markup (production part)
/// or own JS file (vendored and `.min.js` left out) uses a Tailwind v3-only
/// utility: Tailwind v4 generates nothing for it, silently.
#[test]
fn no_tailwind_v3_only_utilities() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let re = tailwind_v3_utility_re();
    let mut violations = Vec::new();
    let mut check = |rel: String, code: &str| {
        for (n, line) in code.lines().enumerate() {
            for cap in re.captures_iter(line) {
                violations.push(format!("  {rel}:{}: `{}`", n + 1, cap[1].trim_end()));
            }
        }
    };
    let relative = |path: &Path| {
        path.strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/")
    };
    visit(&root.join("templates"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        check(relative(path), &strip_html_comments(&raw));
    });
    for (rel, code) in production_rust_sources(&root) {
        check(rel, &code);
    }
    visit(&root.join("static/js"), &mut |path| {
        let rel = relative(path);
        if path.extension().and_then(|e| e.to_str()) != Some("js")
            || rel.ends_with(".min.js")
            || rel.contains("/vendor/")
        {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        check(rel, &raw);
    });
    assert!(
        violations.is_empty(),
        "Tailwind v3-only utilities (v4 generates nothing for them; use \
         `bg-black/50`, `shrink-0`, `grow`, `text-ellipsis`…):\n{}",
        violations.join("\n")
    );
}

#[test]
fn tailwind_v3_pattern_matches_class_tokens_only() {
    let re = tailwind_v3_utility_re();
    assert!(re.is_match(r#"<div class="fixed bg-black bg-opacity-50">"#));
    assert!(re.is_match(r#"class=\"flex-shrink-0 w-5\""#));
    assert!(re.is_match(r#"class="dark:text-opacity-75""#));
    assert!(re.is_match(r#"class="truncate overflow-ellipsis""#));
    assert!(re.is_match(r#"'<svg class="flex-grow-0">'"#));
    assert!(!re.is_match(r#"<div class="fixed bg-black/50 shrink-0 grow">"#));
    assert!(!re.is_match(r#"class="text-ellipsis overflow-hidden""#));
    assert!(!re.is_match("let flex_shrink = 0; // flex-shrink: 0 in CSS"));
    assert!(!re.is_match(r#"class="my-bg-opacity-50""#));
}
