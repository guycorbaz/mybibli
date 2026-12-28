use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::db::DbPool;
use crate::models::media_type::{CodeType, MediaType};
use crate::models::metadata_cache::MetadataCacheModel;

use super::provider::{MetadataError, MetadataResult, provider_slug};
use super::registry::ProviderRegistry;

/// CR #396 — per-provider timeout resolution for the chain.
/// `default_secs` carries the global scalar
/// (`AppSettings::metadata_chain_per_provider_timeout_secs`, v1.7.9 #334);
/// `overrides` maps provider slugs (see [`provider_slug`]) to a specific
/// value set from /admin > System. A provider absent from the map uses
/// the default.
#[derive(Debug, Clone, Default)]
pub struct ProviderTimeouts {
    pub default_secs: u64,
    pub overrides: HashMap<String, u64>,
}

impl ProviderTimeouts {
    /// Uniform timeouts — no overrides. The pre-#396 behavior.
    pub fn uniform(secs: u64) -> Self {
        ProviderTimeouts {
            default_secs: secs,
            overrides: HashMap::new(),
        }
    }

    /// Effective timeout (seconds) for the named provider.
    pub fn for_provider(&self, provider_name: &str) -> u64 {
        self.overrides
            .get(&provider_slug(provider_name))
            .copied()
            .unwrap_or(self.default_secs)
    }
}

/// #419 — result of a chain run plus the throttle signal the bulk
/// cover-refetch loop retries on. `throttled` is true when at least one
/// provider answered 429/503 during the run — only meaningful for
/// retry decisions when `result` is `None` (a successful result from a
/// later provider supersedes an earlier throttle).
#[derive(Debug, Default)]
pub struct ChainOutcome {
    pub result: Option<MetadataResult>,
    pub throttled: bool,
    /// #202 — `MetadataProvider::name()` of the provider that actually
    /// answered, verbatim. `None` in three distinct situations that the
    /// caller must NOT conflate:
    ///
    /// - the chain found nothing (`result` is `None` too);
    /// - the answer came from `metadata_cache`, which stores the merged
    ///   payload without provenance — the winning provider is genuinely
    ///   unknown on that path;
    /// - the zone-completion pass contributed fields from a later provider.
    ///   The name recorded is the provider that produced the base record, not
    ///   every provider that touched it; a title is attributed to one source.
    ///
    /// Because a cache hit yields `None` on an otherwise successful run, a
    /// caller persisting this MUST leave a previously-recorded source alone
    /// rather than overwrite it with NULL. See
    /// `TitleModel::update_from_metadata`.
    pub source: Option<String>,
    /// #202 tier 2 — one entry per provider actually consulted, in chain
    /// order. Empty on a cache hit (no provider was asked) and when the media
    /// type has no chain at all; a caller must therefore treat "empty" as "no
    /// diagnosis available", never as "nobody was asked and nothing exists".
    pub attempts: Vec<ProviderAttempt>,
}

/// #202 tier 2 — why one provider did not answer.
///
/// The chain has always distinguished these cases; until now it discarded
/// them into the log and kept a single `throttled: bool`. Keeping them lets
/// a librarian facing an empty record be told which of two very different
/// things happened: nobody holds this title (nothing to do), or the chain
/// never got a fair answer (retry, or set a key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttemptOutcome {
    /// Answered with a record. Terminal — later providers are not consulted.
    Answered,
    /// Searched and holds nothing. The honest "this catalogue does not have
    /// your book" — retrying will not change it.
    NoResult,
    /// HTTP 429. Transient; worth retrying later.
    RateLimited,
    /// HTTP 503. Transient; worth retrying later.
    Unavailable,
    /// Needs an API key and none is set. Fixed from /admin > System, not by
    /// retrying.
    NotConfigured,
    /// Network or parse failure, message kept for the log-minded reader.
    Failed(String),
    /// Exceeded its per-provider budget. Distinct from `Failed`: the provider
    /// may be healthy and merely slow, and the budget is admin-tunable.
    TimedOut { after_secs: u64 },
}

/// #202 tier 2 — one provider's turn in the chain.
#[derive(Debug, Clone)]
pub struct ProviderAttempt {
    pub provider: String,
    pub outcome: AttemptOutcome,
    pub duration_ms: u64,
}

impl ProviderAttempt {
    /// True when the outcome means "ask again later" rather than "this
    /// catalogue does not hold it". Drives the retry hint in the UI.
    pub fn is_worth_retrying(&self) -> bool {
        matches!(
            self.outcome,
            AttemptOutcome::RateLimited
                | AttemptOutcome::Unavailable
                | AttemptOutcome::TimedOut { .. }
                | AttemptOutcome::Failed(_)
        )
    }
}

/// Executes metadata lookups through a chain of providers with fallback.
pub struct ChainExecutor;

impl ChainExecutor {
    /// Execute the provider chain for the given code and media type.
    ///
    /// 1. Check cache first (returns immediately on hit)
    /// 2. Iterate providers in priority order with per-provider timeout
    /// 3. Call appropriate lookup method based on code_type (isbn vs upc)
    /// 4. Cache first successful result
    /// 5. Return None if all providers fail/return nothing
    ///
    /// Thin wrapper over [`Self::execute_detailed`] for call sites that
    /// don't care about the throttle signal.
    pub async fn execute(
        registry: &ProviderRegistry,
        pool: &DbPool,
        code: &str,
        code_type: &CodeType,
        media_type: &MediaType,
        timeout_secs: u64,
        per_provider_timeouts: &ProviderTimeouts,
    ) -> Option<MetadataResult> {
        Self::execute_detailed(
            registry,
            pool,
            code,
            code_type,
            media_type,
            timeout_secs,
            per_provider_timeouts,
        )
        .await
        .result
    }

