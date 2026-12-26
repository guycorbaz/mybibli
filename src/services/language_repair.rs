//! #812 — run-once startup repair of stored language codes.
//!
//! Until v1.31.2 a title kept the code its source wrote: `fre` from the BnF,
//! `dut` from Open Library, beside Google Books' `fr` and `nl`. The listed
//! three-letter codes are rewritten to the two-letter one, once per database,
//! on titles whose language was never changed by hand. Any other value is left
//! as it is (Rule #20).

use crate::db::DbPool;
use crate::error::AppError;
use crate::metadata::language::listed_language_code;
use crate::models::language_repair::{replace_code, three_letter_codes};
use crate::services::data_repairs;

/// Name of the repair in `data_repairs`.
pub const LANGUAGE_CODES_REPAIR: &str = "812-one-language-code";

/// Run the repair once per database: the number of titles rewritten, `None`
/// when it already ran.
pub async fn repair_language_codes_once(pool: &DbPool) -> Result<Option<u64>, AppError> {
    data_repairs::run_once(pool, LANGUAGE_CODES_REPAIR, |conn| {
        Box::pin(async move {
            let mut total = 0;
            for old in three_letter_codes(conn).await? {
                let Some(new) = listed_language_code(&old) else {
                    continue;
                };
                let titles = replace_code(conn, &old, new).await?;
                tracing::info!(old = %old, new, titles, "Language code rewritten (#812)");
                total += titles;
            }
            Ok(total)
        })
    })
    .await
}
