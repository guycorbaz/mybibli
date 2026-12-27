//! Story 11-13 — `propose_title_metadata`: propose the missing
//! information of a title (FR132).

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::args;
use super::proposal_args::{filed_document, sources_property, tool_error};
use crate::mcp::tool::{McpTool, ToolContext, ToolError, ToolFuture};
use crate::models::media_type::MediaType;
use crate::services::credit_corrections::CreditRequest;
use crate::services::metadata_clearing::CLEARABLE_FIELDS;
use crate::services::metadata_proposals::{
    MAX_CONTRIBUTORS, MAX_DESCRIPTION_CHARS, MAX_DEWEY_CHARS, MAX_PAGE_COUNT, MAX_PUBLISHER_CHARS,
    MAX_SUBTITLE_CHARS, MAX_TITLE_CHARS, MetadataProposalRequest, MetadataProposalService,
};

pub struct ProposeTitleMetadata;

const TOOL: &str = "propose_title_metadata";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    title_id: u64,
    version: Option<i32>,
    /// Kept as a map: the service names every refused field itself.
    #[serde(default)]
    fields: Map<String, Value>,
    #[serde(default)]
    clear: Vec<String>,
    #[serde(default)]
    credits: Vec<CreditArg>,
    sources: Vec<String>,
}

/// Story 23-9 — a credit to remove or to correct.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreditArg {
    credit_id: u64,
    #[serde(default)]
    remove: bool,
    role: Option<String>,
}

/// Validate the raw arguments' shape (pure — unit tested); the field
/// rules live in `services::metadata_proposals`.
fn parse_args(args: Value, api_key_id: u64) -> Result<MetadataProposalRequest, ToolError> {
    let a: Args = args::parse_object(
        args,
        "{\"title_id\": <id>, \"fields\"?: {…}, \"clear\"?: [<field>], \"credits\"?: [{\"credit_id\": <id>, \"remove\": true | \"role\": <role>}], \"sources\": [<url>], \"version\"?: <int>}",
    )?;
    Ok(MetadataProposalRequest {
        api_key_id,
        title_id: a.title_id,
        version: a.version,
        fields: a.fields,
        clear: a.clear,
        credits: a
            .credits
            .into_iter()
            .map(|c| CreditRequest { credit_id: c.credit_id, remove: c.remove, role: c.role })
            .collect(),
        sources: a.sources,
    })
}

