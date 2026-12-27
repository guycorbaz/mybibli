//! Story 23-11 (#591) — `propose_title_merge` and
//! `propose_contributor_merge`: two records are the same one.

use serde::Deserialize;
use serde_json::{Value, json};

use super::args;
use super::proposal_args::{filed_document, sources_property, tool_error};
use crate::mcp::tool::{McpTool, ToolContext, ToolError, ToolFuture};
use crate::services::label_proposals::MAX_NOTE_CHARS;
use crate::services::merge_proposals::{self, MergeProposalRequest, MergeTable, Pair};

pub struct ProposeTitleMerge;
pub struct ProposeContributorMerge;

const TITLE_TOOL: &str = "propose_title_merge";
const CONTRIBUTOR_TOOL: &str = "propose_contributor_merge";

const EXPECTED: &str = "{\"kept_id\": <id>, \"duplicate_id\": <id>, \"sources\": [<url>], \"note\"?: <text>}";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    kept_id: u64,
    duplicate_id: u64,
    note: Option<String>,
    sources: Vec<String>,
}

/// Validate the raw arguments' shape (pure — unit tested); the rules live in
/// `services::merge_proposals`.
fn parse_args(args: Value, api_key_id: u64, table: MergeTable) -> Result<MergeProposalRequest, ToolError> {
    let a: Args = args::parse_object(args, EXPECTED)?;
    if a.kept_id == 0 || a.duplicate_id == 0 {
        return Err(ToolError::InvalidArguments("`kept_id` and `duplicate_id` are positive integers".to_string()));
    }
    Ok(MergeProposalRequest {
        api_key_id,
        pair: Pair { table, kept: a.kept_id, duplicate: a.duplicate_id },
        note: a.note,
        sources: a.sources,
    })
}

fn schema(noun: &str, finder: &str) -> Value {
    let id = |what: &str| {
        json!({
            "type": "integer",
            "minimum": 1,
            "description": format!("Numeric id of the {noun} {what} (from {finder}).")
        })
    };
    json!({
        "type": "object",
        "properties": {
            "kept_id": id("to keep"),
            "duplicate_id": id("that is its duplicate"),
            "note": {
                "type": "string",
                "maxLength": MAX_NOTE_CHARS,
                "description": "Why these are one and the same, for the administrator (plain text)."
            },
            "sources": sources_property()
        },
        "required": ["kept_id", "duplicate_id", "sources"],
        "additionalProperties": false
    })
}

fn file<'a>(ctx: &'a ToolContext, args: Value, table: MergeTable, tool: &'static str) -> ToolFuture<'a> {
    Box::pin(async move {
        let req = parse_args(args, ctx.api_key_id, table)?;
        let filed = merge_proposals::propose(&ctx.state.pool, &req).await.map_err(|e| tool_error(e, tool))?;
        Ok(filed_document(&filed))
    })
}

impl McpTool for ProposeTitleMerge {
    fn name(&self) -> &'static str {
        TITLE_TOOL
    }

    fn title(&self) -> &'static str {
        "Propose merging two duplicate titles"
    }

    fn description(&self) -> &'static str {
        "Propose merging two titles that are the same book, comic, disc… catalogued twice: `kept_id` is \
         the record to keep, `duplicate_id` the one that would disappear. Compare both with get_title \
         first, and say in `note` why they are the same (at most 500 characters). Name the pair only: an \
         administrator sees both records side by side, chooses which value to keep for each field, then \
         merges (the volumes, series and labels follow the kept title) or rejects. Two editions of one \
         work are NOT duplicates, nor are two copies: a copy is a volume. Every proposal needs `sources`: \
         the http(s) URLs of the pages that show it is one and the same edition. This files ONE proposal; \
         it does not change the catalog. Returns `proposal_id`, `status` (`pending`) and `item_count` (2). \
         Refused with an explanation, nothing filed, when: a title is unknown or deleted; both ids are the \
         same; both have an ISBN, an ISSN or a UPC and they differ (different editions); their media types \
         differ and are not both printed; a pending proposal already names this pair, in either direction; \
         the pair was rejected less than the library's resubmission delay ago (90 days by default); a \
         source is not an http(s) URL; the key was revoked or lacks the propose scope."
    }

    fn input_schema(&self) -> Value {
        schema("title", "search_titles")
    }

    fn read_only(&self) -> bool {
        false
    }

    fn call<'a>(&'a self, ctx: &'a ToolContext, args: Value) -> ToolFuture<'a> {
        file(ctx, args, MergeTable::Titles, TITLE_TOOL)
    }
}

