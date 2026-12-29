use crate::error::AppError;

/// Hash a plain-text password using Argon2 with a random salt.
pub fn hash_password(plain: &str) -> Result<String, AppError> {
    use argon2::{Argon2, PasswordHasher};

    Argon2::default()
        .hash_password(plain.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("argon2 hash failed: {e}")))
}

/// Verify a plain-text password against an Argon2 hash.
pub fn verify_password(password: &str, hash: &str) -> bool {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};

    let Ok(parsed_hash) = PasswordHash::new(hash) else {
        tracing::warn!("Invalid password hash format in database");
        return false;
    };

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_names_its_parameters_and_verifies() {
        let hash = hash_password("s3cret é").unwrap();
        // The parameters of docs/auth-threat-model.md § 5.4.
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{hash}");
        assert!(verify_password("s3cret é", &hash));
        assert!(!verify_password("s3cret e", &hash));
        assert_ne!(hash, hash_password("s3cret é").unwrap(), "a fresh salt each time");
    }

    /// The passwords already stored must keep working across a change of the
    /// argon2 crate: this hash was written by an earlier version.
    #[test]
    fn a_hash_written_earlier_still_verifies() {
        let stored = "$argon2id$v=19$m=19456,t=2,p=1$4g83LVDxAaFJOYMH7jrQCA$rzWkSQWhV9koCi5hJu2BVQa9LhcZHCpvJnxNBrU1nBw";
        assert!(verify_password("admin", stored));
        assert!(!verify_password("Admin", stored));
        assert!(!verify_password("admin", "not a hash"));
    }
}
