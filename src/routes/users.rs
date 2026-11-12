use crate::AppState;
use crate::error::AppError;
use crate::models::user::Role;
use crate::models::user::{
    CreateUtilisateurDto, StatutUtilisateurDto, UpdateUtilisateurDto, Utilisateur,
    UtilisateurResponseDto,
};
use crate::security::extractor::AdminUser;
use crate::security::password::hash_password;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::json;

/// Crée un nouvel utilisateur (Réservé aux administrateurs)
/// Endpoint : POST /api/utilisateurs
pub async fn create_user_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateUtilisateurDto>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let role = payload.valider()?;
    let nom = payload.nom.trim();
    let identifiant = payload.identifiant_connexion.trim();

    // 1. Vérification explicite de doublon d'identifiant
    let duplicate: Option<(i32,)> =
        sqlx::query_as("SELECT id FROM utilisateurs WHERE identifiant_connexion = ?")
            .bind(identifiant)
            .fetch_optional(&state.pool)
            .await?;

    if duplicate.is_some() {
        tracing::warn!(
            identifiant = identifiant,
            "Tentative de création d'un utilisateur avec un identifiant déjà existant."
        );
        return Err(AppError::Conflict(
            "L'identifiant de connexion est déjà utilisé par un autre compte.".into(),
        ));
    }

    // 2. Hachage sécurisé du mot de passe avec Argon2id
    let mot_de_passe_hash = hash_password(&payload.mot_de_passe)?;

    // 3. Insertion en base de données
    let result = sqlx::query(
        r#"
        INSERT INTO utilisateurs (nom, identifiant_connexion, mot_de_passe_hash, role)
        VALUES (?, ?, ?, ?)
        "#,
    )
    .bind(nom)
    .bind(identifiant)
    .bind(&mot_de_passe_hash)
    .bind(role.as_str())
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    tracing::info!(
        id = inserted_id,
        identifiant = identifiant,
        role = role.as_str(),
        "Nouvel utilisateur créé avec succès par l'administrateur."
    );

    let reponse = json!({
        "succes": true,
        "message": "Compte utilisateur créé avec succès.",
        "utilisateur": {
            "id": inserted_id,
            "nom": nom,
            "identifiantConnexion": identifiant,
            "role": role.as_str()
        }
    });

    Ok((StatusCode::CREATED, Json(reponse)))
}

/// Liste l'ensemble des comptes utilisateurs (Réservé aux administrateurs)
/// Endpoint : GET /api/utilisateurs
pub async fn list_users_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<UtilisateurResponseDto>>, AppError> {
    let utilisateurs: Vec<UtilisateurResponseDto> = sqlx::query_as(
        r#"
        SELECT id, nom, identifiant_connexion, role, actif
        FROM utilisateurs
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(utilisateurs))
}

/// Modifie un compte utilisateur existant (Réservé aux administrateurs)
/// Endpoint : PUT /api/utilisateurs/:id
pub async fn update_user_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdateUtilisateurDto>,
) -> Result<Json<UtilisateurResponseDto>, AppError> {
    let new_role = payload.valider()?;

    // 1. Vérification de l'existence de l'utilisateur ciblé
    let utilisateur_existant: Option<Utilisateur> = sqlx::query_as(
        r#"
        SELECT id, nom, identifiant_connexion, mot_de_passe_hash, role
        FROM utilisateurs
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let mut utilisateur = match utilisateur_existant {
        Some(u) => u,
        None => {
            return Err(AppError::NotFound(format!(
                "Aucun utilisateur trouvé avec l'identifiant ID {id}."
            )));
        }
    };

    // 2. Vérification d'unicité en cas de modification de l'identifiant
    if let Some(ref new_id) = payload.identifiant_connexion {
        let new_id_trimmed = new_id.trim();
        if new_id_trimmed != utilisateur.identifiant_connexion {
            let conflict: Option<(i32,)> = sqlx::query_as(
                "SELECT id FROM utilisateurs WHERE identifiant_connexion = ? AND id != ?",
            )
            .bind(new_id_trimmed)
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

            if conflict.is_some() {
                return Err(AppError::Conflict(
                    "Le nouvel identifiant de connexion est déjà utilisé par un autre compte."
                        .into(),
                ));
            }
            utilisateur.identifiant_connexion = new_id_trimmed.to_string();
        }
    }

    if let Some(ref new_nom) = payload.nom {
        utilisateur.nom = new_nom.trim().to_string();
    }

    if let Some(ref role) = new_role {
        utilisateur.role = role.as_str().to_string();
    }

    if let Some(ref new_pass) = payload.mot_de_passe
        && !new_pass.trim().is_empty()
    {
        utilisateur.mot_de_passe_hash = hash_password(new_pass)?;
    }

    // 3. Mise à jour en base de données
    sqlx::query(
        r#"
        UPDATE utilisateurs
        SET nom = ?, identifiant_connexion = ?, mot_de_passe_hash = ?, role = ?, mis_a_jour_le = CURRENT_TIMESTAMP
        WHERE id = ?
        "#,
    )
    .bind(&utilisateur.nom)
    .bind(&utilisateur.identifiant_connexion)
    .bind(&utilisateur.mot_de_passe_hash)
    .bind(&utilisateur.role)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(
        id = id,
        identifiant = %utilisateur.identifiant_connexion,
        "Compte utilisateur mis à jour avec succès par l'administrateur."
    );

    let actif: (bool,) = sqlx::query_as("SELECT actif FROM utilisateurs WHERE id = ?")
        .bind(id)
        .fetch_one(&state.pool)
        .await?;

    Ok(Json(UtilisateurResponseDto::from_utilisateur(
        utilisateur,
        actif.0,
    )))
}

/// Active ou désactive un compte utilisateur (Réservé aux administrateurs)
/// Endpoint : PATCH /api/utilisateurs/:id/statut
pub async fn update_user_statut_handler(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<UtilisateurResponseDto>, AppError> {
    let payload: StatutUtilisateurDto = super::parse_corps(corps)?;
    let cible: Option<(String, bool)> =
        sqlx::query_as("SELECT role, actif FROM utilisateurs WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

    let (role, actif_actuel) = cible.ok_or_else(|| {
        AppError::NotFound(format!(
            "Aucun utilisateur trouvé avec l'identifiant ID {id}."
        ))
    })?;

    if !payload.actif {
        if admin.0.user_id == id {
            return Err(AppError::Conflict(
                "Vous ne pouvez pas désactiver votre propre compte.".into(),
            ));
        }

        if role == Role::ADMINISTRATEUR && actif_actuel {
            let autres: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM utilisateurs WHERE role = 'administrateur' AND actif = 1 AND id != ?",
            )
            .bind(id)
            .fetch_one(&state.pool)
            .await?;

            if autres.0 == 0 {
                return Err(AppError::Conflict(
                    "Impossible de désactiver le dernier administrateur actif.".into(),
                ));
            }
        }
    }

    sqlx::query(
        "UPDATE utilisateurs SET actif = ?, mis_a_jour_le = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(payload.actif)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(
        id = id,
        actif = payload.actif,
        admin_id = admin.0.user_id,
        "Statut du compte utilisateur modifié par l'administrateur."
    );

    let utilisateur: UtilisateurResponseDto = sqlx::query_as(
        "SELECT id, nom, identifiant_connexion, role, actif FROM utilisateurs WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(utilisateur))
}