impl McpTool for ProposeContributorMerge {
    fn name(&self) -> &'static str {
        CONTRIBUTOR_TOOL
    }

    fn title(&self) -> &'static str {
        "Propose merging two duplicate contributors"
    }

    fn description(&self) -> &'static str {
        "Propose merging two contributors that are the same person or body entered twice (\"Seron\" and \
         \"Pierre Seron\"): `kept_id` is the record to keep, `duplicate_id` the one that would disappear. \
         Check the titles of both first, and say in `note` why they are the same (at most 500 \
         characters): two people may share a name. Name the pair only: an administrator sees both \
         records side by side, chooses the name and the biography to keep, then merges (the credits \
         follow the kept contributor) or rejects. To correct one title's credit, use \
         propose_title_metadata instead. Every proposal needs `sources`: the http(s) URLs of the pages \
         that show it is one person. This files ONE proposal; it does not change the catalog. Returns \
         `proposal_id`, `status` (`pending`) and `item_count` (2). Refused with an explanation, nothing \
         filed, when: a contributor is unknown or deleted; both ids are the same; a pending proposal \
         already names this pair, in either direction; the pair was rejected less than the library's \
         resubmission delay ago (90 days by default); a source is not an http(s) URL; the key was revoked \
         or lacks the propose scope."
    }

    fn input_schema(&self) -> Value {
        schema("contributor", "search_contributors")
    }

    fn read_only(&self) -> bool {
        false
    }

    fn call<'a>(&'a self, ctx: &'a ToolContext, args: Value) -> ToolFuture<'a> {
        file(ctx, args, MergeTable::Contributors, CONTRIBUTOR_TOOL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "https://example.org/notice";

    #[test]
    fn parse_args_reads_the_pair() {
        let args = json!({"kept_id": 3, "duplicate_id": 8, "note": "same ISBN", "sources": [SRC]});
        let req = parse_args(args, 9, MergeTable::Titles).unwrap();
        assert_eq!(req.pair, Pair { table: MergeTable::Titles, kept: 3, duplicate: 8 });
        assert_eq!((req.api_key_id, req.note.as_deref()), (9, Some("same ISBN")));
    }

    #[test]
    fn parse_args_refuses_malformed_arguments() {
        for bad in [
            json!(null),
            json!({"kept_id": 3, "sources": [SRC]}),
            json!({"kept_id": 3, "duplicate_id": 8}),
            json!({"kept_id": 0, "duplicate_id": 8, "sources": [SRC]}),
            json!({"kept_id": 3, "duplicate_id": -8, "sources": [SRC]}),
            json!({"kept_id": 3, "duplicate_id": 8, "sources": [SRC], "choices": {}}),
        ] {
            let parsed = parse_args(bad.clone(), 1, MergeTable::Contributors);
            assert!(matches!(parsed, Err(ToolError::InvalidArguments(_))), "{bad}");
        }
    }

    #[test]
    fn the_descriptions_give_the_note_bound() {
        assert_eq!(MAX_NOTE_CHARS, 500);
        assert!(ProposeTitleMerge.description().contains("at most 500 characters"));
        assert_eq!(ProposeTitleMerge.input_schema()["properties"]["note"]["maxLength"], json!(MAX_NOTE_CHARS));
    }
}
