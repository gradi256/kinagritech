use crate::AppState;
use crate::error::AppError;
use crate::models::mission::{
    CreateMissionDto, EtapeMissionDetailDto, Incident, MissionDetailDto, ResolutionIncidentDto,
};
use crate::models::rapport::JournalIncidentDto;
use crate::security::extractor::AuthenticatedUser;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
pub struct MissionQuery {
    pub etat: Option<String>,
    pub robot_id: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct MissionSummaryDto {
    pub id: i32,
    #[serde(rename = "robotId")]
    pub robot_id: i32,
    #[serde(rename = "robotNom")]
    pub robot_nom: String,
    #[serde(rename = "utilisateurId")]
    pub utilisateur_id: i32,
    #[serde(rename = "utilisateurNom")]
    pub utilisateur_nom: String,
    pub etat: String,
    #[serde(rename = "dateCreation")]
    pub date_creation: String,
    #[serde(rename = "totalEtapes")]
    pub total_etapes: i64,
    /// Parcelle de la première étape (null si la mission n'a aucune étape)
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: Option<String>,
    /// Zones du parcours, dans l'ordre des étapes
    #[sqlx(skip)]
    pub zones: Vec<MissionZoneDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionZoneDto {
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
}

/// Création d'une nouvelle mission robotique
/// Endpoint : POST /api/missions (SQ05)
pub async fn create_mission_handler(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateMissionDto>,
) -> Result<(StatusCode, Json<MissionDetailDto>), AppError> {
    // 1. Validation syntaxique et règle des 3 zones minimales
    let etapes_validees = payload.valider()?;

    // 2. Vérification de l'existence et de l'activation du robot
    let robot: Option<(i32, String, bool)> =
        sqlx::query_as("SELECT id, nom, actif FROM robots WHERE id = ?")
            .bind(payload.robot_id)
            .fetch_optional(&state.pool)
            .await?;

    let (robot_id, robot_nom, _actif) = match robot {
        Some(r) if r.2 => (r.0, r.1, r.2),
        Some(_) => {
            return Err(AppError::BadRequest(
                "Le robot sélectionné est actuellement inactif.".into(),
            ));
        }
        None => {
            return Err(AppError::BadRequest(format!(
                "Le robot avec l'ID {} n'existe pas.",
                payload.robot_id
            )));
        }
    };

    // 3. Vérification de la disponibilité du robot (SQ05)
    let mission_active: Option<(i32, String)> = sqlx::query_as(
        "SELECT id, etat FROM missions WHERE robot_id = ? AND etat IN ('planifiée', 'en_cours')",
    )
    .bind(payload.robot_id)
    .fetch_optional(&state.pool)
    .await?;

    if let Some((mid, etat)) = mission_active {
        return Err(AppError::Conflict(format!(
            "Le robot {} n'est pas disponible : il est déjà assigné à la mission #{} actuellement en état '{}'.",
            robot_nom, mid, etat
        )));
    }

    // 4. Vérification de la validité de toutes les zones spécifiées
    for (zone_id, _) in &etapes_validees {
        let zone_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM zones WHERE id = ?")
            .bind(zone_id)
            .fetch_optional(&state.pool)
            .await?;

        if zone_existe.is_none() {
            return Err(AppError::BadRequest(format!(
                "La zone avec l'ID {} spécifiée dans le parcours n'existe pas.",
                zone_id
            )));
        }
    }

    // 5. Transaction atomique : Insertion de la mission et de ses étapes ordonnées
    let mut tx = state.pool.begin().await.map_err(AppError::DatabaseError)?;

    let result = sqlx::query(
        r#"
        INSERT INTO missions (robot_id, utilisateur_id, etat)
        VALUES (?, ?, 'planifiée')
        "#,
    )
    .bind(robot_id)
    .bind(auth.0.user_id)
    .execute(&mut *tx)
    .await?;

    let mission_id = result.last_insert_rowid() as i32;

    for (zone_id, ordre) in &etapes_validees {
        sqlx::query(
            r#"
            INSERT INTO etape_missions (mission_id, zone_id, ordre, statut)
            VALUES (?, ?, ?, 'en_attente')
            "#,
        )
        .bind(mission_id)
        .bind(zone_id)
        .bind(ordre)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await.map_err(AppError::DatabaseError)?;

    tracing::info!(
        mission_id = mission_id,
        robot_id = robot_id,
        utilisateur_id = auth.0.user_id,
        total_zones = etapes_validees.len(),
        "Nouvelle mission planifiée avec succès."
    );

    // 6. Restitution détaillée de la mission créée
    let detail = fetch_mission_detail_by_id(&state.pool, mission_id).await?;

    Ok((StatusCode::CREATED, Json(detail)))
}

/// Consultation de la liste des missions
/// Endpoint : GET /api/missions
pub async fn list_missions_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<MissionQuery>,
) -> Result<Json<Vec<MissionSummaryDto>>, AppError> {
    let mut sql = String::from(
        r#"
        SELECT 
            m.id,
            m.robot_id,
            r.nom AS robot_nom,
            m.utilisateur_id,
            u.nom AS utilisateur_nom,
            m.etat,
            m.date_creation,
            COUNT(e.id) AS total_etapes,
            (SELECT p.nom
               FROM etape_missions e2
               JOIN zones z2 ON e2.zone_id = z2.id
               JOIN parcelles p ON z2.parcelle_id = p.id
              WHERE e2.mission_id = m.id
              ORDER BY e2.ordre ASC
              LIMIT 1) AS parcelle_nom
        FROM missions m
        JOIN robots r ON m.robot_id = r.id
        JOIN utilisateurs u ON m.utilisateur_id = u.id
        LEFT JOIN etape_missions e ON m.id = e.mission_id
        WHERE 1=1
        "#,
    );

    if query.etat.is_some() {
        sql.push_str(" AND m.etat = ?");
    }
    if query.robot_id.is_some() {
        sql.push_str(" AND m.robot_id = ?");
    }

    sql.push_str(" GROUP BY m.id ORDER BY m.id DESC");

    let mut db_query = sqlx::query_as::<_, MissionSummaryDto>(&sql);
    if let Some(ref etat) = query.etat {
        db_query = db_query.bind(etat);
    }
    if let Some(robot_id) = query.robot_id {
        db_query = db_query.bind(robot_id);
    }

    let mut missions = db_query.fetch_all(&state.pool).await?;

    if !missions.is_empty() {
        // Les identifiants sont des entiers issus de la base : l'interpolation est sûre.
        let ids = missions
            .iter()
            .map(|m| m.id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let lignes: Vec<(i32, i32, String)> = sqlx::query_as(&format!(
            r#"
            SELECT e.mission_id, e.zone_id, z.nom
            FROM etape_missions e
            JOIN zones z ON e.zone_id = z.id
            WHERE e.mission_id IN ({ids})
            ORDER BY e.mission_id, e.ordre ASC
            "#
        ))
        .fetch_all(&state.pool)
        .await?;

        let mut par_mission: HashMap<i32, Vec<MissionZoneDto>> = HashMap::new();
        for (mission_id, zone_id, zone_nom) in lignes {
            par_mission
                .entry(mission_id)
                .or_default()
                .push(MissionZoneDto { zone_id, zone_nom });
        }
        for m in &mut missions {
            m.zones = par_mission.remove(&m.id).unwrap_or_default();
        }
    }

    Ok(Json(missions))
}

/// Consultation détaillée d'une mission (état, étapes, incidents)
/// Endpoint : GET /api/missions/:id (SQ07, SQ10)
pub async fn get_mission_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<MissionDetailDto>, AppError> {
    let detail = fetch_mission_detail_by_id(&state.pool, id).await?;
    Ok(Json(detail))
}

/// Fonction utilitaire interne pour reconstituer le détail complet d'une mission
pub async fn fetch_mission_detail_by_id(
    pool: &sqlx::SqlitePool,
    id: i32,
) -> Result<MissionDetailDto, AppError> {
    let mission_info: Option<(i32, i32, String, i32, String, String, String)> = sqlx::query_as(
        r#"
        SELECT 
            m.id,
            m.robot_id,
            r.nom AS robot_nom,
            m.utilisateur_id,
            u.nom AS utilisateur_nom,
            m.etat,
            m.date_creation
        FROM missions m
        JOIN robots r ON m.robot_id = r.id
        JOIN utilisateurs u ON m.utilisateur_id = u.id
        WHERE m.id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    let (id, robot_id, robot_nom, utilisateur_id, utilisateur_nom, etat, date_creation) =
        match mission_info {
            Some(m) => m,
            None => {
                return Err(AppError::NotFound(format!(
                    "Mission avec l'ID {id} introuvable."
                )));
            }
        };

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
    .bind(id)
    .fetch_all(pool)
    .await?;

    let incidents: Vec<Incident> = sqlx::query_as(
        r#"
        SELECT id, mission_id, type_incident, description, horodatage, statut, resolution, resolu_le
        FROM incidents
        WHERE mission_id = ?
        ORDER BY id ASC
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(MissionDetailDto {
        id,
        robot_id,
        robot_nom,
        utilisateur_id,
        utilisateur_nom,
        etat,
        date_creation,
        etapes,
        incidents,
    })
}

/// Résolution d'un incident : consigne le texte de résolution et l'auteur.
/// Endpoint : PATCH /api/incidents/:id/resolution
pub async fn resoudre_incident_handler(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<JournalIncidentDto>, AppError> {
    let payload: ResolutionIncidentDto = super::parse_corps(corps)?;
    let resolution = payload.resolution.trim();
    if resolution.is_empty() {
        return Err(AppError::BadRequest(
            "Le texte de résolution ne peut pas être vide.".into(),
        ));
    }

    let statut: Option<(String,)> = sqlx::query_as("SELECT statut FROM incidents WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;

    match statut {
        None => {
            return Err(AppError::NotFound(format!(
                "Incident avec l'ID {id} introuvable."
            )));
        }
        Some((s,)) if s == "resolu" => {
            return Err(AppError::Conflict(format!(
                "L'incident #{id} est déjà résolu."
            )));
        }
        Some(_) => {}
    }

    let res = sqlx::query(
        r#"
        UPDATE incidents
        SET statut = 'resolu', resolution = ?, resolu_par = ?, resolu_le = CURRENT_TIMESTAMP
        WHERE id = ? AND statut = 'ouvert'
        "#,
    )
    .bind(resolution)
    .bind(auth.0.user_id)
    .bind(id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::Conflict(format!(
            "L'incident #{id} est déjà résolu."
        )));
    }

    tracing::info!(
        incident_id = id,
        utilisateur_id = auth.0.user_id,
        "Incident marqué comme résolu."
    );

    let dto: JournalIncidentDto = sqlx::query_as(
        r#"
        SELECT i.id, i.mission_id, r.nom AS robot_nom, i.type_incident, i.description,
               i.horodatage, i.statut, i.resolution, i.resolu_le
        FROM incidents i
        JOIN missions m ON i.mission_id = m.id
        JOIN robots r ON m.robot_id = r.id
        WHERE i.id = ?
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(dto))
}
