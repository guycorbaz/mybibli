//! Story 21-5 — checks on the test sources themselves, in the spirit of
//! `every_test_file_is_declared`: one test state (#697), no test reads
//! another test's database (#757), no test names the newest migration by
//! hand (#758).
//!
//! They read the `.rs` files under `tests/` (and `src/` for #697) as text;
//! no database.

use std::path::{Path, PathBuf};

/// #757 — the database filters an `information_schema` query may carry
/// (compared as [`query_text`] writes it). Each keeps the query on the
/// test's own database (`DATABASE()`) or on a schema the test names (`?`).
const ACCEPTED_SCHEMA_FILTERS: &[&str] = &[
    "table_schema=database()",
    "table_schema=?",
    "constraint_schema=database()",
    "trigger_schema=database()",
    "schema_name=database()",
    "db=database()",
];

/// #757 — deliberate exceptions: `(file under tests/, a fragment of the
/// literal, the reason)`.
const INFORMATION_SCHEMA_EXCEPTIONS: &[(&str, &str, &str)] = &[(
    "metadata_proposal_fields.rs",
    "ON p.ID = t.trx_mysql_thread_id",
    "INNODB_TRX names no database: the join on the connection, itself filtered, does it",
)];

/// The `.rs` files under `tests/`, sorted, as paths relative to it.
fn test_sources() -> Vec<(String, String)> {
    sources_under("tests")
}

/// The `.rs` files under `dir` (relative to the crate root), sorted, as
/// paths relative to it.
fn sources_under(dir: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut files = Vec::new();
    let mut dirs: Vec<PathBuf> = vec![root.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a source directory") {
            let path = entry.expect("a source entry").path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if name != "node_modules" && name != "target" {
                    dirs.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path.strip_prefix(&root).unwrap().to_string_lossy().to_string();
                let text = std::fs::read_to_string(&path).expect("a UTF-8 source file");
                files.push((rel, text));
            }
        }
    }
    files.sort();
    files
}

/// A Rust source split into its code with the comments blanked and its
/// string literals (normal, byte and raw), each with its line number.
fn lex(src: &str) -> (String, Vec<(usize, String)>) {
    let c: Vec<char> = src.chars().collect();
    let mut code = String::with_capacity(src.len());
    let mut literals = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    while i < c.len() {
        let ch = c[i];
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && c.get(i + 1) == Some(&'*') {
            // Block comments nest in Rust.
            i += 2;
            let mut depth = 1;
            while i < c.len() && depth > 0 {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if c[i] == '\n' {
                        line += 1;
                        code.push('\n');
                    }
                    i += 1;
                }
            }
        } else if ch == 'r'
            && (i == 0 || !ident(c[i - 1]) || (matches!(c[i - 1], 'b' | 'c') && (i < 2 || !ident(c[i - 2]))))
            && matches!(c.get(i + 1), Some('"') | Some('#'))
        {
            // A raw string `r"…"` / `r#"…"#` (or the `r` of `br"…"`, `cr"…"`).
            let mut j = i + 1;
            let mut hashes = 0;
            while c.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if c.get(j) != Some(&'"') {
                code.push(ch);
                i += 1;
                continue;
            }
            let start_line = line;
            let mut text = String::new();
            j += 1;
            loop {
                if j >= c.len() {
                    break;
                }
                if c[j] == '"' && (1..=hashes).all(|k| c.get(j + k) == Some(&'#')) {
                    j += 1 + hashes;
                    break;
                }
                if c[j] == '\n' {
                    line += 1;
                    code.push('\n');
                }
                text.push(c[j]);
                j += 1;
            }
            code.push_str("\"\"");
            literals.push((start_line, text));
            i = j;
        } else if ch == '"' {
            let start_line = line;
            let mut text = String::new();
            let mut j = i + 1;
            while j < c.len() && c[j] != '"' {
                if c[j] == '\\' && j + 1 < c.len() {
                    text.push(c[j]);
                    j += 1;
                }
                if c[j] == '\n' {
                    line += 1;
                    code.push('\n');
                }
                text.push(c[j]);
                j += 1;
            }
            code.push_str("\"\"");
            literals.push((start_line, text));
            i = j + 1;
        } else if ch == '\'' {
            // A char literal (`'"'`, `'\''`) or a lifetime (`'a`).
            if c.get(i + 1) == Some(&'\\') {
                // Skip the escaped character itself (`'\''`), then find the end.
                let mut j = i + 3;
                while j < c.len() && c[j] != '\'' {
                    j += 1;
                }
                i = j + 1;
                code.push(' ');
            } else if c.get(i + 2) == Some(&'\'') {
                i += 3;
                code.push(' ');
            } else {
                code.push(ch);
                i += 1;
            }
        } else {
            if ch == '\n' {
                line += 1;
            }
            code.push(ch);
            i += 1;
        }
    }
    (code, literals)
}

