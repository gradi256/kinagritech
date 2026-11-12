use crate::config::Config;
use crate::db::DbPool;
use crate::error::AppError;
use crate::models::user::Role;
use crate::security::jwt::{Claims, verify_jwt};
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};

pub trait HasConfig {
    fn config(&self) -> &Config;
    fn pool(&self) -> &DbPool;
}

/// Utilisateur authentifié via JWT
#[derive(Debug, Clone)]
pub struct AuthenticatedUser(pub Claims);

impl<S> FromRequestParts<S> for AuthenticatedUser
where
    S: HasConfig + Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| {
                AppError::Unauthorized("En-tête 'Authorization' manquant ou invalide.".into())
            })?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .map(|t| t.trim())
            .ok_or_else(|| {
                AppError::Unauthorized(
                    "Format d'autorisation invalide. Format attendu : 'Bearer <token>'.".into(),
                )
            })?;

        let mut claims = verify_jwt(token, &state.config().jwt_secret)?;

        // Un compte désactivé après l'émission du jeton ne doit plus pouvoir l'utiliser,
        // et le rôle qui fait foi est celui de la base (un administrateur rétrogradé perd
        // ses droits immédiatement, même avec un jeton émis avant la rétrogradation).
        let compte: Option<(i64, String)> =
            sqlx::query_as("SELECT actif, role FROM utilisateurs WHERE id = ?")
                .bind(claims.user_id)
                .fetch_optional(state.pool())
                .await
                .map_err(AppError::DatabaseError)?;

        match compte {
            Some((1, role)) => {
                claims.role = role;
                Ok(AuthenticatedUser(claims))
            }
            _ => Err(AppError::Unauthorized(
                "Compte désactivé ou introuvable : jeton refusé.".into(),
            )),
        }
    }
}

/// Utilisateur avec privilèges d'administrateur
/// Bloque l'accès aux utilisateurs gestionnaires ou non authentifiés
#[derive(Debug, Clone)]
pub struct AdminUser(pub Claims);

impl<S> FromRequestParts<S> for AdminUser
where
    S: HasConfig + Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let AuthenticatedUser(claims) = AuthenticatedUser::from_request_parts(parts, state).await?;

        if claims.role != Role::ADMINISTRATEUR {
            tracing::warn!(
                user_id = claims.user_id,
                identifiant = %claims.identifiant_connexion,
                role = %claims.role,
                "Tentative d'accès non autorisée à une ressource d'administration."
            );
            return Err(AppError::Forbidden(
                "Accès refusé : Cette action est strictement réservée aux administrateurs."
                    .to_string(),
            ));
        }

        Ok(AdminUser(claims))
    }
}

/// En-tête sécurisé du robot ESP32 (SQ12)
/// Vérifie la présence et la validité de la clé secrète via l'en-tête 'X-Robot-Key' ou 'Authorization: Bearer <clé>'
#[derive(Debug, Clone)]
pub struct RobotToken(pub String);

impl<S> FromRequestParts<S> for RobotToken
where
    S: HasConfig + Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let expected_key = &state.config().robot_secret_key;

        // 1. Essai avec en-tête dédié 'X-Robot-Key' ou 'X-Robot-Secret'
        if let Some(key_header) = parts
            .headers
            .get("X-Robot-Key")
            .or_else(|| parts.headers.get("X-Robot-Secret"))
            .and_then(|v| v.to_str().ok())
        {
            if key_header.trim() == expected_key {
                return Ok(RobotToken(key_header.trim().to_string()));
            } else {
                tracing::warn!("Tentative d'accès robot avec une clé secrète invalide.");
                return Err(AppError::Unauthorized(
                    "Clé secrète robot ('X-Robot-Key') invalide.".into(),
                ));
            }
        }

        // 2. Essai avec en-tête standard 'Authorization: Bearer <clé>'
        if let Some(auth_header) = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            && let Some(bearer_key) = auth_header.strip_prefix("Bearer ")
            && bearer_key.trim() == expected_key
        {
            return Ok(RobotToken(bearer_key.trim().to_string()));
        }

        tracing::warn!("Requête robot sans clé secrète d'authentification.");
        Err(AppError::Unauthorized(
            "Accès refusé : En-tête de clé secrète robot manquant ('X-Robot-Key').".into(),
        ))
    }
}
