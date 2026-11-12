use crate::AppState;
use crate::error::AppError;
use crate::models::mesure::{EventAckDto, Mesure, MesureDetailDto, MesurePayload};
use crate::security::extractor::{AuthenticatedUser, RobotToken};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct MesureFilterQuery {
    pub mission_id: Option<i32>,
    pub zone_id: Option<i32>,
    pub statut: Option<String>,
}

/// Point d'entrée pour la collecte des événements et mesures émis par le robot ESP32
/// Endpoint : POST /api/robot/events (SQ12, SQ14, SQ16)
pub async fn receive_robot_event_handler(
    _token: RobotToken,
    State(state): State<AppState>,
    Json(mut payload): Json<MesurePayload>,
) -> Result<(StatusCode, Json<EventAckDto>), AppError> {
    // 1. Évaluation de la qualité de la mesure (domaine, fraîcheur, statut capteur)
    let (est_valide, anomalie_desc) = payload.evaluer_qualite();

    // 2. Gestion anti-doublon sur le triptyque (robot_id, boot_id, sequence_number) (SQ14)
    let mesure_existante: Option<Mesure> = sqlx::query_as(
        r#"
        SELECT id, version_schema, type_evenement, robot_id, boot_id, numero_sequence, 
               mission_id, etape_id, zone_id, capteur_id, valeur_brute, indice_relatif, 
               statut, horodatage
        FROM mesures
        WHERE robot_id = ? AND boot_id = ? AND numero_sequence = ?
        "#,
    )
    .bind(payload.robot_id)
    .bind(&payload.boot_id)
    .bind(payload.numero_sequence)
    .fetch_optional(&state.pool)
    .await?;

    if let Some(existante) = mesure_existante {
        // Cas A : Message strictement identique déjà reçu -> Acquittement renvoyé sans réécriture (SQ14)
        if payload.est_identique_a(&existante) {
            tracing::info!(
                robot_id = payload.robot_id,
                boot_id = %payload.boot_id,
                seq = payload.numero_sequence,
                "Doublon réseau idempotent détecté : renvoi de l'acquittement sans réécriture."
            );
            return Ok((
                StatusCode::OK,
                Json(EventAckDto {
                    succes: true,
                    acquittement: true,
                    message: "Acquittement émis : mesure déjà enregistrée avec succès.".into(),
                    statut: "deja_traite".into(),
                    mesure_id: existante.id,
                    doublon: true,
                    qualite: existante.statut,
                }),
            ));
        }

        // Cas B : Message contradictoire sur le même triptyque -> Conflit (SQ14)
        tracing::warn!(
            robot_id = payload.robot_id,
            boot_id = %payload.boot_id,
            seq = payload.numero_sequence,
            "Conflit de données sur le triptyque (robot, boot, séquence)."
        );
        return Err(AppError::Conflict(format!(
            "Conflit anti-doublon : Le triptyque (robot: {}, boot: '{}', séquence: {}) existe déjà avec des données différentes.",
            payload.robot_id, payload.boot_id, payload.numero_sequence
        )));
    }

    // 3. Vérification de la cohérence relationnelle (mission et zone)
    let mission_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM missions WHERE id = ?")
        .bind(payload.mission_id)
        .fetch_optional(&state.pool)
        .await?;

    if mission_existe.is_none() {
        return Err(AppError::BadRequest(format!(
            "Mission #{} inexistante.",
            payload.mission_id
        )));
    }

    let zone_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM zones WHERE id = ?")
        .bind(payload.zone_id)
        .fetch_optional(&state.pool)
        .await?;

    if zone_existe.is_none() {
        return Err(AppError::BadRequest(format!(
            "Zone #{} inexistante.",
            payload.zone_id
        )));
    }

    // 4. Enregistrement transactionnel atomique (Mesure + Incident éventuel) (SQ16)
    let mut tx = state.pool.begin().await.map_err(AppError::DatabaseError)?;

    let result = sqlx::query(
        r#"
        INSERT INTO mesures (
            version_schema, type_evenement, robot_id, boot_id, numero_sequence,
            mission_id, etape_id, zone_id, capteur_id, valeur_brute, indice_relatif,
            statut, horodatage, capteur_ref
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                (SELECT id FROM capteurs WHERE code = TRIM(?)))
        "#,
    )
    .bind(&payload.version_schema)
    .bind(&payload.type_evenement)
    .bind(payload.robot_id)
    .bind(&payload.boot_id)
    .bind(payload.numero_sequence)
    .bind(payload.mission_id)
    .bind(payload.etape_id)
    .bind(payload.zone_id)
    .bind(&payload.capteur_id)
    .bind(payload.valeur_brute)
    .bind(payload.indice_relatif)
    .bind(&payload.statut)
    .bind(&payload.horodatage)
    // Rattachement au capteur d'inventaire dont le code correspond au texte reçu (NULL sinon).
    .bind(&payload.capteur_id)
    .execute(&mut *tx)
    .await?;

    let mesure_id = result.last_insert_rowid() as i32;

    // Module 5 - Séquences SQ02, SQ03, SQ09, SQ13 : Règle de décision d'irrigation
    if est_valide {
        // Recherche des seuils configurés pour la zone (ou seuils par défaut 30% / 70%)
        let seuil_opt: Option<(f32, f32)> =
            sqlx::query_as("SELECT valeur_basse, valeur_haute FROM seuils WHERE zone_id = ?")
                .bind(payload.zone_id)
                .fetch_optional(&state.pool)
                .await?;

        let (seuil_bas, seuil_haut) = seuil_opt.unwrap_or((30.0, 70.0));

        // Règle 1 : Humidité inférieure au seuil bas (< 30%) -> Insuffisante -> Recommandation d'arrosage
        if payload.indice_relatif < seuil_bas {
            sqlx::query(
                r#"
                INSERT INTO recommandations (mesure_id, zone_id, statut_action, date_heure)
                VALUES (?, ?, 'arrosage_recommande', ?)
                "#,
            )
            .bind(mesure_id)
            .bind(payload.zone_id)
            .bind(&payload.horodatage)
            .execute(&mut *tx)
            .await?;

            tracing::info!(
                mesure_id = mesure_id,
                zone_id = payload.zone_id,
                indice = payload.indice_relatif,
                seuil_bas = seuil_bas,
                "Décision SQ02 : Humidité insuffisante. Recommandation d'arrosage enregistrée."
            );
        } else if payload.indice_relatif <= seuil_haut {
            // Règle 2 : Entre seuil bas et haut (30% à 70%) -> Aucune intervention requise
            tracing::info!(
                mesure_id = mesure_id,
                zone_id = payload.zone_id,
                indice = payload.indice_relatif,
                "Décision SQ03 : Humidité optimale (30%-70%). Aucune intervention requise."
            );
        } else {
            // Règle 3 : Supérieure au seuil haut (> 70%) -> Suffisante -> Arrosage non nécessaire
            tracing::info!(
                mesure_id = mesure_id,
                zone_id = payload.zone_id,
                indice = payload.indice_relatif,
                "Décision SQ03 : Humidité suffisante (> 70%). Arrosage non nécessaire."
            );
        }
    }

    // Règle 4 : Cas d'une mesure invalide ou capteur défaillant (SQ16 / SQ13)
    // Interdiction absolue de générer une recommandation automatique et création immédiate d'un incident
    if !est_valide {
        let incident_type = if payload.valeur_brute < 0.0 || payload.indice_relatif > 100.0 {
            "mesure_hors_domaine"
        } else {
            "capteur_defectueux"
        };
        let desc = anomalie_desc.unwrap_or_else(|| {
            "Mesure déclarée invalide ou anormale lors de la collecte.".to_string()
        });

        sqlx::query(
            r#"
            INSERT INTO incidents (mission_id, type_incident, description)
            VALUES (?, ?, ?)
            "#,
        )
        .bind(payload.mission_id)
        .bind(incident_type)
        .bind(format!(
            "[Mesure #{mesure_id} - Zone #{}] {desc}",
            payload.zone_id
        ))
        .execute(&mut *tx)
        .await?;

        tracing::warn!(
            mesure_id = mesure_id,
            mission_id = payload.mission_id,
            incident_type = incident_type,
            "Mesure invalide : recommandation d'arrosage strictement interdite, incident consigné."
        );
    }

    tx.commit().await.map_err(AppError::DatabaseError)?;

    tracing::info!(
        mesure_id = mesure_id,
        robot_id = payload.robot_id,
        mission_id = payload.mission_id,
        zone_id = payload.zone_id,
        statut = %payload.statut,
        "Mesure collectée et traitée avec succès."
    );

    let message = if est_valide {
        "Mesure valide enregistrée avec succès.".to_string()
    } else {
        "Mesure anormale/invalide enregistrée et incident technique consigné.".to_string()
    };

    Ok((
        StatusCode::CREATED,
        Json(EventAckDto {
            succes: true,
            acquittement: true,
            message,
            statut: "enregistre".into(),
            mesure_id,
            doublon: false,
            qualite: payload.statut,
        }),
    ))
}