/// Lowercased, blanks (and `\` line continuations) collapsed to one space.
fn normalized(text: &str) -> String {
    text.replace("\\\n", " ")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// [`normalized`], without backquotes nor blanks around `=` and `.`.
fn query_text(text: &str) -> String {
    let mut q = normalized(text).replace('`', "");
    for sign in ["=", "."] {
        q = q.replace(&format!(" {sign}"), sign).replace(&format!("{sign} "), sign);
    }
    q
}

/// #757 — whether a query (one literal) reads other databases: a server-wide
/// view, or more `information_schema` tables than database filters (#767: a
/// joined table needs its own).
fn reads_other_databases(literal: &str) -> bool {
    let q = query_text(literal);
    let tables = q.matches(concat!("information", "_schema.")).count();
    let filters: usize = ACCEPTED_SCHEMA_FILTERS.iter().map(|f| q.matches(f).count()).sum();
    tables > filters
        || q.contains(concat!("performance", "_schema."))
        || q.contains(concat!("show ", "processlist"))
        || q.contains(concat!("show full ", "processlist"))
}

/// #758 — whether `code` or a literal names the migration `newest`, `_`
/// separators and an integer suffix included (#767).
fn names_migration(code: &str, literals: &[(usize, String)], newest: &str) -> bool {
    let in_code = code.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_').any(|token| {
        let token = token.replace('_', "");
        ["", "i64", "u64", "i128", "u128"].iter().any(|t| token.strip_suffix(t) == Some(newest))
    });
    in_code
        || literals
            .iter()
            .any(|(_, t)| t.split(|ch: char| !ch.is_ascii_digit()).any(|token| token == newest))
}

/// #697 — how many `AppState` values `code` writes out: `AppState {` with
/// any blanks, a path in front included, and `Self {` in an `impl AppState`.
fn app_states_built(code: &str) -> usize {
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let opens = |at: usize| code[at..].trim_start().starts_with('{');
    let mut built = 0;
    for (at, name) in code.match_indices("AppState") {
        let end = at + name.len();
        if code[..at].ends_with(word) || !opens(end) {
            continue;
        }
        let before = code[..at].trim_end_matches(|ch: char| word(ch) || ch == ':').trim_end();
        let keyword = ["->", "for", "struct", "impl"].iter().find(|kw| {
            before.strip_suffix(**kw).is_some_and(|rest| **kw == "->" || !rest.ends_with(word))
        });
        match keyword {
            None => built += 1,
            Some(&"impl") | Some(&"for") => {
                let body = &code[end + code[end..].find('{').unwrap_or(0)..];
                let mut depth = 0;
                let stop = body
                    .char_indices()
                    .find(|(_, ch)| {
                        depth += match ch {
                            '{' => 1,
                            '}' => -1,
                            _ => 0,
                        };
                        depth == 0
                    })
                    .map_or(body.len(), |(k, _)| k);
                let body = &body[..stop];
                built += body
                    .match_indices("Self")
                    .filter(|(k, _)| {
                        !body[..*k].ends_with(word)
                            && !body[..*k].trim_end().ends_with("->")
                            && body[k + 4..].trim_start().starts_with('{')
                    })
                    .count();
            }
            Some(_) => {}
        }
    }
    built
}

/// #767 — the shapes each check must see, and those it must let through.
#[test]
fn the_checks_see_the_known_blind_spots() {
    let view = |rest: &str| format!("SELECT 1 FROM {}{rest}", concat!("information", "_schema"));
    for refused in [
        view(".TABLES"),
        view("`.`TABLES` t"),
        view(&format!(
            ".TABLES t JOIN {}.COLUMNS c ON 1 WHERE t.TABLE_SCHEMA = DATABASE()",
            concat!("information", "_schema")
        )),
        concat!("SHOW FULL ", "PROCESSLIST").to_string(),
        concat!("SELECT * FROM performance", "_schema.threads").to_string(),
    ] {
        assert!(reads_other_databases(&refused), "{refused}");
    }
    for accepted in [
        view(".TABLES WHERE TABLE_SCHEMA=DATABASE()"),
        view(".SCHEMATA WHERE SCHEMA_NAME = DATABASE()"),
        view(".TABLES WHERE `TABLE_SCHEMA` = ?"),
        "SELECT 1".to_string(),
    ] {
        assert!(!reads_other_databases(&accepted), "{accepted}");
    }

    let named = |src: &str| {
        let (code, literals) = lex(src);
        names_migration(&code, &literals, "20260102000003")
    };
    for src in ["let v = 20260102000003;", "20260102000003i64", "20_260_102_000_003_i64", "\"20260102000003_x.sql\""] {
        assert!(named(src), "{src}");
    }
    assert!(!named("20260102000004i64 // 20260102000003"));

    assert_eq!(app_states_built("let s = AppState{ pool };"), 1);
    assert_eq!(app_states_built("let s = mybibli::AppState {\n pool };"), 1);
    assert_eq!(app_states_built("fn f() -> mybibli::AppState { g() }"), 0);
    assert_eq!(app_states_built("struct MyAppState { a: u8 } pub struct AppState { a: u8 }"), 0);
    assert_eq!(app_states_built("impl AppState { fn n() -> Self { Self { a: 1 } } } fn x() -> Self { Self {} }"), 1);
    assert_eq!(app_states_built("impl Ext for AppState { fn n(self) -> Self { self } }"), 0);

    let (code, literals) = lex("/* a /* b */ \"no\" */ let x = cr\"yes\";");
    assert!(!code.contains("no") && literals.len() == 1 && literals[0].1 == "yes", "{code}");
}

