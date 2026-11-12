use crate::AppState;
use crate::error::AppError;
use crate::models::user::Role;
use crate::models::user::{
    CreateUtilisateurDto, DecisionDemandeDto, DemandeCompteResponseDto, STATUTS_DEMANDE,
    StatutUtilisateurDto, UpdateUtilisateurDto, Utilisateur, UtilisateurResponseDto,
};
use crate::security::extractor::AdminUser;
use crate::security::password::hash_password;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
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

    // L'identifiant réservé par une demande de compte en attente ne peut pas être attribué
    // directement : l'administrateur doit traiter la demande.
    let demande_en_attente: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM demandes_compte WHERE identifiant_connexion = ? AND statut = 'en_attente'",
    )
    .bind(identifiant)
    .fetch_optional(&state.pool)
    .await?;

    if demande_en_attente.is_some() {
        return Err(AppError::Conflict(
            "Une demande de compte en attente utilise déjà cet identifiant : approuvez-la ou rejetez-la."
                .into(),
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

#[derive(Debug, Deserialize)]
pub struct DemandesCompteQuery {
    pub statut: Option<String>,
}

const SELECT_DEMANDE: &str = r#"
    SELECT d.id, d.nom, d.identifiant_connexion, d.motif, d.statut, d.motif_rejet,
           u.nom AS traite_par, d.traite_le, d.utilisateur_id, d.cree_le
    FROM demandes_compte d
    LEFT JOIN utilisateurs u ON u.id = d.traite_par
"#;

/// Liste les demandes de compte, sans aucun hash de mot de passe (Réservé aux administrateurs)
/// Endpoint : GET /api/demandes-compte?statut=en_attente|approuvee|rejetee
pub async fn list_demandes_compte_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Query(query): Query<DemandesCompteQuery>,
) -> Result<Json<Vec<DemandeCompteResponseDto>>, AppError> {
    let statut = query
        .statut
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(s) = statut
        && !STATUTS_DEMANDE.contains(&s)
    {
        return Err(AppError::BadRequest(format!(
            "Statut de demande invalide : '{s}'. Valeurs autorisées : en_attente, approuvee, rejetee."
        )));
    }

    let demandes: Vec<DemandeCompteResponseDto> = sqlx::query_as(&format!(
        "{SELECT_DEMANDE} WHERE (? IS NULL OR d.statut = ?) ORDER BY d.id DESC"
    ))
    .bind(statut)
    .bind(statut)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(demandes))
}

/// Approuve ou rejette une demande de compte (Réservé aux administrateurs).
/// L'approbation crée, dans une seule transaction, un compte `gestionnaire` actif avec le
/// mot de passe haché de la demande.
/// Endpoint : PATCH /api/demandes-compte/{id}
pub async fn decider_demande_compte_handler(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<DemandeCompteResponseDto>, AppError> {
    let payload: DecisionDemandeDto = super::parse_corps(corps)?;
    let decision = payload.decision.trim();
    if decision != "approuvee" && decision != "rejetee" {
        return Err(AppError::BadRequest(
            "Décision invalide : valeurs autorisées 'approuvee' ou 'rejetee'.".into(),
        ));
    }
    let motif_rejet = payload
        .motif_rejet
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty());
    if decision == "rejetee" && motif_rejet.is_none() {
        return Err(AppError::BadRequest(
            "Le motif du rejet est obligatoire.".into(),
        ));
    }
    if motif_rejet.is_some_and(|m| m.chars().count() > 500) {
        return Err(AppError::BadRequest(
            "Le motif du rejet ne doit pas dépasser 500 caractères.".into(),
        ));
    }

    let mut tx = state.pool.begin().await?;

    let demande: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT nom, identifiant_connexion, mot_de_passe_hash, statut FROM demandes_compte WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (nom, identifiant, mot_de_passe_hash, statut) = demande.ok_or_else(|| {
        AppError::NotFound(format!("Aucune demande de compte trouvée avec l'ID {id}."))
    })?;

    if statut != "en_attente" {
        return Err(AppError::Conflict(format!(
            "Cette demande a déjà été traitée (statut : {statut})."
        )));
    }

    if decision == "approuvee" {
        let pris: Option<(i64,)> =
            sqlx::query_as("SELECT id FROM utilisateurs WHERE identifiant_connexion = ?")
                .bind(&identifiant)
                .fetch_optional(&mut *tx)
                .await?;
        if pris.is_some() {
            return Err(AppError::Conflict(
                "L'identifiant de cette demande a été attribué à un autre compte entre-temps."
                    .into(),
            ));
        }

        let utilisateur_id = sqlx::query(
            r#"
            INSERT INTO utilisateurs (nom, identifiant_connexion, mot_de_passe_hash, role, actif)
            VALUES (?, ?, ?, ?, 1)
            "#,
        )
        .bind(&nom)
        .bind(&identifiant)
        .bind(&mot_de_passe_hash)
        .bind(Role::GESTIONNAIRE)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();

        let maj = sqlx::query(
            r#"
            UPDATE demandes_compte
            SET statut = 'approuvee', traite_par = ?, traite_le = CURRENT_TIMESTAMP, utilisateur_id = ?
            WHERE id = ? AND statut = 'en_attente'
            "#,
        )
        .bind(admin.0.user_id)
        .bind(utilisateur_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        if maj.rows_affected() != 1 {
            return Err(AppError::Conflict(
                "Cette demande a déjà été traitée.".into(),
            ));
        }

        tracing::info!(
            demande_id = id,
            utilisateur_id = utilisateur_id,
            identifiant = %identifiant,
            admin_id = admin.0.user_id,
            "Demande de compte approuvée : compte gestionnaire créé."
        );
    } else {
        let maj = sqlx::query(
            r#"
            UPDATE demandes_compte
            SET statut = 'rejetee', motif_rejet = ?, traite_par = ?, traite_le = CURRENT_TIMESTAMP
            WHERE id = ? AND statut = 'en_attente'
            "#,
        )
        .bind(motif_rejet)
        .bind(admin.0.user_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        if maj.rows_affected() != 1 {
            return Err(AppError::Conflict(
                "Cette demande a déjà été traitée.".into(),
            ));
        }

        tracing::info!(
            demande_id = id,
            identifiant = %identifiant,
            admin_id = admin.0.user_id,
            "Demande de compte rejetée."
        );
    }

    tx.commit().await?;

    let demande: DemandeCompteResponseDto =
        sqlx::query_as(&format!("{SELECT_DEMANDE} WHERE d.id = ?"))
            .bind(id)
            .fetch_one(&state.pool)
            .await?;

    Ok(Json(demande))
}
