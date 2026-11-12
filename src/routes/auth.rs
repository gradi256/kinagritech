use crate::AppState;
use crate::error::AppError;
use crate::models::user::{DemandeCompteDto, LoginDto, LoginResponseDto, Utilisateur};
use crate::security::jwt::create_jwt;
use crate::security::password::{hash_password, verify_password};
use axum::{Json, extract::State, http::StatusCode};
use serde_json::json;

/// Nombre maximal de demandes de compte `en_attente` simultanées (protection contre le
/// remplissage de la table par l'endpoint public).
pub const PLAFOND_DEMANDES_EN_ATTENTE: i64 = 50;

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

/// Indique si un identifiant est déjà pris par un compte ou réservé par une demande en attente.
pub async fn identifiant_reserve(
    pool: &sqlx::SqlitePool,
    identifiant: &str,
) -> Result<bool, AppError> {
    let pris: (i64,) = sqlx::query_as(
        r#"
        SELECT (SELECT COUNT(*) FROM utilisateurs WHERE identifiant_connexion = ?)
             + (SELECT COUNT(*) FROM demandes_compte
                WHERE identifiant_connexion = ? AND statut = 'en_attente')
        "#,
    )
    .bind(identifiant)
    .bind(identifiant)
    .fetch_one(pool)
    .await?;
    Ok(pris.0 > 0)
}

/// Dépose une demande de compte (public, sans jeton). Aucun compte n'est créé : un
/// administrateur doit approuver la demande (SQ01). Le rôle n'est jamais lu dans le corps.
/// Endpoint : POST /api/auth/demandes-compte
pub async fn create_demande_compte_handler(
    State(state): State<AppState>,
    Json(corps): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let payload: DemandeCompteDto = super::parse_corps(corps)?;
    let motif = payload.valider()?;
    let nom = payload.nom.trim();
    let identifiant = payload.identifiant_connexion.trim();

    if identifiant_reserve(&state.pool, identifiant).await? {
        return Err(AppError::Conflict(
            "Cet identifiant est déjà utilisé par un compte ou par une demande en attente.".into(),
        ));
    }

    let en_attente: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM demandes_compte WHERE statut = 'en_attente'")
            .fetch_one(&state.pool)
            .await?;
    if en_attente.0 >= PLAFOND_DEMANDES_EN_ATTENTE {
        tracing::warn!(
            en_attente = en_attente.0,
            "Demande de compte refusée : plafond des demandes en attente atteint."
        );
        return Err(AppError::TooManyRequests(
            "Trop de demandes de compte sont en attente de traitement. Réessayez plus tard ou contactez un administrateur.".into(),
        ));
    }

    let mot_de_passe_hash = hash_password(&payload.mot_de_passe)?;

    // L'unicité de `identifiant_connexion` est aussi garantie par la base (409 en cas de course).
    let result = sqlx::query(
        r#"
        INSERT INTO demandes_compte (nom, identifiant_connexion, mot_de_passe_hash, motif)
        VALUES (?, ?, ?, ?)
        "#,
    )
    .bind(nom)
    .bind(identifiant)
    .bind(&mot_de_passe_hash)
    .bind(&motif)
    .execute(&state.pool)
    .await?;

    let id = result.last_insert_rowid();
    tracing::info!(
        id = id,
        identifiant = identifiant,
        "Demande de compte déposée (en attente d'approbation)."
    );

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "statut": "en_attente",
            "message": "Votre demande a été transmise. Un administrateur doit l'approuver avant que vous puissiez vous connecter."
        })),
    ))
}