#[test]
fn the_lexer_reads_literals_and_skips_comments() {
    let src = "// \"not a literal\"\nlet a = '\"'; let b: &'static str = \"x\\\"y\";\n/* \"no\" */ let r = r#\"a \"q\" b\"#; let s = \"one \\\n  two\";";
    let (code, literals) = lex(src);
    let texts: Vec<&str> = literals.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(texts, ["x\\\"y", "a \"q\" b", "one \\\n  two"]);
    assert_eq!(literals[1].0, 3);
    assert!(!code.contains("not a literal") && !code.contains("no"), "{code}");
    assert!(code.contains("&'static str"), "{code}");
    assert_eq!(normalized(&literals[2].1), "one two");
    // An escaped quote char literal ends where it should.
    let (_, after_quote) = lex("let q = ['\\'', 'x']; let t = \"after\";");
    assert_eq!(after_quote.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), ["after"]);
}

/// #757 — an `information_schema` query reads every database of the
/// server: without a filter it counts other tests' tables, processes or
/// locks. The query text (one string literal) must carry a filter.
#[test]
fn every_information_schema_query_names_its_database() {
    let mut offenders = Vec::new();
    for (file, text) in test_sources() {
        for (line, literal) in lex(&text).1 {
            if !reads_other_databases(&literal) {
                continue;
            }
            let excepted = INFORMATION_SCHEMA_EXCEPTIONS
                .iter()
                .any(|(f, fragment, _reason)| *f == file && literal.contains(fragment));
            if !excepted {
                offenders.push(format!("tests/{file}:{line}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "information_schema queries without a database filter (add one of {ACCEPTED_SCHEMA_FILTERS:?}, \
         or a named entry with its reason in INFORMATION_SCHEMA_EXCEPTIONS): {offenders:?}"
    );
}

/// #758 — a test naming the newest migration by its number breaks as soon
/// as another story adds one. Read the level from `mybibli::db::MIGRATOR`
/// (`newest_known_migration`) instead. Comments are not read.
#[test]
fn no_test_names_the_newest_migration_by_hand() {
    let newest = mybibli::db::newest_known_migration().expect("migrations are embedded").to_string();
    let mut offenders = Vec::new();
    for dir in ["tests", "src"] {
        for (file, text) in sources_under(dir) {
            let (code, literals) = lex(&text);
            if names_migration(&code, &literals, &newest) {
                offenders.push(format!("{dir}/{file}"));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "these test files name the newest migration ({newest}) by hand: {offenders:?}"
    );
}

/// #697 — an `AppState` is written out (`AppState { pool, … }`) in three
/// places only: the binary (`src/main.rs`), the `src/` test modules' builder
/// (`src/lib.rs::test_state`) and the integration tests' builder
/// (`tests/common/state.rs::state_with_pool`). A test needing another state
/// adjusts one of them (`StateExt::with_*`, or a field assignment).
#[test]
fn app_state_is_built_in_one_place_per_side() {
    const ALLOWED: &[(&str, usize)] =
        &[("src/main.rs", 1), ("src/lib.rs", 1), ("tests/common/state.rs", 1)];
    let mut found: Vec<(String, usize)> = Vec::new();
    for dir in ["src", "tests"] {
        for (file, text) in sources_under(dir) {
            let code = lex(&text).0;
            let literals = app_states_built(&code);
            if literals > 0 {
                found.push((format!("{dir}/{file}"), literals));
            }
        }
    }
    let unexpected: Vec<&(String, usize)> = found
        .iter()
        .filter(|(file, n)| !ALLOWED.iter().any(|(f, max)| f == file && n <= max))
        .collect();
    assert!(
        unexpected.is_empty(),
        "AppState literals outside the shared builders (use `crate::test_state` in src/, \
         `crate::common::state::state_with_pool` in tests/): {unexpected:?}"
    );
}
