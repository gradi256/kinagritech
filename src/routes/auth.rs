use crate::AppState;
use crate::error::AppError;
use crate::models::user::{LoginDto, LoginResponseDto, Utilisateur};
use crate::security::jwt::create_jwt;
use crate::security::password::verify_password;
use axum::{Json, extract::State};

/// Authentifie un utilisateur (Administrateur ou Gestionnaire)
/// Endpoint : POST /api/auth/login
pub async fn login_handler(
    State(state): State<AppState>,
    Json(payload): Json<LoginDto>,
) -> Result<Json<LoginResponseDto>, AppError> {
    payload.valider()?;

    let identifiant = payload.identifiant_connexion.trim();

    // Recherche de l'utilisateur par son identifiant unique
    let utilisateur: Option<Utilisateur> = sqlx::query_as(
        r#"
        SELECT id, nom, identifiant_connexion, mot_de_passe_hash, role
        FROM utilisateurs
        WHERE identifiant_connexion = ? AND actif = 1
        "#,
    )
    .bind(identifiant)
    .fetch_optional(&state.pool)
    .await?;

    let user = match utilisateur {
        Some(u) => u,
        None => {
            tracing::warn!(
                identifiant = identifiant,
                "Échec de connexion : identifiant introuvable ou compte inactif."
            );
            return Err(AppError::Unauthorized(
                "Identifiant de connexion ou mot de passe incorrect.".into(),
            ));
        }
    };

    // Vérification du mot de passe avec Argon2
    let is_valid = verify_password(&user.mot_de_passe_hash, &payload.mot_de_passe)?;
    if !is_valid {
        tracing::warn!(
            identifiant = identifiant,
            "Échec de connexion : mot de passe invalide."
        );
        return Err(AppError::Unauthorized(
            "Identifiant de connexion ou mot de passe incorrect.".into(),
        ));
    }

    // Création du JWT
    let (token, _exp) = create_jwt(
        &user,
        &state.config.jwt_secret,
        state.config.jwt_expiration_hours,
    )?;

    tracing::info!(
        id = user.id,
        identifiant = %user.identifiant_connexion,
        role = %user.role,
        "Authentification réussie."
    );

    Ok(Json(LoginResponseDto {
        jeton: token.clone(),
        token,
        role: user.role,
        nom: user.nom,
        identifiant_connexion: user.identifiant_connexion,
        expires_en: state.config.jwt_expiration_hours * 3600,
    }))
}
