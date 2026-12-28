use async_trait::async_trait;

use crate::models::media_type::MediaType;

use super::provider::{MetadataError, MetadataProvider, MetadataResult};

/// BnF (Bibliotheque nationale de France) metadata provider.
/// Uses the SRU (Search/Retrieve via URL) API with UNIMARC XML responses.
/// No API key required.
pub struct BnfProvider {
    client: reqwest::Client,
    base_url: String,
}

impl BnfProvider {
    pub fn new(client: reqwest::Client) -> Self {
        let base_url = std::env::var("BNF_API_BASE_URL")
            .unwrap_or_else(|_| "https://catalogue.bnf.fr/api/SRU".to_string());
        BnfProvider { client, base_url }
    }

    /// Create with a custom base URL (for testing with mock server).
    pub fn with_base_url(client: reqwest::Client, base_url: &str) -> Self {
        BnfProvider {
            client,
            base_url: base_url.to_string(),
        }
    }

    /// Parse UNIMARC XML response into MetadataResult.
    /// UNIMARC fields: 200$a = title, 200$e = subtitle, 200$f = first author statement,
    /// 700$a = author surname, 700$b = author forename,
    /// 210$c = publisher, 210$d = date, 101$a = language
    pub fn parse_sru_response(xml: &str) -> Option<MetadataResult> {
        // Check if we have any records
        if !xml.contains("<record>") && !xml.contains("<srw:record>") {
            return None;
        }

        // Extract author from 700 field (surname + forename)
        let surname = Self::extract_subfield(xml, "700", "a");
        let forename = Self::extract_subfield(xml, "700", "b");
        let mut authors = Vec::new();
        match (surname, forename) {
            (Some(s), Some(f)) => {
                let name = format!("{} {}", f.trim(), s.trim());
                let name = name.trim().to_string();
                if !name.is_empty() {
                    authors.push(name);
                }
            }
            (Some(s), None) => {
                let name = s.trim().to_string();
                if !name.is_empty() {
                    authors.push(name);
                }
            }
            _ => {
                // Fallback: 200$f (statement of responsibility), only when it is
                // plainly one name (story 23-1). A corporate entry (710 / 711)
                // means an organisation signs the book ("Larousse", "Guides
                // Michelin"), often under another form of its name; the
                // publisher (210 / 214 $c) is not an author either.
                let corporate = ["710", "711"]
                    .iter()
                    .any(|tag| Self::extract_subfield(xml, tag, "a").is_some());
                let publishers = ["210", "214"]
                    .iter()
                    .flat_map(|tag| super::marc::extract_subfields(xml, tag, "c"));
                if let Some(name) = Self::extract_subfield(xml, "200", "f")
                    .filter(|_| !corporate)
                    .and_then(|s| super::person_name::sole_name_of_statement(&s))
                    && !publishers.into_iter().any(|p| p.trim().to_lowercase() == name.to_lowercase())
                {
                    authors.push(name);
                }
            }
        }

        let title = Self::extract_subfield(xml, "200", "a");
        title.as_ref()?;

        // Page count from 215$a (physical description): "245 p.", "1 vol. (245 p.)",
        // "XII-245 p." — the parse is shared with the LoC 300$a (#495).
        let page_count = Self::extract_subfield(xml, "215", "a")
            .and_then(|desc| crate::metadata::marc::page_count_from_extent(&desc));

        Some(MetadataResult {
            title,
            subtitle: Self::extract_subfield(xml, "200", "e"),
            publisher: Self::extract_subfield(xml, "210", "c"),
            publication_date: Self::extract_subfield(xml, "210", "d"),
            language: Self::extract_subfield(xml, "101", "a")
                .and_then(|code| super::language::language_code(&code)),
            description: Self::extract_subfield(xml, "330", "a"),
            dewey_code: Self::extract_subfield(xml, "676", "a"),
            // #389 Palier 1 — UNIMARC pragmatic-subset zones. Note 200$f is
            // also read above as an author fallback; both uses coexist.
            statement_of_responsibility: Self::extract_subfield(xml, "200", "f"),
            edition_statement: Self::extract_subfield(xml, "205", "a"),
            collection_title: Self::extract_subfield(xml, "225", "a"),
            collection_number: Self::extract_subfield(xml, "225", "v"),
            general_note: Self::extract_subfield(xml, "300", "a"),
            original_title: Self::extract_subfield(xml, "500", "a"),
            authors,
            page_count,
            ..MetadataResult::default()
        })
    }

    /// Read a UNIMARC subfield.
    ///
    /// #439 — the implementation moved to `crate::metadata::marc` when the
    /// Library of Congress provider needed the identical traversal over MARC 21
    /// (Foundation Rule #1). Kept as a thin alias so the ~16 call sites below
    /// stay readable as `Self::extract_subfield(xml, "200", "f")`.
    fn extract_subfield(xml: &str, tag: &str, code: &str) -> Option<String> {
        crate::metadata::marc::extract_subfield(xml, tag, code)
    }

}