    /// #419 — same as [`Self::execute`] but also reports whether any
    /// provider answered with a transient throttle (429/503) during the
    /// run, so the bulk cover-refetch loop can back off and retry
    /// instead of writing the title off as "no cover exists".
    pub async fn execute_detailed(
        registry: &ProviderRegistry,
        pool: &DbPool,
        code: &str,
        code_type: &CodeType,
        media_type: &MediaType,
        timeout_secs: u64,
        per_provider_timeouts: &ProviderTimeouts,
    ) -> ChainOutcome {
        tracing::info!(code = %code, code_type = %code_type, media_type = %media_type, "Starting metadata chain");

        // 1. Check cache first
        match MetadataCacheModel::find_by_isbn(pool, code).await {
            Ok(Some(cached)) => {
                tracing::info!(code = %code, "Metadata chain: cache hit");
                return ChainOutcome {
                    result: Some(cached),
                    throttled: false,
                    // #202 — the cache stores the merged payload without
                    // provenance, so the source is unknown here, NOT absent.
                    source: None,
                    // No provider was consulted, so there is nothing to
                    // diagnose. Deliberately not a synthetic "everything
                    // succeeded" list.
                    attempts: Vec::new(),
                };
            }
            Ok(None) => {
                tracing::debug!(code = %code, "Metadata chain: cache miss");
            }
            Err(e) => {
                tracing::warn!(code = %code, error = %e, "Cache lookup failed, continuing to providers");
            }
        }

        // 2. Run provider chain with global timeout
        let chain = registry.chain_for(media_type);
        if chain.is_empty() {
            tracing::info!(code = %code, media_type = %media_type, "No providers for media type");
            return ChainOutcome::default();
        }

        // #419 — set as soon as any provider answers 429/503; survives
        // the global-timeout Err arm because it lives outside the
        // timed future.
        let mut throttled = false;
        // #202 tier 2 — accumulated inside the timed future but declared
        // outside it, for the same reason as `throttled`: a global timeout
        // discards the future's value, and the attempts made before the
        // deadline are exactly what the user needs to see in that case.
        let mut attempts: Vec<ProviderAttempt> = Vec::new();
        let global_timeout = Duration::from_secs(timeout_secs);
        let chain_result = tokio::time::timeout(global_timeout, async {
            for provider in &chain {
                if *code_type == CodeType::Issn && !provider.supports_issn() {
                    continue;
                }
                let provider_name = provider.name();
                let start = Instant::now();

                // Acquire rate limiter if provider has one (proactive rate limiting)
                if let Some(limiter) = provider.rate_limiter() {
                    limiter.acquire().await;
                }

                let provider_timeout_secs = per_provider_timeouts.for_provider(provider_name);
                let per_provider_timeout = Duration::from_secs(provider_timeout_secs);
                let lookup_future = match code_type {
                    CodeType::Upc => provider.lookup_by_upc(code),
                    CodeType::Isbn => provider.lookup_by_isbn(code),
                    CodeType::Issn => provider.lookup_by_issn(code),
                };
                let result = tokio::time::timeout(per_provider_timeout, lookup_future).await;

                let duration_ms = start.elapsed().as_millis();

                match result {
                    Ok(Ok(Some(metadata))) => {
                        tracing::info!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            "Provider returned result"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::Answered,
                            duration_ms: duration_ms as u64,
                        });

                        // #23 sub-item 7 — drop empty-string fields
                        // before the downstream merge sees them. A
                        // `Some("")` from a sloppy upstream response
                        // would otherwise displace a real value via
                        // COALESCE / `manually_edited_fields` updates.
                        let mut winner = metadata.normalize_empty_strings();

                        // #439 — zone-completion pass. The chain otherwise
                        // stops at the first provider that answers, which
                        // leaves a title described by BnF permanently missing
                        // the zones BnF does not carry (and vice versa for an
                        // anglophone title answered by Google Books before LoC
                        // is ever reached). Consult the REMAINING providers for
                        // the six UNIMARC-aligned zones only, first-source-wins,
                        // and stop as soon as all six are filled.
                        //
                        // Deliberately narrow: no other field is merged, so a
                        // record's title / authors / cover still come from one
                        // provider and cannot become a chimera. Runs inside the
                        // global timeout, so a slow completion cannot extend the
                        // overall budget.
                        // Zones are looked up by ISBN: none for a magazine (#828).
                        if *code_type != CodeType::Issn && winner.has_missing_unimarc_zones() {
                            let already_used = provider_name;
                            for filler in &chain {
                                if filler.name() == already_used || !filler.supplies_marc_zones() {
                                    continue;
                                }
                                // #495 — don't re-ask a provider whose primary
                                // lookup just FAILED against the same endpoint
                                // (a Cloudflare challenge, a throttle, a
                                // timeout would only repeat; a transport
                                // failure would burn another retry loop out of
                                // the global budget). A miss is not skipped:
                                // see `zones_share_lookup_endpoint`.
                                let failed_this_run = filler.zones_share_lookup_endpoint()
                                    && attempts.iter().any(|a| {
                                        a.provider == filler.name()
                                            && !matches!(
                                                a.outcome,
                                                AttemptOutcome::Answered
                                                    | AttemptOutcome::NoResult
                                                    | AttemptOutcome::NotConfigured
                                            )
                                    });
                                if failed_this_run {
                                    continue;
                                }
                                if !winner.has_missing_unimarc_zones() {
                                    break;
                                }
                                if let Some(limiter) = filler.rate_limiter() {
                                    limiter.acquire().await;
                                }
                                let filler_timeout = Duration::from_secs(
                                    per_provider_timeouts.for_provider(filler.name()),
                                );
                                // #439 — the dedicated zone entry point, not
                                // `lookup_by_isbn`: a provider may hold zones
                                // its normal lookup does not surface (K10plus,
                                // whose lookup is inert; a LoC record without
                                // 245$a, which is no usable primary result).
                                // Routing completion through the normal
                                // lookup would discard those zones.
                                let fut = filler.lookup_marc_zones(code);
                                if let Ok(Some(extra)) =
                                    tokio::time::timeout(filler_timeout, fut).await
                                {
                                    let extra = extra.normalize_empty_strings();
                                    let before = winner.filled_unimarc_zone_count();
                                    winner.fill_unimarc_zones_from(&extra);
                                    let gained = winner.filled_unimarc_zone_count() - before;
                                    // Log on any gain, not only when all six
                                    // end up filled: 490 and 240 are absent
                                    // from most records, so "all six" almost
                                    // never happens and a completion-only log
                                    // gated on it would be silent in practice.
                                    // Production backfills are audited from the
                                    // log file (#434), so a pass that
                                    // contributed must say so.
                                    if gained > 0 {
                                        tracing::info!(
                                            code = %code,
                                            filler = filler.name(),
                                            zones_gained = gained,
                                            zones_filled_total = winner.filled_unimarc_zone_count(),
                                            "Zone completion contributed UNIMARC zones"
                                        );
                                    }
                                }
                            }
                        }

                        return Some((provider_name.to_string(), winner));
                    }
                    Ok(Ok(None)) => {
                        tracing::info!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            "Provider returned no result"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::NoResult,
                            duration_ms: duration_ms as u64,
                        });

                    }
                    Ok(Err(MetadataError::RateLimited)) => {
                        // #23 — structured rate-limit match. Was
                        // `err_str.contains("429")` which drifts the
                        // moment a provider changes its error message;
                        // now we read the typed variant straight off the
                        // provider's return.
                        throttled = true;
                        tracing::warn!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            "Provider rate limited (HTTP 429), skipping"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::RateLimited,
                            duration_ms: duration_ms as u64,
                        });

                    }
                    Ok(Err(MetadataError::Unavailable)) => {
                        // #419 — Google Books answers burst load with
                        // 503 storms; same skip-to-next-provider flow as
                        // 429, but the typed signal lets the bulk
                        // refetch loop back off and retry the title.
                        throttled = true;
                        tracing::warn!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            "Provider temporarily unavailable (HTTP 503), skipping"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::Unavailable,
                            duration_ms: duration_ms as u64,
                        });

                    }
                    Ok(Err(MetadataError::NotConfigured)) => {
                        // #202 tier 2 — not a failure of the provider, and not
                        // a miss either: nothing was asked. Logged at info,
                        // because on a household install several keyed
                        // providers are legitimately unconfigured forever and
                        // a warn per scan would be noise.
                        tracing::info!(
                            code = %code,
                            provider = provider_name,
                            "Provider skipped: no API key configured"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::NotConfigured,
                            duration_ms: duration_ms as u64,
                        });
                    }
                    Ok(Err(e)) => {
                        tracing::warn!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            error = %e,
                            "Provider failed"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::Failed(e.to_string()),
                            duration_ms: duration_ms as u64,
                        });
                    }
                    Err(_) => {
                        tracing::warn!(
                            code = %code,
                            provider = provider_name,
                            duration_ms = duration_ms,
                            timeout_secs = provider_timeout_secs,
                            "Provider timed out"
                        );
                        attempts.push(ProviderAttempt {
                            provider: provider_name.to_string(),
                            outcome: AttemptOutcome::TimedOut {
                                after_secs: provider_timeout_secs,
                            },
                            duration_ms: duration_ms as u64,
                        });
                    }
                }
            }
            None
        })
        .await;

        let (result, source) = match chain_result {
            Ok(Some((winning_provider, metadata))) => {
                // Cache the successful result
                match serde_json::to_value(&metadata) {
                    Ok(json) => {
                        if let Err(e) = MetadataCacheModel::upsert(pool, code, &json).await {
                            tracing::warn!(code = %code, error = %e, "Failed to cache metadata");
                        }
                    }
                    Err(e) => {
                        tracing::warn!(code = %code, error = %e, "Failed to serialize metadata for cache");
                    }
                }
                tracing::info!(
                    code = %code,
                    provider = %winning_provider,
                    "Metadata chain completed with result"
                );
                (Some(metadata), Some(winning_provider))
            }
            Ok(None) => {
                tracing::info!(code = %code, "Metadata chain exhausted, no result");
                (None, None)
            }
            Err(_) => {
                tracing::warn!(code = %code, timeout_secs = timeout_secs, "Metadata chain global timeout");
                (None, None)
            }
        };

        ChainOutcome { result, throttled, source, attempts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::provider::{MetadataError, MetadataProvider};
    use async_trait::async_trait;

    struct SuccessProvider {
        name: &'static str,
    }

    #[async_trait]
    impl MetadataProvider for SuccessProvider {
        fn name(&self) -> &str {
            self.name
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(Some(MetadataResult {
                title: Some("Test Title".to_string()),
                ..MetadataResult::default()
            }))
        }
    }

    /// #439 — a national-library-style provider that answers with a partial set
    /// of MARC zones. Used to exercise the zone-completion pass.
    struct ZoneProvider {
        name: &'static str,
        title: Option<&'static str>,
        sor: Option<&'static str>,
        edition: Option<&'static str>,
        note: Option<&'static str>,
    }

    #[async_trait]
    impl MetadataProvider for ZoneProvider {
        fn name(&self) -> &str {
            self.name
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        fn supplies_marc_zones(&self) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(Some(MetadataResult {
                title: self.title.map(str::to_string),
                statement_of_responsibility: self.sor.map(str::to_string),
                edition_statement: self.edition.map(str::to_string),
                general_note: self.note.map(str::to_string),
                ..MetadataResult::default()
            }))
        }
        async fn lookup_marc_zones(&self, isbn: &str) -> Option<MetadataResult> {
            self.lookup_by_isbn(isbn).await.ok().flatten()
        }
    }

    /// A provider that answers but carries no MARC zones — the chain must never
    /// consult it during zone completion, however many zones are still empty.
    struct FlatCountingProvider {
        calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    #[async_trait]
    impl MetadataProvider for FlatCountingProvider {
        fn name(&self) -> &str {
            "flat_counting"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            self.calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Some(MetadataResult {
                title: Some("Flat".to_string()),
                ..MetadataResult::default()
            }))
        }
    }

    /// #439 — a provider whose primary lookup finds nothing but whose MARC
    /// catalogue does hold the record: zones behind a different call than the
    /// primary lookup (the K10plus shape; the Library of Congress had it too
    /// until #495).
    struct ZonesOnlyOnSruProvider;

    #[async_trait]
    impl MetadataProvider for ZonesOnlyOnSruProvider {
        fn name(&self) -> &str {
            "zones_only_on_sru"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        fn supplies_marc_zones(&self) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(None)
        }
        async fn lookup_marc_zones(&self, _isbn: &str) -> Option<MetadataResult> {
            Some(MetadataResult {
                edition_statement: Some("Reprint.".to_string()),
                ..MetadataResult::default()
            })
        }
    }

    /// #495 — counts zone-completion calls; its primary lookup either fails
    /// or misses, and `zones_share_lookup_endpoint` is configurable.
    struct SettledZoneProvider {
        fail: bool,
        shared_endpoint: bool,
        zone_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    #[async_trait]
    impl MetadataProvider for SettledZoneProvider {
        fn name(&self) -> &str {
            "settled_zone_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        fn supplies_marc_zones(&self) -> bool {
            true
        }
        fn zones_share_lookup_endpoint(&self) -> bool {
            self.shared_endpoint
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            if self.fail {
                Err(MetadataError::Network("challenge".to_string()))
            } else {
                Ok(None)
            }
        }
        async fn lookup_marc_zones(&self, _isbn: &str) -> Option<MetadataResult> {
            self.zone_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(MetadataResult {
                edition_statement: Some("From the second ask".to_string()),
                ..MetadataResult::default()
            })
        }
    }

    struct FailProvider;

    #[async_trait]
    impl MetadataProvider for FailProvider {
        fn name(&self) -> &str {
            "fail_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Err(MetadataError::Network("connection refused".to_string()))
        }
    }

    struct EmptyProvider;

    #[async_trait]
    impl MetadataProvider for EmptyProvider {
        fn name(&self) -> &str {
            "empty_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(None)
        }
    }

    struct SlowProvider;

    #[async_trait]
    impl MetadataProvider for SlowProvider {
        fn name(&self) -> &str {
            "slow_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            tokio::time::sleep(Duration::from_secs(10)).await;
            Ok(Some(MetadataResult {
                title: Some("Slow Result".to_string()),
                ..MetadataResult::default()
            }))
        }
    }

    struct RateLimitProvider;

    #[async_trait]
    impl MetadataProvider for RateLimitProvider {
        fn name(&self) -> &str {
            "rate_limit_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Err(MetadataError::RateLimited)
        }
    }

    struct UnavailableProvider;

    #[async_trait]
    impl MetadataProvider for UnavailableProvider {
        fn name(&self) -> &str {
            "unavailable_provider"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Err(MetadataError::Unavailable)
        }
    }

    // ─── #419 — ChainOutcome.throttled propagation ────────────────

    /// A chain that comes back empty-handed after a 503 storm must
    /// carry `throttled = true` so the bulk refetch loop retries the
    /// title instead of writing it off as "no cover exists".
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_throttled_true_when_503_and_no_result(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(UnavailableProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990013",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert!(outcome.result.is_none());
        assert!(outcome.throttled, "503 with no fallback result must set throttled");
    }

    /// Only answers an ISSN, as the BnF's ISSN index does.
    struct IssnProvider;

    #[async_trait]
    impl MetadataProvider for IssnProvider {
        fn name(&self) -> &str {
            "issn_only"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        fn supports_issn(&self) -> bool {
            true
        }
        async fn lookup_by_isbn(&self, _isbn: &str) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(None)
        }
        async fn lookup_by_issn(&self, _issn: &str) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(Some(MetadataResult {
                title: Some("Magazine".to_string()),
                ..MetadataResult::default()
            }))
        }
    }

    /// #828 — an ISSN goes to the ISSN lookup; a provider without one is not
    /// asked, and not reported as having searched.
    #[sqlx::test(migrations = "./migrations")]
    async fn an_issn_only_goes_to_providers_that_look_it_up(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SuccessProvider { name: "isbn_only" }));
        registry.register(Box::new(IssnProvider));
        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "03785955",
            &CodeType::Issn,
            &MediaType::Magazine,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert_eq!(outcome.result.unwrap().title.as_deref(), Some("Magazine"));
        let asked: Vec<&str> = outcome.attempts.iter().map(|a| a.provider.as_str()).collect();
        assert_eq!(asked, ["issn_only"]);
    }

    // ─── #202 — winning-provider provenance ────────────────────────

    /// The chain must name the provider that actually answered, so the title
    /// can carry a source badge.
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_reports_the_winning_provider(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(EmptyProvider));
        registry.register(Box::new(SuccessProvider {
            name: "google_books",
        }));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990051",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;

        assert!(outcome.result.is_some());
        assert_eq!(
            outcome.source.as_deref(),
            Some("google_books"),
            "the source must be the provider that answered, not the first one tried"
        );
    }

    /// No result means no provenance — the two must stay consistent, otherwise
    /// a title with no metadata could still be badged with a source.
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_reports_no_source_when_nothing_answered(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(EmptyProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990062",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;

        assert!(outcome.result.is_none());
        assert_eq!(outcome.source, None);
    }

    /// A cache hit resolves the metadata but cannot name a provider: the cache
    /// row stores the merged payload without provenance.
    ///
    /// This is the case the persistence layer must not misread. If the caller
    /// wrote `source` unconditionally, a re-fetch that hits the cache would
    /// erase the badge earned on the first run — which is why
    /// `record_metadata_source` is only called for `Some`.
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_reports_no_source_on_a_cache_hit(pool: sqlx::Pool<sqlx::MySql>) {
        const CODE: &str = "9799999990073";
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SuccessProvider { name: "BnF" }));

        // First run populates the cache and names the provider.
        let first = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            CODE,
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert_eq!(first.source.as_deref(), Some("BnF"));

        // Second run short-circuits on the cache: same metadata, no provenance.
        let second = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            CODE,
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert!(second.result.is_some(), "the cache must still serve the result");
        assert_eq!(
            second.source, None,
            "a cache hit has no provenance to report"
        );
    }

    /// 429 sets the flag through the same path.
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_throttled_true_when_429_and_no_result(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(RateLimitProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990020",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert!(outcome.result.is_none());
        assert!(outcome.throttled);
    }

    /// A genuinely empty chain (providers answer, nothing found) is
    /// NOT throttled — the bulk loop must not retry it.
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_not_throttled_on_genuine_no_result(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(EmptyProvider));
        registry.register(Box::new(FailProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990037",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert!(outcome.result.is_none());
        assert!(
            !outcome.throttled,
            "no-result + generic network error must not classify as throttle"
        );
    }

    /// A later provider's success supersedes an earlier throttle: the
    /// result lands AND the flag still reports the 503 (callers only
    /// consult it when result is None).
    #[sqlx::test(migrations = "./migrations")]
    async fn execute_detailed_success_after_throttle_returns_result(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(UnavailableProvider));
        registry.register(Box::new(SuccessProvider { name: "fallback" }));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990044",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;
        assert_eq!(
            outcome.result.and_then(|m| m.title).as_deref(),
            Some("Test Title")
        );
    }

    // ─── CR #396 — ProviderTimeouts resolution ────────────────────

    #[test]
    fn provider_timeouts_default_when_no_override() {
        let timeouts = ProviderTimeouts::uniform(5);
        assert_eq!(timeouts.for_provider("BnF"), 5);
        assert_eq!(timeouts.for_provider("google_books"), 5);
    }

    #[test]
    fn provider_timeouts_override_wins_and_resolves_via_slug() {
        let mut timeouts = ProviderTimeouts::uniform(5);
        timeouts.overrides.insert("bnf".to_string(), 12);
        timeouts
            .overrides
            .insert("library_of_congress".to_string(), 3);
        // Display names resolve through provider_slug to the override.
        assert_eq!(timeouts.for_provider("BnF"), 12);
        assert_eq!(timeouts.for_provider("Library of Congress"), 3);
        // Untouched providers keep the default.
        assert_eq!(timeouts.for_provider("open_library"), 5);
    }

    #[tokio::test]
    async fn per_provider_override_timeout_skips_slow_provider() {
        // SlowProvider sleeps 10 s; with a sub-second override it is
        // skipped and the chain falls through to the fast provider.
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SlowProvider));
        registry.register(Box::new(SuccessProvider { name: "fast" }));

        let mut timeouts = ProviderTimeouts::uniform(60);
        timeouts
            .overrides
            .insert(provider_slug("slow_provider"), 1);

        let chain = registry.chain_for(&MediaType::Book);
        let mut result = None;
        for provider in &chain {
            // Millisecond-scale stand-in for the second-scale resolution
            // ChainExecutor::execute performs — same for_provider call.
            let per_provider = Duration::from_millis(timeouts.for_provider(provider.name()) * 100);
            match tokio::time::timeout(per_provider, provider.lookup_by_isbn("123")).await {
                Ok(Ok(Some(meta))) => {
                    result = Some(meta);
                    break;
                }
                _ => continue,
            }
        }
        assert!(result.is_some());
        assert_eq!(result.unwrap().title.as_deref(), Some("Test Title"));
    }

    #[test]
    fn test_chain_fallback_logic() {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(FailProvider));
        registry.register(Box::new(EmptyProvider));
        registry.register(Box::new(SuccessProvider { name: "success" }));

        let chain = registry.chain_for(&MediaType::Book);
        assert_eq!(chain.len(), 3);
        assert_eq!(chain[0].name(), "fail_provider");
        assert_eq!(chain[1].name(), "empty_provider");
        assert_eq!(chain[2].name(), "success");
    }

    #[tokio::test]
    async fn test_chain_fallback_on_failure_returns_next_success() {
        // fail -> empty -> success: should return success result
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(FailProvider));
        registry.register(Box::new(EmptyProvider));
        registry.register(Box::new(SuccessProvider { name: "success" }));

        // No DB pool available in unit tests, so we test the provider iteration
        // logic by calling providers directly in the same order ChainExecutor would
        let chain = registry.chain_for(&MediaType::Book);
        let mut result = None;
        for provider in &chain {
            match provider.lookup_by_isbn("1234567890123").await {
                Ok(Some(meta)) => {
                    result = Some(meta);
                    break;
                }
                Ok(None) | Err(_) => continue,
            }
        }
        assert!(result.is_some());
        assert_eq!(result.unwrap().title.as_deref(), Some("Test Title"));
    }

    #[tokio::test]
    async fn test_per_provider_timeout_triggers_fallback() {
        // slow (>5s) -> success: per-provider timeout should skip slow, return success
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SlowProvider));
        registry.register(Box::new(SuccessProvider { name: "fast" }));

        let chain = registry.chain_for(&MediaType::Book);
        let mut result = None;
        for provider in &chain {
            let per_provider = Duration::from_millis(100); // short timeout for test
            match tokio::time::timeout(per_provider, provider.lookup_by_isbn("123")).await {
                Ok(Ok(Some(meta))) => {
                    result = Some(meta);
                    break;
                }
                _ => continue,
            }
        }
        assert!(result.is_some());
        assert_eq!(result.unwrap().title.as_deref(), Some("Test Title"));
    }

    #[tokio::test]
    async fn test_global_timeout_aborts_chain() {
        // Two slow providers, global timeout short: should return None
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SlowProvider));
        registry.register(Box::new(SlowProvider));

        let chain = registry.chain_for(&MediaType::Book);
        let global_timeout = Duration::from_millis(100);
        let chain_result = tokio::time::timeout(global_timeout, async {
            for provider in &chain {
                let per_provider = Duration::from_secs(5);
                match tokio::time::timeout(per_provider, provider.lookup_by_isbn("123")).await {
                    Ok(Ok(Some(meta))) => return Some(meta),
                    _ => continue,
                }
            }
            None
        })
        .await;

        // Global timeout fires => Err, meaning no result
        assert!(chain_result.is_err());
    }

    #[tokio::test]
    async fn test_rate_limit_skip_to_next_provider() {
        // rate_limit -> success: 429 should be treated as failure, fallback to next
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(RateLimitProvider));
        registry.register(Box::new(SuccessProvider { name: "fallback" }));

        let chain = registry.chain_for(&MediaType::Book);
        let mut result = None;
        for provider in &chain {
            match provider.lookup_by_isbn("123").await {
                Ok(Some(meta)) => {
                    result = Some(meta);
                    break;
                }
                Ok(None) | Err(_) => continue,
            }
        }
        assert!(result.is_some());
        assert_eq!(result.unwrap().title.as_deref(), Some("Test Title"));
    }

    /// Provider that only responds to lookup_by_upc (returns None for ISBN).
    struct UpcOnlyProvider;

    #[async_trait]
    impl MetadataProvider for UpcOnlyProvider {
        fn name(&self) -> &str {
            "upc_only"
        }
        fn supports_media_type(&self, _media_type: &MediaType) -> bool {
            true
        }
        async fn lookup_by_isbn(
            &self,
            _isbn: &str,
        ) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(None) // ISBN lookup returns nothing
        }
        async fn lookup_by_upc(&self, _upc: &str) -> Result<Option<MetadataResult>, MetadataError> {
            Ok(Some(MetadataResult {
                title: Some("UPC Result".to_string()),
                ..MetadataResult::default()
            }))
        }
    }

    #[tokio::test]
    async fn test_upc_code_type_calls_lookup_by_upc() {
        // UpcOnlyProvider returns None for ISBN, Some for UPC
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(UpcOnlyProvider));

        let chain = registry.chain_for(&MediaType::Cd);
        let code_type = CodeType::Upc;

        let mut result = None;
        for provider in &chain {
            let lookup = match code_type {
                CodeType::Upc => provider.lookup_by_upc("0093624738626").await,
                CodeType::Isbn | CodeType::Issn => provider.lookup_by_isbn("0093624738626").await,
            };
            if let Ok(Some(meta)) = lookup {
                result = Some(meta);
                break;
            }
        }
        assert!(result.is_some());
        assert_eq!(result.unwrap().title.as_deref(), Some("UPC Result"));
    }

    #[tokio::test]
    async fn test_isbn_code_type_calls_lookup_by_isbn() {
        // UpcOnlyProvider returns None for ISBN — so ISBN code_type should get None
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(UpcOnlyProvider));

        let chain = registry.chain_for(&MediaType::Book);
        let code_type = CodeType::Isbn;

        let mut result = None;
        for provider in &chain {
            let lookup = match code_type {
                CodeType::Upc => provider.lookup_by_upc("9782070360246").await,
                CodeType::Isbn | CodeType::Issn => provider.lookup_by_isbn("9782070360246").await,
            };
            if let Ok(Some(meta)) = lookup {
                result = Some(meta);
                break;
            }
        }
        // UpcOnlyProvider returns None for ISBN lookup
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_all_providers_fail_returns_none() {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(FailProvider));
        registry.register(Box::new(EmptyProvider));

        let chain = registry.chain_for(&MediaType::Book);
        let mut result = None;
        for provider in &chain {
            match provider.lookup_by_isbn("123").await {
                Ok(Some(meta)) => {
                    result = Some(meta);
                    break;
                }
                Ok(None) | Err(_) => continue,
            }
        }
        assert!(result.is_none());
    }

    // ─── #439 — zone completion across providers ──────────────────────

    /// The chain stops at the first provider that answers. Before #439 that
    /// left a title described by the leading provider permanently missing any
    /// zone that provider does not carry. The completion pass fills the gaps
    /// from later MARC-capable providers, first-source-wins.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_fills_gaps_from_a_later_marc_provider(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let mut registry = ProviderRegistry::new();
        // First answers with a title + statement of responsibility only.
        registry.register(Box::new(ZoneProvider {
            name: "first_library",
            title: Some("Le petit prince"),
            sor: Some("Antoine de Saint-Exupéry"),
            edition: None,
            note: None,
        }));
        // Second carries an edition statement and a note the first lacks, and a
        // COMPETING statement of responsibility that must NOT win.
        registry.register(Box::new(ZoneProvider {
            name: "second_library",
            title: Some("Ignored title"),
            sor: Some("SHOULD NOT WIN"),
            edition: Some("2e édition"),
            note: Some("Fac-similé"),
        }));

        let result = ChainExecutor::execute(
            &registry,
            &pool,
            "9782070360246",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await
        .expect("the first provider answers");

        assert_eq!(
            result.title.as_deref(),
            Some("Le petit prince"),
            "non-zone fields must come from the winning provider alone"
        );
        assert_eq!(
            result.statement_of_responsibility.as_deref(),
            Some("Antoine de Saint-Exupéry"),
            "first source wins on a contested zone"
        );
        assert_eq!(
            result.edition_statement.as_deref(),
            Some("2e édition"),
            "an empty zone must be completed from the later provider"
        );
        assert_eq!(result.general_note.as_deref(), Some("Fac-similé"));
    }

    /// The completion pass must never sweep providers that carry no zones.
    /// `has_missing_unimarc_zones` is true whenever ANY of the six is empty,
    /// and 490/240 are legitimately absent from most records — so without the
    /// `supplies_marc_zones` gate this would fire on nearly every lookup and
    /// turn each scan into a full-chain sweep.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_skips_providers_without_marc_zones(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(ZoneProvider {
            name: "first_library",
            title: Some("Only title"),
            sor: None,
            edition: None,
            note: None,
        }));
        registry.register(Box::new(FlatCountingProvider {
            calls: calls.clone(),
        }));

        let result = ChainExecutor::execute(
            &registry,
            &pool,
            "9782070360246",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await
        .unwrap();

        assert_eq!(result.title.as_deref(), Some("Only title"));
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "a provider that carries no MARC zones must not be consulted for them"
        );
    }

    /// Completion must go through `lookup_marc_zones`, not `lookup_by_isbn`.
    /// Routing it through the normal lookup would discard the zones of any
    /// provider that vetoes itself on a primary miss — which is exactly what
    /// the LoC provider does when its JSON search and its SRU catalogue
    /// disagree.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_uses_the_dedicated_entry_point(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(ZoneProvider {
            name: "first_library",
            title: Some("A title"),
            sor: Some("Someone"),
            edition: None,
            note: None,
        }));
        registry.register(Box::new(ZonesOnlyOnSruProvider));

        let result = ChainExecutor::execute(
            &registry,
            &pool,
            "9780999999992",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await
        .unwrap();

        assert_eq!(
            result.edition_statement.as_deref(),
            Some("Reprint."),
            "#439: zones must be collected even when the provider's primary \
             lookup returns None"
        );
    }

    /// #495 — run the chain [settled provider, winner] and report how many
    /// times the settled provider was asked for zones.
    async fn zone_calls_after_primary(
        pool: &sqlx::Pool<sqlx::MySql>,
        fail: bool,
        shared_endpoint: bool,
    ) -> (usize, Option<String>) {
        let zone_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SettledZoneProvider {
            fail,
            shared_endpoint,
            zone_calls: zone_calls.clone(),
        }));
        registry.register(Box::new(ZoneProvider {
            name: "winner_library",
            title: Some("A title"),
            sor: None,
            edition: None,
            note: None,
        }));
        let result = ChainExecutor::execute(
            &registry,
            pool,
            "9780999999985",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await
        .unwrap();
        (
            zone_calls.load(std::sync::atomic::Ordering::SeqCst),
            result.edition_statement,
        )
    }

    /// A provider whose primary lookup failed in this run against the same
    /// endpoint (a Cloudflare challenge, a throttle, a timeout) is not asked
    /// again for zones.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_skips_a_shared_endpoint_provider_that_failed(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let (calls, edition) = zone_calls_after_primary(&pool, true, true).await;
        assert_eq!(calls, 0, "the same endpoint just failed; asking again repeats it");
        assert_eq!(edition, None);
    }

    /// A primary MISS does not settle the zone question, even on a shared
    /// endpoint: a LoC record without 245$a is no usable result but may still
    /// carry zones.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_still_asks_a_shared_endpoint_provider_that_missed(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let (calls, edition) = zone_calls_after_primary(&pool, false, true).await;
        assert_eq!(calls, 1);
        assert_eq!(edition.as_deref(), Some("From the second ask"));
    }

    /// The K10plus shape: zones behind a different call than the primary
    /// lookup, so even a primary failure says nothing about them.
    #[sqlx::test(migrations = "./migrations")]
    async fn zone_completion_still_asks_a_separate_endpoint_provider_that_failed(
        pool: sqlx::Pool<sqlx::MySql>,
    ) {
        let (calls, edition) = zone_calls_after_primary(&pool, true, false).await;
        assert_eq!(calls, 1);
        assert_eq!(edition.as_deref(), Some("From the second ask"));
    }

    // ─── #202 tier 2 — per-provider attempt collection ──────────────

    /// The chain must record every provider it consulted, in order, with the
    /// outcome that was previously only logged. Without this the diagnosis
    /// surface has nothing to describe.
    #[sqlx::test(migrations = "./migrations")]
    async fn attempts_record_each_provider_in_chain_order(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(EmptyProvider));
        registry.register(Box::new(RateLimitProvider));
        registry.register(Box::new(SuccessProvider { name: "winner" }));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990068",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;

        assert_eq!(outcome.attempts.len(), 3, "one entry per provider consulted");
        assert_eq!(outcome.attempts[0].outcome, AttemptOutcome::NoResult);
        assert_eq!(outcome.attempts[1].outcome, AttemptOutcome::RateLimited);
        assert_eq!(outcome.attempts[2].outcome, AttemptOutcome::Answered);
        assert_eq!(
            outcome.attempts[2].provider, "winner",
            "the answering provider is the last entry, not a separate field"
        );
    }

    /// Providers after the winner are never consulted, so they must NOT appear
    /// as attempts. Listing them would tell the user a source was searched
    /// when it never was.
    #[sqlx::test(migrations = "./migrations")]
    async fn providers_after_the_winner_are_not_listed(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SuccessProvider { name: "first" }));
        registry.register(Box::new(FailProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990075",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;

        assert_eq!(outcome.attempts.len(), 1, "chain stops at the first answer");
        assert_eq!(outcome.attempts[0].provider, "first");
    }

    /// A cache hit consults nobody. An empty attempt list is the honest
    /// answer; a synthetic one would claim searches that never happened.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_cache_hit_records_no_attempts(pool: sqlx::Pool<sqlx::MySql>) {
        let code = "9799999990082";
        let cached = MetadataResult {
            title: Some("Cached".to_string()),
            ..Default::default()
        };
        MetadataCacheModel::upsert(&pool, code, &serde_json::to_value(&cached).unwrap())
            .await
            .unwrap();

        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SuccessProvider { name: "never_asked" }));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            code,
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(5),
        )
        .await;

        assert!(outcome.result.is_some(), "cache hit still returns a result");
        assert!(
            outcome.attempts.is_empty(),
            "no provider was consulted, so nothing may be reported as searched"
        );
    }

    /// A per-provider timeout is a distinct outcome from a miss: the source may
    /// hold the title and merely be slow, so the user is told to retry rather
    /// than that nobody has it.
    #[sqlx::test(migrations = "./migrations")]
    async fn a_slow_provider_is_recorded_as_timed_out(pool: sqlx::Pool<sqlx::MySql>) {
        let mut registry = ProviderRegistry::new();
        registry.register(Box::new(SlowProvider));

        let outcome = ChainExecutor::execute_detailed(
            &registry,
            &pool,
            "9799999990099",
            &CodeType::Isbn,
            &MediaType::Book,
            10,
            &ProviderTimeouts::uniform(1),
        )
        .await;

        assert_eq!(outcome.attempts.len(), 1);
        assert!(
            matches!(outcome.attempts[0].outcome, AttemptOutcome::TimedOut { .. }),
            "got {:?}",
            outcome.attempts[0].outcome
        );
        assert!(
            outcome.attempts[0].is_worth_retrying(),
            "a timeout must read as retryable, unlike an honest miss"
        );
    }
}
