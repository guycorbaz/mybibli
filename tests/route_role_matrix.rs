//! #835 — `docs/route-role-matrix.md` has one row per method + path pair the
//! router registers, and no other.

use std::collections::BTreeSet;

use regex::Regex;

type Pairs = BTreeSet<(String, String)>;

/// The pairs of `src/routes/mod.rs`, read from its `.route("path", …)` calls.
fn registered(source: &str) -> Pairs {
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = Regex::new(r#"^\s*"([^"]+)""#).unwrap();
    let method = Regex::new(r"\b(get|post|put|patch|delete)\(").unwrap();
    let mut pairs = Pairs::new();
    for call in code.split(".route(").skip(1) {
        let path = path
            .captures(call)
            .unwrap_or_else(|| panic!("a route without a literal path: {}", &call[..call.len().min(80)]));
        let before = pairs.len();
        for m in method.captures_iter(call) {
            pairs.insert((m[1].to_uppercase(), path[1].to_string()));
        }
        assert!(pairs.len() > before, "no new method read for {}", &path[1]);
    }
    // Registered with a constant path, in their own modules.
    for path in [mybibli::services::cover_uploads::COVER_UPLOADS_PATH, mybibli::mcp::MCP_PATH] {
        pairs.insert(("POST".to_string(), path.to_string()));
    }
    pairs
}

fn documented(doc: &str) -> Vec<(String, String)> {
    Regex::new(r"(?m)^\| (GET|POST|PUT|PATCH|DELETE) \| `([^`]+)` \| [^|]*(?:Anonymous|Librarian|Admin|API key)[^|]* \|")
        .unwrap()
        .captures_iter(doc)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect()
}

#[test]
fn every_route_has_one_row_in_the_role_matrix() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let router = registered(&read("src/routes/mod.rs"));
    assert!(router.len() > 200, "the router was not read: {} pairs", router.len());
    let rows = documented(&read("docs/route-role-matrix.md"));
    let doc: Pairs = rows.iter().cloned().collect();
    let missing: Vec<_> = router.difference(&doc).collect();
    let stale: Vec<_> = doc.difference(&router).collect();
    assert!(missing.is_empty(), "routes without a row in docs/route-role-matrix.md: {missing:?}");
    assert!(stale.is_empty(), "rows without a route: {stale:?}");
    assert_eq!(rows.len(), doc.len(), "a pair has two rows");
}
