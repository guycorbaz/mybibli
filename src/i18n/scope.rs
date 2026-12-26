//! The language of the request being answered (story 23-2, #800).
//!
//! Handlers have the locale (`Extension<Locale>`) and pass it on. Refusals
//! built further down (services, models) and `AppError`'s answer do not: they
//! used the process locale, set at boot from `APP_LANGUAGE`, whatever the
//! reader's language. The locale middleware now runs each request inside
//! [`with_locale`], and those sites read [`current_locale`].
//!
//! A task-local, not `rust_i18n::set_locale`: that one is process-wide, and
//! two concurrent requests would take each other's language.

use std::future::Future;

tokio::task_local! {
    static LOCALE: &'static str;
}

/// Outside a request (background task, startup) nobody reads the text but
/// the logs, which are in English. The layers that answer before the locale
/// layer (maintenance, session) resolve the language themselves.
const OUTSIDE_A_REQUEST: &str = "en";

/// Run `future` with `locale` as the language of [`current_locale`]. A task
/// spawned inside does not inherit it: pass the locale to it.
pub async fn with_locale<F: Future>(locale: &'static str, future: F) -> F::Output {
    LOCALE.scope(locale, future).await
}

/// [`with_locale`] for code that is not async.
pub fn with_locale_sync<T>(locale: &'static str, f: impl FnOnce() -> T) -> T {
    LOCALE.sync_scope(locale, f)
}

/// The language of the request being answered, English outside of one.
pub fn current_locale() -> &'static str {
    LOCALE.try_with(|l| *l).unwrap_or(OUTSIDE_A_REQUEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn two_requests_at_once_keep_their_own_language() {
        let read = || async {
            let before = current_locale();
            tokio::task::yield_now().await;
            (before, current_locale())
        };
        let (de, it) = tokio::join!(with_locale("de", read()), with_locale("it", read()));
        assert_eq!((de, it), (("de", "de"), ("it", "it")));
        assert_eq!(current_locale(), "en");
    }
}
