use crate::error::AppError;
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};

/// Hache un mot de passe en utilisant l'algorithme robuste Argon2id
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();

    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::Internal(format!("Erreur lors du hachage Argon2: {e}")))
}

/// Vérifie la conformité d'un mot de passe en clair par rapport au haché Argon2 stocké
pub fn verify_password(hash: &str, password: &str) -> Result<bool, AppError> {
    let parsed_hash = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(e) => {
            tracing::warn!("Format de hash de mot de passe invalide: {e}");
            return Ok(false);
        }
    };

    let argon2 = Argon2::default();
    match argon2.verify_password(password.as_bytes(), &parsed_hash) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(e) => {
            tracing::error!("Erreur inattendue lors de la vérification de mot de passe: {e}");
            Err(AppError::Internal(
                "Erreur de vérification d'authentification.".into(),
            ))
        }
    }
}
