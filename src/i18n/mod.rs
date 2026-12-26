// i18n initialization — configured in lib.rs via rust_i18n::i18n! macro

pub mod resolve;
mod scope;
pub use resolve::{SUPPORTED_LOCALES, resolve_locale, supported_locale};
pub use scope::{current_locale, with_locale, with_locale_sync};

#[cfg(test)]
mod audit;