/// Consultation de l'historique des mesures collectées
/// Endpoint : GET /api/mesures
pub async fn list_mesures_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<MesureFilterQuery>,
) -> Result<Json<Vec<MesureDetailDto>>, AppError> {
    let mut sql = String::from(
        r#"
        SELECT m.id, m.version_schema, m.type_evenement, m.robot_id, m.boot_id, m.numero_sequence,
               m.mission_id, m.etape_id, m.zone_id, m.capteur_id, m.valeur_brute, m.indice_relatif,
               m.statut, m.horodatage,
               z.nom AS zone_nom, p.nom AS parcelle_nom,
               m.capteur_ref, c.code AS capteur_code, c.libelle AS capteur_libelle
        FROM mesures m
        JOIN zones z ON m.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        LEFT JOIN capteurs c ON c.id = m.capteur_ref
        WHERE 1=1
        "#,
    );

    if query.mission_id.is_some() {
        sql.push_str(" AND m.mission_id = ?");
    }
    if query.zone_id.is_some() {
        sql.push_str(" AND m.zone_id = ?");
    }
    if query.statut.is_some() {
        sql.push_str(" AND m.statut = ?");
    }

    sql.push_str(" ORDER BY m.id DESC");

    let mut db_query = sqlx::query_as::<_, MesureDetailDto>(&sql);
    if let Some(m_id) = query.mission_id {
        db_query = db_query.bind(m_id);
    }
    if let Some(z_id) = query.zone_id {
        db_query = db_query.bind(z_id);
    }
    if let Some(ref st) = query.statut {
        db_query = db_query.bind(st);
    }

    let mesures = db_query.fetch_all(&state.pool).await?;

    Ok(Json(mesures))
}

/// Consultation d'une mesure par son identifiant
/// Endpoint : GET /api/mesures/:id
pub async fn get_mesure_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Mesure>, AppError> {
    let mesure: Option<Mesure> = sqlx::query_as(
        r#"
        SELECT id, version_schema, type_evenement, robot_id, boot_id, numero_sequence, 
               mission_id, etape_id, zone_id, capteur_id, valeur_brute, indice_relatif, 
               statut, horodatage
        FROM mesures
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    match mesure {
        Some(m) => Ok(Json(m)),
        None => Err(AppError::NotFound(format!(
            "Mesure avec l'ID {id} introuvable."
        ))),
    }
}
