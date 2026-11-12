use crate::error::AppError;
use crate::models::irrigation::{
    ArrosageManuel, CreateArrosageManuelDto, HistoriqueSeuil, RecommandationDetailDto, Seuil,
    SetSeuilDto,
};
use crate::security::extractor::{AdminUser, AuthenticatedUser};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RecommandationQuery {
    pub zone_id: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ArrosageQuery {
    pub zone_id: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ArrosageManuelDetailDto {
    pub id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: String,
    #[serde(rename = "utilisateurId")]
    pub utilisateur_id: i32,
    #[serde(rename = "utilisateurNom")]
    pub utilisateur_nom: String,
    #[serde(rename = "dureeMinutes")]
    pub duree_minutes: i32,
    #[serde(rename = "dateHeure")]
    pub date_heure: String,
}

/// Configuration d'un seuil via POST /api/seuils (zoneId dans le body)
pub async fn create_seuil_handler(
    admin: AdminUser,
    State(state): State<AppState>,
    Json(payload): Json<SetSeuilDto>,
) -> Result<Json<Seuil>, AppError> {
    let zone_id = payload.zone_id.ok_or_else(|| {
        AppError::BadRequest("Le champ 'zoneId' est requis pour configurer un seuil.".into())
    })?;
    execute_set_seuil(&state.pool, admin.0.user_id, zone_id, payload).await
}

/// Modification d'un seuil via PUT /api/seuils/:zone_id
pub async fn update_seuil_by_id_handler(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(zone_id): Path<i32>,
    Json(payload): Json<SetSeuilDto>,
) -> Result<Json<Seuil>, AppError> {
    execute_set_seuil(&state.pool, admin.0.user_id, zone_id, payload).await
}

async fn execute_set_seuil(
    pool: &sqlx::SqlitePool,
    user_id: i32,
    target_zone_id: i32,
    payload: SetSeuilDto,
) -> Result<Json<Seuil>, AppError> {
    payload.valider()?;

    // 1. Vérification de l'existence de la zone
    let zone_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM zones WHERE id = ?")
        .bind(target_zone_id)
        .fetch_optional(pool)
        .await?;

    if zone_existe.is_none() {
        return Err(AppError::NotFound(format!(
            "Zone avec l'ID {target_zone_id} introuvable."
        )));
    }

    // 2. Recherche du seuil actuel (pour l'historique)
    let seuil_actuel: Option<Seuil> = sqlx::query_as(
        "SELECT id, zone_id, valeur_basse, valeur_haute FROM seuils WHERE zone_id = ?",
    )
    .bind(target_zone_id)
    .fetch_optional(pool)
    .await?;

    let (anc_basse, anc_haute) = match &seuil_actuel {
        Some(s) => (s.valeur_basse, s.valeur_haute),
        None => (30.0, 70.0), // Seuils standards initiaux par défaut
    };

    let mut tx = pool.begin().await.map_err(AppError::DatabaseError)?;

    // 3. Archivage dans l'historique des modifications (SQ09)
    sqlx::query(
        r#"
        INSERT INTO historique_seuils (
            zone_id, utilisateur_id, ancienne_valeur_basse, ancienne_valeur_haute,
            nouvelle_valeur_basse, nouvelle_valeur_haute
        )
        VALUES (?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(target_zone_id)
    .bind(user_id)
    .bind(anc_basse)
    .bind(anc_haute)
    .bind(payload.valeur_basse)
    .bind(payload.valeur_haute)
    .execute(&mut *tx)
    .await?;

    // 4. Insertion ou Mise à jour (UPSERT)
    let seuil_id = match seuil_actuel {
        Some(s) => {
            sqlx::query(
                r#"
                UPDATE seuils
                SET valeur_basse = ?, valeur_haute = ?, mis_a_jour_le = CURRENT_TIMESTAMP
                WHERE id = ?
                "#,
            )
            .bind(payload.valeur_basse)
            .bind(payload.valeur_haute)
            .bind(s.id)
            .execute(&mut *tx)
            .await?;
            s.id
        }
        None => {
            let res = sqlx::query(
                r#"
                INSERT INTO seuils (zone_id, valeur_basse, valeur_haute)
                VALUES (?, ?, ?)
                "#,
            )
            .bind(target_zone_id)
            .bind(payload.valeur_basse)
            .bind(payload.valeur_haute)
            .execute(&mut *tx)
            .await?;
            res.last_insert_rowid() as i32
        }
    };

    tx.commit().await.map_err(AppError::DatabaseError)?;

    tracing::info!(
        zone_id = target_zone_id,
        valeur_basse = payload.valeur_basse,
        valeur_haute = payload.valeur_haute,
        admin_id = user_id,
        "Seuils d'humidité mis à jour et consignés dans l'historique."
    );

    Ok(Json(Seuil {
        id: seuil_id,
        zone_id: target_zone_id,
        valeur_basse: payload.valeur_basse,
        valeur_haute: payload.valeur_haute,
    }))
}

/// Consultation du seuil d'une zone
/// Endpoint : GET /api/seuils/:zone_id
pub async fn get_seuil_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(zone_id): Path<i32>,
) -> Result<Json<Seuil>, AppError> {
    let seuil: Option<Seuil> = sqlx::query_as(
        "SELECT id, zone_id, valeur_basse, valeur_haute FROM seuils WHERE zone_id = ?",
    )
    .bind(zone_id)
    .fetch_optional(&state.pool)
    .await?;

    match seuil {
        Some(s) => Ok(Json(s)),
        None => {
            // Seuil standard par défaut si non personnalisé
            Ok(Json(Seuil {
                id: 0,
                zone_id,
                valeur_basse: 30.0,
                valeur_haute: 70.0,
            }))
        }
    }
}

/// Consultation de l'historique des modifications de seuils
/// Endpoint : GET /api/journal/seuils (SQ09 & Module 6)
pub async fn get_historique_seuils_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<HistoriqueSeuil>>, AppError> {
    let historique: Vec<HistoriqueSeuil> = sqlx::query_as(
        r#"
        SELECT 
            h.id,
            h.zone_id,
            h.utilisateur_id,
            u.nom AS utilisateur_nom,
            h.ancienne_valeur_basse,
            h.ancienne_valeur_haute,
            h.nouvelle_valeur_basse,
            h.nouvelle_valeur_haute,
            h.date_modification
        FROM historique_seuils h
        JOIN utilisateurs u ON h.utilisateur_id = u.id
        ORDER BY h.id DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(historique))
}

/// Consultation de l'historique des recommandations générées par le système
/// Endpoint : GET /api/recommandations (SQ02, SQ03)
pub async fn list_recommandations_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<RecommandationQuery>,
) -> Result<Json<Vec<RecommandationDetailDto>>, AppError> {
    let mut sql = String::from(
        r#"
        SELECT 
            r.id,
            r.mesure_id,
            r.zone_id,
            z.nom AS zone_nom,
            p.nom AS parcelle_nom,
            m.indice_relatif,
            COALESCE(s.valeur_basse, 30.0) AS seuil_bas,
            r.date_heure,
            r.statut_action
        FROM recommandations r
        JOIN zones z ON r.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN mesures m ON r.mesure_id = m.id
        LEFT JOIN seuils s ON r.zone_id = s.zone_id
        WHERE 1=1
        "#,
    );

    if query.zone_id.is_some() {
        sql.push_str(" AND r.zone_id = ?");
    }

    sql.push_str(" ORDER BY r.id DESC");

    let mut db_query = sqlx::query_as::<_, RecommandationDetailDto>(&sql);
    if let Some(zid) = query.zone_id {
        db_query = db_query.bind(zid);
    }

    let recommandations = db_query.fetch_all(&state.pool).await?;

    Ok(Json(recommandations))
}

/// Enregistrement d'une intervention d'arrosage physique réalisée sur le terrain
/// Endpoint : POST /api/arrosages-manuels (SQ13)
pub async fn create_arrosage_manuel_handler(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateArrosageManuelDto>,
) -> Result<(StatusCode, Json<ArrosageManuel>), AppError> {
    payload.valider()?;

    // Vérification de l'existence de la zone
    let zone_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM zones WHERE id = ?")
        .bind(payload.zone_id)
        .fetch_optional(&state.pool)
        .await?;

    if zone_existe.is_none() {
        return Err(AppError::NotFound(format!(
            "Zone avec l'ID {} introuvable.",
            payload.zone_id
        )));
    }

    let date_heure = payload
        .date_heure
        .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());

    let result = sqlx::query(
        r#"
        INSERT INTO arrosages_manuels (zone_id, utilisateur_id, duree_minutes, date_heure)
        VALUES (?, ?, ?, ?)
        "#,
    )
    .bind(payload.zone_id)
    .bind(auth.0.user_id)
    .bind(payload.duree_minutes)
    .bind(&date_heure)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    tracing::info!(
        arrosage_id = inserted_id,
        zone_id = payload.zone_id,
        utilisateur_id = auth.0.user_id,
        duree_minutes = payload.duree_minutes,
        "Arrosage manuel consigné sur le terrain."
    );

    Ok((
        StatusCode::CREATED,
        Json(ArrosageManuel {
            id: inserted_id,
            zone_id: payload.zone_id,
            utilisateur_id: auth.0.user_id,
            duree_minutes: payload.duree_minutes,
            date_heure,
        }),
    ))
}

/// Consultation de la liste des arrosages manuels effectués
/// Endpoint : GET /api/arrosages-manuels
pub async fn list_arrosages_manuels_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<ArrosageQuery>,
) -> Result<Json<Vec<ArrosageManuelDetailDto>>, AppError> {
    let mut sql = String::from(
        r#"
        SELECT 
            a.id,
            a.zone_id,
            z.nom AS zone_nom,
            p.nom AS parcelle_nom,
            a.utilisateur_id,
            u.nom AS utilisateur_nom,
            a.duree_minutes,
            a.date_heure
        FROM arrosages_manuels a
        JOIN zones z ON a.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN utilisateurs u ON a.utilisateur_id = u.id
        WHERE 1=1
        "#,
    );

    if query.zone_id.is_some() {
        sql.push_str(" AND a.zone_id = ?");
    }

    sql.push_str(" ORDER BY a.id DESC");

    let mut db_query = sqlx::query_as::<_, ArrosageManuelDetailDto>(&sql);
    if let Some(zid) = query.zone_id {
        db_query = db_query.bind(zid);
    }

    let arrosages = db_query.fetch_all(&state.pool).await?;

    Ok(Json(arrosages))
}
