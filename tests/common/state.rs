//! Story 21-5 (#697) — the one `AppState` the integration tests build.
//!
//! Every test file starts from [`state_with_pool`]; a test that needs
//! something else says so at its call site with a `with_*` from
//! [`StateExt`] (or, for a field no other test changes, by assigning it on
//! the returned state). The `src/` test modules use its twin,
//! `mybibli::test_state` (`#[cfg(test)]`, so not visible from here).
#![allow(dead_code)] // each test file uses a different subset

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use mybibli::AppState;
use mybibli::db::DbPool;
use mybibli::middleware::setup_gate::SetupGateState;

/// The covers directory the web-fragment test files (modals, navigation,
/// tooltips, Trash, roles…) used before #697. None of them writes a cover;
/// kept so each of them builds exactly the state it built before.
pub const WEB_TEST_COVERS_DIR: &str = "/tmp/mybibli-test-covers";

/// Default settings, an empty provider registry (a spawned metadata fetch
/// finds no provider and exits at once, so no test touches the network),
/// covers in `/tmp`, the setup wizard inactive without the env bypass, a
/// no-op log-level reloader and the default backup configuration.
pub fn state_with_pool(pool: DbPool) -> AppState {
    AppState {
        pool,
        settings: Arc::new(RwLock::new(mybibli::config::AppSettings::default())),
        cover_client: mybibli::services::cover_client::CoverClient::new(false).expect("cover client"),
        registry: Arc::new(mybibli::metadata::registry::ProviderRegistry::new()),
        covers_dir: PathBuf::from("/tmp"),
        provider_health: mybibli::tasks::provider_health::new_provider_health_map(),
        mariadb_version_cache: mybibli::services::admin_health::new_mariadb_version_cache(),
        setup_gate: Arc::new(RwLock::new(SetupGateState::default())),
        bulk_cover_fetch: Arc::new(RwLock::new(
            mybibli::services::bulk_cover_fetch::BulkCoverFetchStatus::default(),
        )),
        log_level_reloader: mybibli::noop_log_level_reloader(),
        backup: Default::default(),
    }
}

/// The per-test adjustments of [`state_with_pool`].
pub trait StateExt: Sized {
    /// The covers directory (`AppState::covers_dir`).
    fn with_covers_dir(self, dir: impl Into<PathBuf>) -> Self;
    /// The setup-wizard gate the state starts with.
    fn with_setup_gate(self, gate: SetupGateState) -> Self;
}

impl StateExt for AppState {
    fn with_covers_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.covers_dir = dir.into();
        self
    }

    fn with_setup_gate(self, gate: SetupGateState) -> Self {
        *self.setup_gate.write().unwrap() = gate;
        self
    }
}