impl McpTool for ProposeTitleMetadata {
    fn name(&self) -> &'static str {
        TOOL
    }

    fn title(&self) -> &'static str {
        "Propose a title's missing information"
    }

    fn description(&self) -> &'static str {
        "Propose values for a title's missing or wrong information: `title` (a correction \
         of the main title — spelling, punctuation, capitalisation, or the real title of a \
         record that only carries its ISBN as a title; cite the page that shows it), \
         `subtitle`, `description`, `publisher`, `publication_year`, `dewey_code`, `media_type`, `genre` (one of the \
         library's, by its exact name), `language`, `isbn`, `page_count`, and `contributors` \
         to add (each with its name and one of the library's contributor roles, as get_title \
         shows them, e.g. \"Auteur\"). To propose emptying a wrong value for which you have no \
         right one, name the field in `clear` (`subtitle`, `description`, `publisher`, \
         `publication_year`, `dewey_code`, `page_count` only), never by an empty value. To propose removing a wrongly credited person, or correcting \
         their role, name the credit in `credits` by the `credit_id` of get_title; the person's \
         own record stays. Read the title with get_title first and pass its \
         `version`. Every proposal needs `sources`: the http(s) URLs where you found the \
         information. This files ONE proposal for a librarian to accept, edit or reject; it \
         does not change the catalog. Each field is stored next to the title's current \
         value; a field whose value would not change is dropped and listed in \
         `unchanged_fields` (a contributor already on the title with that role is dropped \
         the same way). Returns `proposal_id`, `status` (`pending`), `item_count` and \
         `unchanged_fields`. Refused with an explanation when: the title id is unknown or \
         deleted, or its `version` no longer matches (read it again); every proposed value \
         is already the title's; `fields`, `clear` and `credits` are all empty. Refused field by field, every bad field \
         named at once and nothing filed, when: a field is not one of the twelve above; a value \
         is not of the expected type, or empty; a field named in `clear` cannot be emptied or is also in `fields` (one already empty is \
         refused too, once the rest is valid); an entry of `credits` names a credit the title does not have, names \
         one twice, gives both or neither of `remove` and `role`, or gives the role it already has; `title` or `subtitle` exceeds 500 characters, `publisher` 255, `description` \
         10000, `dewey_code` 32; a single-line value contains a control character (line \
         breaks and tabs are allowed in `description` only); `dewey_code` is not made of \
         digits, '.' and '/' with at least one digit; `publication_year` is before 1000 or after next year; \
         `media_type`, `genre` or `language` is unknown (the message lists the media types and \
         the genres); `isbn` is not valid or is already another title's; `page_count` is not \
         between 1 and 99999; \
         `contributors` is empty, holds more than 50 entries, repeats a name and role, has a \
         blank name or one over 255 characters, or a role the library does not define (the \
         message lists the valid roles). Also refused: a source that is not an http(s) URL; a \
         key that was revoked or lacks the propose scope. Text is stored as plain text (NFC, \
         inner spaces of one-line values collapsed); zero-width and direction characters are \
         refused."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "title_id": {
                    "type": "integer",
                    "minimum": 1,
                    "description": "Numeric id of the title (from search_titles or get_title)."
                },
                "version": {
                    "type": "integer",
                    "description": "The title's `version` as returned by get_title. When given and the title changed since, the proposal is refused so you can re-read it. Without it, a title edited while the call runs is refused too (retry)."
                },
                "fields": {
                    "type": "object",
                    "minProperties": 1,
                    "description": "The values you propose; give only the fields you found.",
                    "properties": {
                        "title": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_TITLE_CHARS,
                            "description": "A correction of the main title, one line (spelling, punctuation, capitalisation, or the real title of a record named after its ISBN)."
                        },
                        "subtitle": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_SUBTITLE_CHARS,
                            "description": "Subtitle, one line."
                        },
                        "description": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_DESCRIPTION_CHARS,
                            "description": "Summary or back-cover text, plain text (line breaks allowed; never HTML)."
                        },
                        "publisher": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_PUBLISHER_CHARS,
                            "description": "Publisher's name, one line."
                        },
                        "publication_year": {
                            "type": "integer",
                            "minimum": 1000,
                            "description": "Year of publication of this edition (e.g. 1987), at most next year."
                        },
                        "dewey_code": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": MAX_DEWEY_CHARS,
                            "pattern": "^[0-9./]*[0-9][0-9./]*$",
                            "description": "Dewey Decimal Classification class (e.g. \"843.914\")."
                        },
                        "media_type": {
                            "type": "string",
                            "enum": MediaType::ALL.map(|m| m.to_string()),
                            "description": "Media type of the record."
                        },
                        "genre": {
                            "type": "string",
                            "minLength": 1,
                            "description": "One of the library's genres, spelled exactly as the library writes it (get_title shows a title's genre; an unknown name is refused with the list)."
                        },
                        "language": {
                            "type": "string",
                            "minLength": 2,
                            "description": "Language of this edition, as an ISO 639 code (e.g. \"fr\"); stored as its two-letter code."
                        },
                        "isbn": {
                            "type": "string",
                            "minLength": 10,
                            "description": "ISBN of this edition (ISBN-13 or ISBN-10, hyphens allowed); stored as its ISBN-13."
                        },
                        "page_count": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": MAX_PAGE_COUNT,
                            "description": "Number of pages of this edition."
                        },
                        "contributors": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": MAX_CONTRIBUTORS,
                            "description": "Contributors to add to the title (to remove or correct one, see `credits`). Whether the person already exists in the library is settled when the librarian accepts.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "name": {
                                        "type": "string",
                                        "minLength": 1,
                                        "description": "Name as the library writes it (see search_contributors), e.g. \"Hergé\"."
                                    },
                                    "role": {
                                        "type": "string",
                                        "minLength": 1,
                                        "description": "One of the library's contributor roles, as get_title shows them (e.g. \"Auteur\", \"Illustrateur\"); case is ignored."
                                    }
                                },
                                "required": ["name", "role"],
                                "additionalProperties": false
                            }
                        }
                    },
                    "additionalProperties": false
                },
                "clear": {
                    "type": "array",
                    "minItems": 1,
                    "uniqueItems": true,
                    "items": {"type": "string", "enum": CLEARABLE_FIELDS},
                    "description": "Fields whose current value is wrong and should be emptied; once accepted, no source fills them again by itself."
                },
                "credits": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_CONTRIBUTORS,
                    "description": "Corrections of the title's present credits: each entry has `remove`: true, or the right `role`.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "credit_id": {"type": "integer", "minimum": 1, "description": "`credit_id` of the contributor in get_title."},
                            "remove": {"type": "boolean", "description": "true: the person did not take part in this title."},
                            "role": {"type": "string", "minLength": 1, "description": "The right role, one of the library's; case is ignored."}
                        },
                        "required": ["credit_id"],
                        "additionalProperties": false
                    }
                },
                "sources": sources_property()
            },
            "required": ["title_id", "sources"],
            "additionalProperties": false
        })
    }

    fn read_only(&self) -> bool {
        false
    }

    fn call<'a>(&'a self, ctx: &'a ToolContext, args: Value) -> ToolFuture<'a> {
        Box::pin(async move {
            let req = parse_args(args, ctx.api_key_id)?;
            let filed = MetadataProposalService::propose(&ctx.state.pool, &req)
                .await
                .map_err(|e| tool_error(e, TOOL))?;
            let mut doc = filed_document(&filed.filed);
            doc["unchanged_fields"] = json!(filed.unchanged_fields);
            Ok(doc)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_reads_the_whole_request() {
        let req = parse_args(
            json!({
                "title_id": 4,
                "version": 3,
                "fields": {"subtitle": "Roman", "isbn": "x"},
                "sources": ["https://example.org/t"]
            }),
            9,
        )
        .unwrap();
        assert_eq!((req.api_key_id, req.title_id, req.version), (9, 4, Some(3)));
        // Unknown field names reach the service, which names them.
        assert_eq!(req.fields.len(), 2);
        // Story 23-8: `fields` may be left out, `clear` too.
        let req = parse_args(
            json!({"title_id": 4, "clear": ["subtitle"], "sources": ["https://example.org/t"]}),
            9,
        )
        .unwrap();
        assert_eq!((req.fields.len(), req.clear.len()), (0, 1));
    }

    #[test]
    fn parse_args_refuses_malformed_arguments() {
        for bad in [
            json!(null),
            json!({"title_id": 1, "clear": "subtitle", "sources": ["https://a.b"]}),
            json!({"title_id": 1, "fields": {}}),
            json!({"title_id": 1, "fields": [], "sources": ["https://a.b"]}),
            json!({"title_id": "1", "fields": {}, "sources": ["https://a.b"]}),
            json!({"title_id": 1, "fields": {}, "sources": ["https://a.b"], "extra": 1}),
        ] {
            assert!(
                matches!(
                    parse_args(bad.clone(), 1),
                    Err(ToolError::InvalidArguments(_))
                ),
                "{bad} should be refused"
            );
        }
    }

    #[test]
    fn schema_bounds_follow_the_service() {
        let s = ProposeTitleMetadata.input_schema();
        let f = &s["properties"]["fields"]["properties"];
        assert_eq!(f["title"]["maxLength"], 500);
        assert_eq!(f["subtitle"]["maxLength"], 500);
        assert_eq!(f["publisher"]["maxLength"], 255);
        assert_eq!(f["description"]["maxLength"], 10_000);
        assert_eq!(f["dewey_code"]["maxLength"], 32);
        assert_eq!(f["contributors"]["maxItems"], 50);
        let names: Vec<_> = f.as_object().unwrap().keys().cloned().collect();
        let mut expected: Vec<String> = crate::services::metadata_proposals::PROPOSABLE_FIELDS
            .iter()
            .map(|s| s.to_string())
            .collect();
        expected.sort();
        let mut names = names;
        names.sort();
        assert_eq!(names, expected);
    }
}