impl BnfProvider {
    /// What a magazine's record says of any of its issues (#828): its name
    /// and language, and its publisher when it only ever had one (the first
    /// listed may be a century old). The rest is the magazine's own: its
    /// date is the first issue's, its notes tell its history.
    fn parse_magazine(xml: &str) -> Option<MetadataResult> {
        let record = Self::parse_sru_response(xml)?;
        let publishers: usize = ["210", "214"]
            .iter()
            .map(|tag| super::marc::extract_subfields(xml, tag, "c").len())
            .sum();
        Some(MetadataResult {
            title: record.title,
            subtitle: record.subtitle,
            publisher: record.publisher.filter(|_| publishers == 1),
            language: record.language,
            ..MetadataResult::default()
        })
    }

    /// The first record whose `index` holds `code`, as the SRU answer's XML.
    async fn search(&self, index: &str, code: &str) -> Result<String, MetadataError> {
        // Keep letters and digits only, to prevent query injection
        let code: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let url = format!(
            "{}?version=1.2&operation=searchRetrieve&query={index}%20adj%20%22{code}%22&recordSchema=unimarcXchange&maximumRecords=1",
            self.base_url
        );

        tracing::debug!(%index, %code, provider = "BnF", "Looking up a code");

        let response = self
            .client
            .get(&url)
            .header("User-Agent", "mybibli/0.1.0")
            .send()
            .await
            .map_err(super::http::request_failed)?;

        if !response.status().is_success() {
            return Err(MetadataError::Network(format!(
                "BnF API returned status {}",
                response.status()
            )));
        }

        super::http::read_text(response).await
    }
}

#[async_trait]
impl MetadataProvider for BnfProvider {
    fn name(&self) -> &str {
        "BnF"
    }

    /// #439 — this provider serves structured MARC zones, so the chain's
    /// zone-completion pass may consult it.
    fn supplies_marc_zones(&self) -> bool {
        true
    }

    /// #495 — its zone path hits the same endpoint as its normal lookup, so a
    /// failed lookup in this run means the zone request would fail too.
    fn zones_share_lookup_endpoint(&self) -> bool {
        true
    }

    /// The BnF's UNIMARC zones already ride along with its normal lookup, so
    /// completion reuses it rather than issuing a second SRU request (#439).
    async fn lookup_marc_zones(&self, isbn: &str) -> Option<MetadataResult> {
        self.lookup_by_isbn(isbn).await.ok().flatten()
    }

    fn supports_media_type(&self, media_type: &MediaType) -> bool {
        matches!(
            media_type,
            MediaType::Book | MediaType::Bd | MediaType::Magazine
        )
    }

    async fn lookup_by_isbn(&self, isbn: &str) -> Result<Option<MetadataResult>, MetadataError> {
        let body = self.search("bib.isbn", isbn).await?;
        Ok(Self::parse_sru_response(&body))
    }

    fn supports_issn(&self) -> bool {
        true
    }

    async fn lookup_by_issn(&self, issn: &str) -> Result<Option<MetadataResult>, MetadataError> {
        let body = self.search("bib.issn", issn).await?;
        Ok(Self::parse_magazine(&body))
    }

