use crate::error::AppError;
use crate::models::user::Utilisateur;
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub user_id: i32,
    pub nom: String,
    pub identifiant_connexion: String,
    pub role: String,
    pub iat: i64,
    pub exp: i64,
}

/// Génère un jeton JWT signé avec l'algorithme HMAC-SHA256
pub fn create_jwt(
    user: &Utilisateur,
    secret: &str,
    validity_hours: i64,
) -> Result<(String, i64), AppError> {
    let now = Utc::now();
    let expiration = now + Duration::hours(validity_hours);
    let exp_timestamp = expiration.timestamp();

    let claims = Claims {
        sub: user.id.to_string(),
        user_id: user.id,
        nom: user.nom.clone(),
        identifiant_connexion: user.identifiant_connexion.clone(),
        role: user.role.clone(),
        iat: now.timestamp(),
        exp: exp_timestamp,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("Erreur lors de l'encodage du JWT: {e}")))?;

    Ok((token, exp_timestamp))
}

/// Valide et décode un jeton JWT
pub fn verify_jwt(token: &str, secret: &str) -> Result<Claims, AppError> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| match e.kind() {
        jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
            AppError::Unauthorized("Le jeton d'authentification a expiré.".into())
        }
        _ => AppError::Unauthorized("Jeton d'authentification invalide.".into()),
    })?;

    Ok(token_data.claims)
}
