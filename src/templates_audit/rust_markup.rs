//! The audits of Rust-built markup (stories 19-1, 21-4, 21-8), split out
//! of `templates_audit.rs` (story 21-8, Rule #12): no inline style or
//! handler, localized accessible names and text, and the `field_refusal`
//! slot ids present in a template. This file is skipped by every scan of
//! `src/`, as the audit file itself always was.

use super::visit;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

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
pub(super) fn production_rust_sources(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    visit(&root.join("src"), &mut |path| {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if path.extension().and_then(|e| e.to_str()) != Some("rs")
            || super::is_audit_source(path)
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
    // The title card fragment's code lines mirror `title_detail.html`
    // ("ISBN: {{ isbn }}", ISSN, UPC): the code types' names, the same in
    // the four locales (story 21-8 added ISSN and UPC, #672 item 3).
    ("src/routes/titles.rs", "ISBN: {}"),
    ("src/routes/titles.rs", "ISSN: {}"),
    ("src/routes/titles.rs", "UPC: {}"),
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

// ─── Story 21-8 (#679 item 5) — `field_refusal` slot ids ──────────────

/// The functions that take a refusal slot id, with the index of that
/// argument. Wrappers forwarding one of their own parameters as the slot
/// (`check_typed_upc`, `admin_system_backups::refusal`) are found by
/// [`refusal_slot_ids`] itself.
const SLOT_FUNCTIONS: &[&str] = &["field_refusal", "field_refusal_with_link"];

/// The top-level arguments of the call whose `(` is at byte `open` of
/// `code`, trimmed. String literals (plain and raw) and nested brackets
/// are skipped over; `None` when the call is not closed.
fn call_arguments(code: &str, open: usize) -> Option<Vec<String>> {
    let b = code.as_bytes();
    let (mut i, mut depth, mut start) = (open + 1, 0usize, open + 1);
    let mut args = Vec::new();
    while i < b.len() {
        match b[i] {
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'r' if b.get(i + 1).is_some_and(|c| *c == b'#' || *c == b'"')
                && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) =>
            {
                let hashes = b[i + 1..].iter().take_while(|c| **c == b'#').count();
                if b.get(i + 1 + hashes) == Some(&b'"') {
                    let close = format!("\"{}", "#".repeat(hashes));
                    let from = i + 2 + hashes;
                    i = from + code[from..].find(&close)? + close.len() - 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth > 0 => depth -= 1,
            b')' => {
                let last = code[start..i].trim();
                if !last.is_empty() {
                    args.push(last.to_string());
                }
                return Some(args);
            }
            b',' if depth == 0 => {
                args.push(code[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Byte offsets of the `(` of each call of `name` in `code`: not a
/// definition (`fn name(`), not a method (`.name(`), not part of a longer
/// identifier.
fn calls_of(code: &str, name: &str) -> Vec<usize> {
    let needle = format!("{name}(");
    code.match_indices(&needle)
        .filter(|(at, _)| {
            let before = &code.as_bytes()[..*at];
            let prev = before.last().copied();
            !prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
                && !code[..*at].trim_end().ends_with("fn")
        })
        .map(|(at, _)| at + name.len())
        .collect()
}

/// The function whose body holds byte `at` of `code` (the last `fn …(`
/// before it): its name, its parameter names in order, and whether it is
/// visible outside its file (`pub`).
fn enclosing_fn(code: &str, at: usize) -> Option<(String, Vec<String>, bool)> {
    let re = Regex::new(r"(?m)^[ \t]*((?:pub(?:\([a-z]+\))? )?)(?:async )?fn ([a-z_][a-z0-9_]*)(?:<[^>]*>)?\(").unwrap();
    let m = re.captures_iter(&code[..at]).last()?;
    let open = m.get(0)?.end() - 1;
    let params = call_arguments(code, open)?
        .iter()
        .map(|p| p.split(':').next().unwrap_or("").trim().trim_start_matches("mut ").to_string())
        .collect();
    Some((m[2].to_string(), params, !m[1].is_empty()))
}

/// Every refusal slot id named in `sources` (`(path, production code)`):
/// `(path, id)`, and the calls whose slot argument is neither a string
/// literal, a `&str` const of the same file, nor a parameter of the
/// enclosing function (whose own callers are then read, to a fixpoint).
fn refusal_slot_ids(sources: &[(String, String)]) -> (Vec<(String, String)>, Vec<String>) {
    let lit = Regex::new(r#"^"([^"\\]+)"$"#).unwrap();
    let constant = Regex::new(r"^[A-Z][A-Z0-9_]*$").unwrap();
    let param = Regex::new(r"^[a-z_][a-z0-9_]*$").unwrap();
    // (function, slot argument index, file it is limited to when private)
    let mut work: Vec<(String, usize, Option<String>)> =
        SLOT_FUNCTIONS.iter().map(|f| (f.to_string(), 1, None)).collect();
    let (mut ids, mut problems) = (Vec::new(), Vec::new());
    let mut done = 0;
    while done < work.len() {
        let (name, index, only_in) = work[done].clone();
        done += 1;
        for (path, code) in sources {
            if only_in.as_ref().is_some_and(|f| f != path) {
                continue;
            }
            for open in calls_of(code, &name) {
                let line = code[..open].matches('\n').count() + 1;
                let Some(arg) = call_arguments(code, open).and_then(|a| a.get(index).cloned()) else {
                    problems.push(format!("  {path}:{line}: `{name}(` without its slot argument"));
                    continue;
                };
                if let Some(c) = lit.captures(&arg) {
                    ids.push((path.clone(), c[1].to_string()));
                } else if constant.is_match(&arg) {
                    let decl = Regex::new(&format!(r#"const {arg}: &(?:'static )?str = "([^"\\]+)";"#)).unwrap();
                    match decl.captures(code) {
                        Some(c) => ids.push((path.clone(), c[1].to_string())),
                        None => problems.push(format!("  {path}:{line}: const `{arg}` not found in the file")),
                    }
                } else if param.is_match(&arg) {
                    match enclosing_fn(code, open).and_then(|(f, ps, public)| {
                        ps.iter().position(|p| *p == arg).map(|i| (f, i, public))
                    }) {
                        Some((f, i, public)) => {
                            let scope = (!public).then(|| path.clone());
                            if !work.iter().any(|(n, k, s)| *n == f && *k == i && *s == scope) {
                                work.push((f, i, scope));
                            }
                        }
                        None => problems.push(format!("  {path}:{line}: `{arg}` is no parameter of the enclosing fn")),
                    }
                } else {
                    problems.push(format!("  {path}:{line}: slot `{arg}` is not a literal, a const or a parameter"));
                }
            }
        }
    }
    (ids, problems)
}

/// Story 21-8 (#679 item 5) — the slot ids of `field_refusal` (Rust) and
/// the `id="…"` of the templates are paired by hand: a slot id no
/// template carries makes the refusal's `HX-Retarget` name a missing
/// element, and the message is lost. Every slot id named in production
/// code must be an `id` of some template.
#[test]
fn field_refusal_slot_ids_exist_in_a_template() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let (ids, problems) = refusal_slot_ids(&production_rust_sources(&root));
    assert!(problems.is_empty(), "Unreadable field_refusal slot ids:\n{}", problems.join("\n"));
    assert!(
        ids.iter().any(|(_, id)| id == "edit-isbn-error") && ids.iter().any(|(_, id)| id == "upc-field-warning"),
        "the scan must find the known slots: {ids:?}"
    );

    let id_attr = template_id_re();
    let mut template_ids = std::collections::BTreeSet::new();
    visit(&root.join("templates"), &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            return;
        }
        let Ok(raw) = fs::read_to_string(path) else { return };
        for c in id_attr.captures_iter(&super::strip_html_comments(&raw)) {
            template_ids.insert(c[1].to_string());
        }
    });
    let missing: Vec<String> = ids
        .iter()
        .filter(|(_, id)| !template_ids.contains(id))
        .map(|(path, id)| format!("  {path}: slot `{id}`"))
        .collect();
    assert!(
        missing.is_empty(),
        "field_refusal slot ids that no template carries (#679 item 5) — the refusal would be lost:\n{}",
        missing.join("\n")
    );
}

/// An `id="…"` attribute of a template (literal value only): `id` after
/// whitespace, so `data-x-id="…"` or `aria-labelledby` values never count.
fn template_id_re() -> Regex {
    Regex::new(r#"(?:^|\s)id="([^"{}]+)""#).unwrap()
}

#[test]
fn template_id_pattern_reads_id_attributes_only() {
    let re = template_id_re();
    let ids = |html: &str| -> Vec<String> { re.captures_iter(html).map(|c| c[1].to_string()).collect() };
    assert_eq!(ids(r#"<div id="a-slot" data-field-slot></div>"#), vec!["a-slot"]);
    assert_eq!(ids("<div\n  id=\"b\">"), vec!["b"]);
    assert!(ids(r#"<div data-x-id="c" data-id="d"></div>"#).is_empty());
    assert!(ids(r#"<div id="{{ slot }}"></div>"#).is_empty(), "interpolated ids are not literal");
}

#[test]
fn refusal_slot_ids_follow_literals_consts_and_forwarded_parameters() {
    let sources = vec![
        (
            "src/routes/a.rs".to_string(),
            r#"const A_SLOT: &str = "a-slot";
fn f() { field_refusal(StatusCode::BAD_REQUEST, A_SLOT, &t!("error.bad_request", locale = loc)); }
fn g() { crate::middleware::htmx::field_refusal_with_link(s, "b-slot", &m, "/x", "y"); }
fn wrap(slot: &'static str, key: &str) -> Response { field_refusal(StatusCode::BAD_REQUEST, slot, key) }
fn h() { wrap("c-slot", "k"); x.wrap("not-a-call"); }
pub(crate) fn shared(a: u8, slot_id: &'static str) { field_refusal(s, slot_id, "m"); }
"#
            .to_string(),
        ),
        (
            "src/routes/b.rs".to_string(),
            r#"fn k() { shared(1, "d-slot"); wrap("private-elsewhere", "k"); field_refusal(s, make_slot(), "m"); }"#.to_string(),
        ),
    ];
    let (ids, problems) = refusal_slot_ids(&sources);
    let names: Vec<&str> = ids.iter().map(|(_, id)| id.as_str()).collect();
    for id in ["a-slot", "b-slot", "c-slot", "d-slot"] {
        assert!(names.contains(&id), "{id}: {names:?}");
    }
    assert!(!names.contains(&"private-elsewhere"), "a private wrapper is read in its file only: {names:?}");
    assert!(!names.contains(&"not-a-call"), "a method call is not the wrapper: {names:?}");
    assert_eq!(problems.len(), 1, "an unreadable slot is reported: {problems:?}");
    assert!(problems[0].contains("make_slot()"), "{problems:?}");
}