    fn health_check_url(&self) -> Option<&str> {
        Some("https://catalogue.bnf.fr/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_magazine_record_gives_an_issue_only_what_all_issues_share() {
        let record = BnfProvider::parse_sru_response(SAMPLE_BNF_RESPONSE).unwrap();
        assert!(record.publication_date.is_some() && !record.authors.is_empty());
        let issue = BnfProvider::parse_magazine(SAMPLE_BNF_RESPONSE).unwrap();
        assert_eq!(issue.title.as_deref(), Some("L'Écume des jours"));
        assert_eq!(issue.publisher.as_deref(), Some("Gallimard"));
        assert_eq!(issue.language.as_deref(), Some("fr"));
        assert_eq!(issue.publication_date, None);
        assert!(issue.authors.is_empty() && issue.statement_of_responsibility.is_none());

        // Several publishers over the years (as for ISSN 0036-8369): none kept.
        let sold = SAMPLE_BNF_RESPONSE.replace(
            r#"<mxc:datafield tag="700""#,
            r#"<mxc:datafield tag="210" ind1="1" ind2=" "><mxc:subfield code="c">Another</mxc:subfield></mxc:datafield><mxc:datafield tag="700""#,
        );
        let issue = BnfProvider::parse_magazine(&sold).unwrap();
        assert_eq!(issue.publisher, None);
        assert!(issue.title.is_some());
    }

    const SAMPLE_BNF_RESPONSE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<srw:searchRetrieveResponse xmlns:srw="http://www.loc.gov/zing/srw/">
  <srw:numberOfRecords>1</srw:numberOfRecords>
  <srw:records>
    <srw:record>
      <srw:recordData>
        <mxc:record xmlns:mxc="info:lc/xmlns/marcxchange-v2">
          <mxc:datafield tag="101" ind1=" " ind2=" ">
            <mxc:subfield code="a">fre</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="200" ind1="1" ind2=" ">
            <mxc:subfield code="a">L'Écume des jours</mxc:subfield>
            <mxc:subfield code="e">roman</mxc:subfield>
            <mxc:subfield code="f">Boris Vian</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="210" ind1=" " ind2=" ">
            <mxc:subfield code="c">Gallimard</mxc:subfield>
            <mxc:subfield code="d">1947</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="700" ind1=" " ind2=" ">
            <mxc:subfield code="a">Vian</mxc:subfield>
            <mxc:subfield code="b">Boris</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="330" ind1=" " ind2=" ">
            <mxc:subfield code="a">A surrealist love story set in a dreamlike world.</mxc:subfield>
          </mxc:datafield>
        </mxc:record>
      </srw:recordData>
    </srw:record>
  </srw:records>
</srw:searchRetrieveResponse>"#;

    #[test]
    fn test_parse_sru_response_success() {
        let result = BnfProvider::parse_sru_response(SAMPLE_BNF_RESPONSE);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert_eq!(meta.title.as_deref(), Some("L'\u{c9}cume des jours"));
        assert_eq!(meta.subtitle.as_deref(), Some("roman"));
        assert_eq!(meta.publisher.as_deref(), Some("Gallimard"));
        assert_eq!(meta.publication_date.as_deref(), Some("1947"));
        assert_eq!(meta.language.as_deref(), Some("fr"), "#812: the MARC code `fre`");
        assert_eq!(meta.authors.len(), 1);
        assert_eq!(meta.authors[0], "Boris Vian");
        assert_eq!(
            meta.description.as_deref(),
            Some("A surrealist love story set in a dreamlike world.")
        );
    }

    #[test]
    fn test_parse_sru_response_empty() {
        let xml = r#"<?xml version="1.0"?>
<srw:searchRetrieveResponse xmlns:srw="http://www.loc.gov/zing/srw/">
  <srw:numberOfRecords>0</srw:numberOfRecords>
  <srw:records/>
</srw:searchRetrieveResponse>"#;
        let result = BnfProvider::parse_sru_response(xml);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_sru_response_no_author_700_fallback_200f() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test Title</subfield>
            <subfield code="f">Author Name</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert_eq!(meta.title.as_deref(), Some("Test Title"));
        assert_eq!(meta.authors, vec!["Author Name"]);
    }

    #[test]
    fn a_statement_naming_the_publisher_or_a_sentence_credits_nobody() {
        for (statement, publisher, extra) in [
            ("Larousse", "Larousse", ""),
            ("dessins de Seron", "Dupuis", ""),
            (
                "Guides Michelin",
                "Hachette",
                r#"<datafield tag="710" ind1=" " ind2=" "><subfield code="a">Manufacture française des pneumatiques Michelin</subfield></datafield>"#,
            ),
            (
                "Casterman",
                "Autre",
                r#"<datafield tag="214" ind1=" " ind2="0"><subfield code="c">Casterman</subfield></datafield>"#,
            ),
        ] {
            let xml = format!(
                r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test Title</subfield>
            <subfield code="f">{statement}</subfield>
          </datafield>
          <datafield tag="210" ind1=" " ind2=" "><subfield code="c">{publisher}</subfield></datafield>{extra}
        </record>"#
            );
            let meta = BnfProvider::parse_sru_response(&xml).unwrap();
            assert!(meta.authors.is_empty(), "{statement}: {:?}", meta.authors);
            assert_eq!(meta.statement_of_responsibility.as_deref(), Some(statement));
        }
    }

    #[test]
    fn test_bnf_provider_supports_media_types() {
        let provider = BnfProvider::new(reqwest::Client::new());
        assert!(provider.supports_media_type(&MediaType::Book));
        assert!(provider.supports_media_type(&MediaType::Bd));
        assert!(provider.supports_media_type(&MediaType::Magazine));
        assert!(!provider.supports_media_type(&MediaType::Cd));
        assert!(!provider.supports_media_type(&MediaType::Dvd));
    }

    #[test]
    fn test_bnf_provider_name() {
        let provider = BnfProvider::new(reqwest::Client::new());
        assert_eq!(provider.name(), "BnF");
    }

    #[test]
    fn test_parse_sru_response_minimal_title_only() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Minimal Title</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert_eq!(meta.title.as_deref(), Some("Minimal Title"));
        assert!(meta.authors.is_empty());
        assert!(meta.publisher.is_none());
    }

