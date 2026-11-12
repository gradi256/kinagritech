use crate::AppState;
use crate::error::AppError;
use crate::models::irrigation::{
    AnnulationArrosageDto, ArrosageManuel, CreateArrosageManuelDto, DecisionRecommandationDto,
    HistoriqueSeuil, RecommandationDetailDto, SetSeuilDto, Seuil,
};
use crate::models::user::Role;
use crate::security::extractor::{AdminUser, AuthenticatedUser};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RecommandationQuery {
    pub zone_id: Option<i32>,
    pub decision: Option<String>,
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
    pub statut: String,
    #[serde(rename = "motifAnnulation")]
    pub motif_annulation: Option<String>,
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
            r.statut_action,
            r.decision,
            ud.nom AS decide_par,
            r.decide_le,
            r.commentaire
        FROM recommandations r
        JOIN zones z ON r.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN mesures m ON r.mesure_id = m.id
        LEFT JOIN seuils s ON r.zone_id = s.zone_id
        LEFT JOIN utilisateurs ud ON r.decide_par = ud.id
        WHERE 1=1
        "#,
    );

    if let Some(ref decision) = query.decision
        && !DECISIONS_VALIDES.contains(&decision.as_str())
    {
        return Err(AppError::BadRequest(
            "Filtre 'decision' invalide : valeurs admises 'en_attente', 'validee', 'rejetee'."
                .into(),
        ));
    }

    if query.zone_id.is_some() {
        sql.push_str(" AND r.zone_id = ?");
    }
    if query.decision.is_some() {
        sql.push_str(" AND r.decision = ?");
    }

    sql.push_str(" ORDER BY r.id DESC");

    let mut db_query = sqlx::query_as::<_, RecommandationDetailDto>(&sql);
    if let Some(zid) = query.zone_id {
        db_query = db_query.bind(zid);
    }
    if let Some(ref decision) = query.decision {
        db_query = db_query.bind(decision);
    }

    let recommandations = db_query.fetch_all(&state.pool).await?;

    Ok(Json(recommandations))
}

const DECISIONS_VALIDES: [&str; 3] = ["en_attente", "validee", "rejetee"];

/// Décision (validation ou rejet) d'une recommandation d'arrosage par un utilisateur.
/// N'a AUCUN effet physique et ne crée aucune intervention : c'est un simple acquittement.
/// Endpoint : PATCH /api/recommandations/:id
pub async fn decider_recommandation_handler(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<RecommandationDetailDto>, AppError> {
    let payload: DecisionRecommandationDto = super::parse_corps(corps)?;

    if payload.decision != "validee" && payload.decision != "rejetee" {
        return Err(AppError::BadRequest(
            "Le champ 'decision' doit valoir 'validee' ou 'rejetee'.".into(),
        ));
    }

    let commentaire = payload
        .commentaire
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());

    let existante: Option<(String, String)> =
        sqlx::query_as("SELECT decision, statut_action FROM recommandations WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

    let (decision_actuelle, statut_action) = existante
        .ok_or_else(|| AppError::NotFound(format!("Recommandation avec l'ID {id} introuvable.")))?;

    if decision_actuelle != "en_attente" {
        return Err(AppError::Conflict(format!(
            "La recommandation #{id} a déjà fait l'objet d'une décision ('{decision_actuelle}')."
        )));
    }

    if statut_action != "arrosage_recommande" {
        return Err(AppError::BadRequest(
            "Seules les recommandations d'arrosage ('arrosage_recommande') peuvent faire l'objet d'une décision."
                .into(),
        ));
    }

    // La clause `decision = 'en_attente'` protège contre deux décisions concurrentes.
    let res = sqlx::query(
        r#"
        UPDATE recommandations
        SET decision = ?, decide_par = ?, decide_le = CURRENT_TIMESTAMP, commentaire = ?
        WHERE id = ? AND decision = 'en_attente'
        "#,
    )
    .bind(&payload.decision)
    .bind(auth.0.user_id)
    .bind(commentaire)
    .bind(id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::Conflict(format!(
            "La recommandation #{id} a déjà fait l'objet d'une décision."
        )));
    }

    tracing::info!(
        recommandation_id = id,
        decision = %payload.decision,
        utilisateur_id = auth.0.user_id,
        "Décision consignée sur une recommandation d'arrosage (aucune intervention créée)."
    );

    let dto: RecommandationDetailDto = sqlx::query_as(
        r#"
        SELECT
            r.id, r.mesure_id, r.zone_id, z.nom AS zone_nom, p.nom AS parcelle_nom,
            m.indice_relatif, COALESCE(s.valeur_basse, 30.0) AS seuil_bas,
            r.date_heure, r.statut_action, r.decision, ud.nom AS decide_par,
            r.decide_le, r.commentaire
        FROM recommandations r
        JOIN zones z ON r.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN mesures m ON r.mesure_id = m.id
        LEFT JOIN seuils s ON r.zone_id = s.zone_id
        LEFT JOIN utilisateurs ud ON r.decide_par = ud.id
        WHERE r.id = ?
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(dto))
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
            a.date_heure,
            a.statut,
            a.motif_annulation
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

/// Annulation (logique) d'une intervention d'arrosage manuel déjà consignée.
/// Réservée à l'auteur de l'intervention ou à un administrateur.
/// Endpoint : PATCH /api/arrosages-manuels/:id/annulation
pub async fn annuler_arrosage_manuel_handler(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<ArrosageManuelDetailDto>, AppError> {
    let payload: AnnulationArrosageDto = super::parse_corps(corps)?;
    let motif = payload.motif.trim();
    if motif.is_empty() {
        return Err(AppError::BadRequest(
            "Le motif d'annulation ne peut pas être vide.".into(),
        ));
    }

    let existant: Option<(i32, String)> =
        sqlx::query_as("SELECT utilisateur_id, statut FROM arrosages_manuels WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;

    let (auteur_id, statut) = existant.ok_or_else(|| {
        AppError::NotFound(format!(
            "Intervention d'arrosage avec l'ID {id} introuvable."
        ))
    })?;

    if auteur_id != auth.0.user_id && auth.0.role != Role::ADMINISTRATEUR {
        return Err(AppError::Forbidden(
            "Seuls l'auteur de l'intervention ou un administrateur peuvent l'annuler.".into(),
        ));
    }

    if statut == "annulee" {
        return Err(AppError::Conflict(format!(
            "L'intervention #{id} est déjà annulée."
        )));
    }

    let res = sqlx::query(
        r#"
        UPDATE arrosages_manuels
        SET statut = 'annulee', motif_annulation = ?, annule_par = ?, annule_le = CURRENT_TIMESTAMP
        WHERE id = ? AND statut = 'enregistree'
        "#,
    )
    .bind(motif)
    .bind(auth.0.user_id)
    .bind(id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::Conflict(format!(
            "L'intervention #{id} est déjà annulée."
        )));
    }

    tracing::info!(
        arrosage_id = id,
        utilisateur_id = auth.0.user_id,
        "Intervention d'arrosage manuel annulée."
    );

    let dto: ArrosageManuelDetailDto = sqlx::query_as(
        r#"
        SELECT
            a.id, a.zone_id, z.nom AS zone_nom, p.nom AS parcelle_nom,
            a.utilisateur_id, u.nom AS utilisateur_nom, a.duree_minutes, a.date_heure,
            a.statut, a.motif_annulation
        FROM arrosages_manuels a
        JOIN zones z ON a.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN utilisateurs u ON a.utilisateur_id = u.id
        WHERE a.id = ?
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(dto))
}
