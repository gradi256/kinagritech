use crate::AppState;
use crate::error::AppError;
use crate::models::mission::{
    EtapeMissionDetailDto, EtatMission, HeartbeatPayloadDto, HeartbeatResponseDto, Mission,
};
use crate::security::extractor::AuthenticatedUser;
use axum::{
    Json,
    extract::{Query, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RobotQuery {
    pub robot_id: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RobotMissionResponseDto {
    #[serde(rename = "missionId")]
    pub mission_id: i32,
    #[serde(rename = "robotId")]
    pub robot_id: i32,
    pub etat: String,
    pub etapes: Vec<EtapeMissionDetailDto>,
}

/// Permet au robot ESP32 de récupérer sa mission active et ses étapes ordonnées
/// Endpoint : GET /api/robot/mission (SQ05 / Consommé par ESP32)
pub async fn get_robot_mission_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RobotQuery>,
) -> Result<Json<RobotMissionResponseDto>, AppError> {
    // Récupération de l'ID du robot via query param ou en-tête HTTP 'X-Robot-Id'
    let robot_id = query.robot_id.or_else(|| {
        headers
            .get("X-Robot-Id")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i32>().ok())
    });

    let robot_id = match robot_id {
        Some(id) if id > 0 => id,
        _ => {
            return Err(AppError::BadRequest(
                "L'identifiant du robot est manquant ou invalide. Spécifiez ?robot_id=<id> ou l'en-tête X-Robot-Id."
                    .into(),
            ));
        }
    };

    // Recherche de la mission active (planifiée ou en_cours) pour ce robot
    let mission_active: Option<Mission> = sqlx::query_as(
        r#"
        SELECT id, robot_id, utilisateur_id, etat, date_creation
        FROM missions
        WHERE robot_id = ? AND etat IN ('planifiée', 'en_cours')
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .bind(robot_id)
    .fetch_optional(&state.pool)
    .await?;

    let mut mission = match mission_active {
        Some(m) => m,
        None => {
            return Err(AppError::NotFound(format!(
                "Aucune mission active assignée au robot ID {robot_id}."
            )));
        }
    };

    // Si la mission était en attente (planifiée), son extraction par le robot déclenche son passage à 'en_cours'
    if mission.etat == EtatMission::PLANIFIEE {
        sqlx::query(
            "UPDATE missions SET etat = 'en_cours', mis_a_jour_le = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(mission.id)
        .execute(&state.pool)
        .await?;
        mission.etat = EtatMission::EN_COURS.to_string();

        tracing::info!(
            robot_id = robot_id,
            mission_id = mission.id,
            "Mission prise en charge par l'ESP32 : passage à l'état 'en_cours'."
        );
    }

    // Récupération des étapes ordonnées de la mission
    let etapes: Vec<EtapeMissionDetailDto> = sqlx::query_as(
        r#"
        SELECT 
            e.id,
            e.zone_id,
            z.nom AS zone_nom,
            p.nom AS parcelle_nom,
            c.nom AS culture_nom,
            z.localisation,
            e.ordre,
            e.statut
        FROM etape_missions e
        JOIN zones z ON e.zone_id = z.id
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN cultures c ON z.culture_id = c.id
        WHERE e.mission_id = ?
        ORDER BY e.ordre ASC
        "#,
    )
    .bind(mission.id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(RobotMissionResponseDto {
        mission_id: mission.id,
        robot_id,
        etat: mission.etat,
        etapes,
    }))
}

/// Mettre à jour en temps réel l'état de la mission, signaler les incidents ou valider les étapes
/// Endpoint : POST /api/robot/heartbeat (SQ07, SQ10 / Consommé par ESP32)
pub async fn robot_heartbeat_handler(
    State(state): State<AppState>,
    Json(payload): Json<HeartbeatPayloadDto>,
) -> Result<Json<HeartbeatResponseDto>, AppError> {
    let etat_cible = payload.valider()?;

    // Mise à jour de la télémétrie du robot à chaque heartbeat, quelle que soit
    // l'issue de la mission (SQ07/SQ10) : seuls les champs transmis sont écrasés.
    sqlx::query(
        r#"
        UPDATE robots SET
            niveau_batterie = COALESCE(?, niveau_batterie),
            derniere_position = COALESCE(?, derniere_position),
            force_signal = COALESCE(?, force_signal),
            derniere_activite = CURRENT_TIMESTAMP
        WHERE id = ?
        "#,
    )
    .bind(payload.niveau_batterie)
    .bind(payload.derniere_position.as_deref())
    .bind(payload.force_signal)
    .bind(payload.robot_id)
    .execute(&state.pool)
    .await?;

    // 1. Recherche de la mission ciblée
    let mission_opt: Option<Mission> = sqlx::query_as(
        "SELECT id, robot_id, utilisateur_id, etat, date_creation FROM missions WHERE id = ?",
    )
    .bind(payload.mission_id)
    .fetch_optional(&state.pool)
    .await?;

    let mission = match mission_opt {
        Some(m) => m,
        None => {
            return Err(AppError::NotFound(format!(
                "Mission #{} introuvable.",
                payload.mission_id
            )));
        }
    };

    // 2. Contrôle de cohérence : Le robot émetteur doit être celui assigné à la mission
    if mission.robot_id != payload.robot_id {
        return Err(AppError::Forbidden(format!(
            "Incohérence robot : Le robot #{} n'est pas assigné à la mission #{}.",
            payload.robot_id, payload.mission_id
        )));
    }

    // 3. Règle Métier SQ10 : "Aucune reprise non autorisée ou rejeu de mission n'est permis sans intervention explicite."
    if mission.etat == EtatMission::TERMINEE || mission.etat == EtatMission::INTERROMPUE {
        tracing::warn!(
            mission_id = mission.id,
            etat_actuel = %mission.etat,
            "Tentative de rejeu ou de mise à jour sur une mission déjà clôturée/interrompue."
        );
        return Err(AppError::Conflict(format!(
            "La mission #{} est déjà en état '{}'. Aucun rejeu ni reprise automatique n'est permis.",
            mission.id, mission.etat
        )));
    }

    // 4. Gestion des incidents (obstacle, rupture réseau, panne...)
    let est_interruption =
        etat_cible == EtatMission::Interrompue || payload.type_incident.is_some();

    if est_interruption {
        let incident_type = payload
            .type_incident
            .as_deref()
            .unwrap_or("obstacle_ou_deconnexion");
        let incident_desc = payload
            .description
            .as_deref()
            .unwrap_or("Arrêt d'urgence du robot : incident signalé durant le parcours.");

        let mut tx = state.pool.begin().await.map_err(AppError::DatabaseError)?;

        // Enregistrement de l'incident
        sqlx::query(
            r#"
            INSERT INTO incidents (mission_id, type_incident, description)
            VALUES (?, ?, ?)
            "#,
        )
        .bind(payload.mission_id)
        .bind(incident_type)
        .bind(incident_desc)
        .execute(&mut *tx)
        .await?;

        // Bascule de la mission en état 'interrompue'
        sqlx::query(
            "UPDATE missions SET etat = 'interrompue', mis_a_jour_le = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(payload.mission_id)
        .execute(&mut *tx)
        .await?;

        // Marquage de l'étape courante comme 'interrompue'
        if let Some(ordre) = payload.etape_ordre {
            sqlx::query(
                "UPDATE etape_missions SET statut = 'interrompue' WHERE mission_id = ? AND ordre = ?",
            )
            .bind(payload.mission_id)
            .bind(ordre)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await.map_err(AppError::DatabaseError)?;

        tracing::warn!(
            mission_id = payload.mission_id,
            robot_id = payload.robot_id,
            type_incident = incident_type,
            "Mission interrompue suite à un incident signalé par l'ESP32."
        );

        return Ok(Json(HeartbeatResponseDto {
            succes: true,
            message: format!("Incident '{incident_type}' consigné. Mission interrompue."),
            mission_id: payload.mission_id,
            etat_mission: EtatMission::INTERROMPUE.to_string(),
            prochaine_etape_ordre: None,
        }));
    }

    // 5. Gestion de la progression normale (en_cours ou terminée)
    let mut tx = state.pool.begin().await.map_err(AppError::DatabaseError)?;

    if etat_cible == EtatMission::Terminee {
        // Clôture avec succès de la mission
        sqlx::query(
            "UPDATE missions SET etat = 'terminée', mis_a_jour_le = CURRENT_TIMESTAMP WHERE id = ?",
        )
        .bind(payload.mission_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE etape_missions SET statut = 'validee' WHERE mission_id = ? AND statut != 'validee'",
        )
        .bind(payload.mission_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await.map_err(AppError::DatabaseError)?;

        tracing::info!(
            mission_id = payload.mission_id,
            "Mission validée et terminée avec succès par le robot."
        );

        return Ok(Json(HeartbeatResponseDto {
            succes: true,
            message: "Mission terminée et validée avec succès.".into(),
            mission_id: payload.mission_id,
            etat_mission: EtatMission::TERMINEE.to_string(),
            prochaine_etape_ordre: None,
        }));
    }

    // État 'en_cours' : mise à jour de l'étape active et validation des étapes antérieures
    if let Some(ordre_actuel) = payload.etape_ordre {
        // Valider les étapes antérieures
        sqlx::query(
            "UPDATE etape_missions SET statut = 'validee' WHERE mission_id = ? AND ordre < ?",
        )
        .bind(payload.mission_id)
        .bind(ordre_actuel)
        .execute(&mut *tx)
        .await?;

        // Mettre l'étape courante 'en_cours'
        sqlx::query(
            "UPDATE etape_missions SET statut = 'en_cours' WHERE mission_id = ? AND ordre = ?",
        )
        .bind(payload.mission_id)
        .bind(ordre_actuel)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE missions SET etat = 'en_cours', mis_a_jour_le = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(payload.mission_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await.map_err(AppError::DatabaseError)?;

    // Calcul de la prochaine étape
    let prochaine: Option<(i32,)> = sqlx::query_as(
        "SELECT ordre FROM etape_missions WHERE mission_id = ? AND statut = 'en_attente' ORDER BY ordre ASC LIMIT 1",
    )
    .bind(payload.mission_id)
    .fetch_optional(&state.pool)
    .await?;

    Ok(Json(HeartbeatResponseDto {
        succes: true,
        message: "Heartbeat enregistré avec succès.".into(),
        mission_id: payload.mission_id,
        etat_mission: EtatMission::EN_COURS.to_string(),
        prochaine_etape_ordre: prochaine.map(|p| p.0),
    }))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RobotTelemetrieDto {
    pub id: i32,
    pub nom: String,
    #[serde(rename = "codeSerie")]
    pub code_serie: String,
    pub actif: bool,
    /// Vrai si le robot est actif ET a donné signe de vie il y a moins de 5 minutes
    pub connecte: bool,
    #[serde(rename = "niveauBatterie")]
    pub niveau_batterie: i32,
    #[serde(rename = "dernierePosition")]
    pub derniere_position: String,
    #[serde(rename = "forceSignal")]
    pub force_signal: i32,
    #[serde(rename = "derniereActivite")]
    pub derniere_activite: String,
    #[serde(rename = "statutConnexion")]
    pub statut_connexion: String,
}

#[derive(Debug, sqlx::FromRow)]
struct RobotRow {
    id: i32,
    nom: String,
    code_serie: String,
    actif: bool,
    niveau_batterie: i32,
    derniere_position: String,
    force_signal: i32,
    derniere_activite: String,
}

/// Endpoint : GET /api/robot/status
pub async fn get_robot_telemetrie_handler(
    State(state): State<AppState>,
    Query(query): Query<RobotQuery>,
) -> Result<Json<RobotTelemetrieDto>, AppError> {
    let robot_id = query.robot_id.unwrap_or(1);

    let row: Option<RobotRow> = sqlx::query_as(
        r#"
        SELECT id, nom, code_serie, actif, niveau_batterie, derniere_position, force_signal, derniere_activite
        FROM robots
        WHERE id = ?
        "#,
    )
    .bind(robot_id)
    .fetch_optional(&state.pool)
    .await?;

    let r = match row {
        Some(r) => r,
        None => {
            return Err(AppError::NotFound(format!(
                "Robot avec l'ID {robot_id} introuvable."
            )));
        }
    };

    Ok(Json(robot_row_to_telemetrie(r)))
}

/// Délai (en secondes) au-delà duquel un robot sans activité est considéré hors ligne
const SEUIL_HORS_LIGNE_SECONDES: i64 = 300;

/// `derniere_activite` est stockée par SQLite (CURRENT_TIMESTAMP) en UTC, au format
/// `YYYY-MM-DD HH:MM:SS` ; on tolère aussi le format RFC 3339.
fn est_recent(derniere_activite: &str) -> bool {
    let instant = chrono::NaiveDateTime::parse_from_str(derniere_activite, "%Y-%m-%d %H:%M:%S")
        .map(|n| n.and_utc())
        .or_else(|_| chrono::DateTime::parse_from_rfc3339(derniere_activite).map(|d| d.to_utc()));
    match instant {
        Ok(t) => {
            let ecart = chrono::Utc::now().signed_duration_since(t).num_seconds();
            ecart < SEUIL_HORS_LIGNE_SECONDES
        }
        Err(_) => false,
    }
}

fn robot_row_to_telemetrie(r: RobotRow) -> RobotTelemetrieDto {
    let connecte = r.actif && est_recent(&r.derniere_activite);
    let statut_connexion = if !r.actif {
        "Inactif"
    } else if connecte {
        "Connecté"
    } else {
        "Hors ligne"
    };
    RobotTelemetrieDto {
        connecte,
        id: r.id,
        nom: r.nom,
        code_serie: r.code_serie,
        actif: r.actif,
        niveau_batterie: r.niveau_batterie,
        derniere_position: r.derniere_position,
        force_signal: r.force_signal,
        derniere_activite: r.derniere_activite,
        statut_connexion: statut_connexion.into(),
    }
}

/// Liste l'ensemble des robots enregistrés avec leur télémétrie courante
/// Endpoint : GET /api/robots
pub async fn list_robots_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<RobotTelemetrieDto>>, AppError> {
    let rows: Vec<RobotRow> = sqlx::query_as(
        r#"
        SELECT id, nom, code_serie, actif, niveau_batterie, derniere_position, force_signal, derniere_activite
        FROM robots
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(
        rows.into_iter().map(robot_row_to_telemetrie).collect(),
    ))
}