    #[test]
    fn test_parse_page_count_simple() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test</subfield>
          </datafield>
          <datafield tag="215" ind1=" " ind2=" ">
            <subfield code="a">245 p.</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml).unwrap();
        assert_eq!(result.page_count, Some(245));
    }

    #[test]
    fn test_parse_page_count_roman_prefix() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test</subfield>
          </datafield>
          <datafield tag="215" ind1=" " ind2=" ">
            <subfield code="a">XII-245 p.</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml).unwrap();
        assert_eq!(result.page_count, Some(245));
    }

    #[test]
    fn test_parse_page_count_volume_with_parens() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test</subfield>
          </datafield>
          <datafield tag="215" ind1=" " ind2=" ">
            <subfield code="a">1 vol. (320 p.)</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml).unwrap();
        assert_eq!(result.page_count, Some(320));
    }

    #[test]
    fn test_parse_sru_response_with_dewey_676a() {
        let xml = r#"<record>
          <mxc:datafield tag="200" ind1="1" ind2=" ">
            <mxc:subfield code="a">Test Title</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="676" ind1=" " ind2=" ">
            <mxc:subfield code="a">843.914</mxc:subfield>
            <mxc:subfield code="v">23</mxc:subfield>
            <mxc:subfield code="z">fre</mxc:subfield>
          </mxc:datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml).unwrap();
        assert_eq!(result.dewey_code.as_deref(), Some("843.914"));
    }

    #[test]
    fn test_parse_sru_response_without_dewey_returns_none() {
        let result = BnfProvider::parse_sru_response(SAMPLE_BNF_RESPONSE).unwrap();
        assert!(result.dewey_code.is_none());
    }

    #[test]
    fn test_parse_sru_response_unimarc_palier1_zones() {
        // #389 Palier 1 — 205$a, 225$a, 225$v, 300$a, 500$a plus 200$f
        // (statement of responsibility, which also feeds the author fallback).
        let xml = r#"<record>
          <mxc:datafield tag="200" ind1="1" ind2=" ">
            <mxc:subfield code="a">Fondation</mxc:subfield>
            <mxc:subfield code="f">Isaac Asimov ; traduit de l'anglais</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="205" ind1=" " ind2=" ">
            <mxc:subfield code="a">Nouvelle édition revue</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="225" ind1=" " ind2=" ">
            <mxc:subfield code="a">Folio SF</mxc:subfield>
            <mxc:subfield code="v">42</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="300" ind1=" " ind2=" ">
            <mxc:subfield code="a">Traduction de : Foundation</mxc:subfield>
          </mxc:datafield>
          <mxc:datafield tag="500" ind1="1" ind2=" ">
            <mxc:subfield code="a">Foundation</mxc:subfield>
          </mxc:datafield>
        </record>"#;
        let meta = BnfProvider::parse_sru_response(xml).unwrap();
        assert_eq!(meta.title.as_deref(), Some("Fondation"));
        assert_eq!(
            meta.statement_of_responsibility.as_deref(),
            Some("Isaac Asimov ; traduit de l'anglais")
        );
        assert_eq!(meta.edition_statement.as_deref(), Some("Nouvelle édition revue"));
        assert_eq!(meta.collection_title.as_deref(), Some("Folio SF"));
        assert_eq!(meta.collection_number.as_deref(), Some("42"));
        assert_eq!(
            meta.general_note.as_deref(),
            Some("Traduction de : Foundation")
        );
        assert_eq!(meta.original_title.as_deref(), Some("Foundation"));
        // 200$f still feeds the author fallback (no 700 field present), with
        // the name of its first part only (story 23-1).
        assert_eq!(meta.authors, vec!["Isaac Asimov"]);
    }

    #[test]
    fn test_parse_sru_response_without_palier1_zones_returns_none() {
        // The base sample has none of the Palier 1 zones except 200$f.
        let meta = BnfProvider::parse_sru_response(SAMPLE_BNF_RESPONSE).unwrap();
        assert!(meta.edition_statement.is_none());
        assert!(meta.collection_title.is_none());
        assert!(meta.collection_number.is_none());
        assert!(meta.general_note.is_none());
        assert!(meta.original_title.is_none());
        // 200$f IS present in the sample, so statement_of_responsibility carries it.
        assert_eq!(meta.statement_of_responsibility.as_deref(), Some("Boris Vian"));
    }

    #[test]
    fn test_parse_page_count_none_when_missing() {
        let xml = r#"<record>
          <datafield tag="200" ind1="1" ind2=" ">
            <subfield code="a">Test</subfield>
          </datafield>
        </record>"#;
        let result = BnfProvider::parse_sru_response(xml).unwrap();
        assert!(result.page_count.is_none());
    }
}
