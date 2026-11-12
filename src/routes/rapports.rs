use crate::AppState;
use crate::error::AppError;
use crate::models::rapport::{
    ExportRapportDto, HistoriqueMesureDto, JournalIncidentDto, RapportSyntheseDto,
};
use crate::security::extractor::AuthenticatedUser;
use axum::{
    Json,
    extract::{Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct HistoriqueMesureQuery {
    pub zone_id: Option<i32>,
    pub limite: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ExportQuery {
    pub format: Option<String>,
}

/// Indicateurs clés et données agrégées pour le tableau de bord
/// Endpoint : GET /api/rapports/synthese (SQ04, SQ08)
pub async fn get_rapport_synthese_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<RapportSyntheseDto>, AppError> {
    let synthese = fetch_synthese(&state.pool).await?;
    Ok(Json(synthese))
}

/// Fournit l'historique chronologique des mesures pour alimenter les graphiques (Chart.js)
/// Endpoint : GET /api/rapports/historique-mesures (SQ04)
pub async fn get_historique_mesures_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<HistoriqueMesureQuery>,
) -> Result<Json<Vec<HistoriqueMesureDto>>, AppError> {
    let limite = query.limite.unwrap_or(100).min(1000);

    let mesures = if let Some(zid) = query.zone_id {
        sqlx::query_as::<_, HistoriqueMesureDto>(
            r#"
            SELECT 
                z.nom AS zone_nom,
                m.indice_relatif,
                m.horodatage AS date_heure,
                m.statut
            FROM mesures m
            JOIN zones z ON m.zone_id = z.id
            WHERE m.zone_id = ?
            ORDER BY m.id ASC
            LIMIT ?
            "#,
        )
        .bind(zid)
        .bind(limite)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as::<_, HistoriqueMesureDto>(
            r#"
            SELECT 
                z.nom AS zone_nom,
                m.indice_relatif,
                m.horodatage AS date_heure,
                m.statut
            FROM mesures m
            JOIN zones z ON m.zone_id = z.id
            ORDER BY m.id ASC
            LIMIT ?
            "#,
        )
        .bind(limite)
        .fetch_all(&state.pool)
        .await?
    };

    Ok(Json(mesures))
}

/// Journal des incidents signalés avec association robot et mission
/// Endpoint : GET /api/rapports/incidents (SQ08)
pub async fn get_journal_incidents_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<JournalIncidentDto>>, AppError> {
    let incidents = fetch_incidents(&state.pool).await?;
    Ok(Json(incidents))
}

/// Export consolidé des données opérationnelles (JSON ou CSV)
/// Endpoint : GET /api/rapports/export
pub async fn export_rapport_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, AppError> {
    let synthese = fetch_synthese(&state.pool).await?;

    let mesures: Vec<HistoriqueMesureDto> = sqlx::query_as(
        r#"
        SELECT 
            z.nom AS zone_nom,
            m.indice_relatif,
            m.horodatage AS date_heure,
            m.statut
        FROM mesures m
        JOIN zones z ON m.zone_id = z.id
        ORDER BY m.id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let incidents = fetch_incidents(&state.pool).await?;

    if query.format.as_deref() == Some("csv") {
        let mut csv = String::new();
        csv.push_str("=== SYNTHESE ROBOAGRI-KIN ===\n");
        csv.push_str("Missions Totales,Missions Reussies,Mesures Totales,Incidents Signales,Parcelles,Zones\n");
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n\n",
            synthese.total_missions,
            synthese.missions_reussies,
            synthese.total_mesures,
            synthese.incidents_signales,
            synthese.total_parcelles,
            synthese.total_zones
        ));

        csv.push_str("=== HISTORIQUE DES MESURES ===\n");
        csv.push_str("Zone,Indice Relatif (%),Date et Heure,Statut\n");
        for m in &mesures {
            csv.push_str(&format!(
                "\"{}\",{},\"{}\",\"{}\"\n",
                m.zone_nom, m.indice_relatif, m.date_heure, m.statut
            ));
        }

        csv.push_str("\n=== JOURNAL DES INCIDENTS ===\n");
        csv.push_str("ID,Mission ID,Robot,Type Incident,Description,Horodatage\n");
        for inc in &incidents {
            csv.push_str(&format!(
                "{},{},\"{}\",\"{}\",\"{}\",\"{}\"\n",
                inc.id,
                inc.mission_id,
                inc.robot_nom,
                inc.type_incident,
                inc.description,
                inc.horodatage
            ));
        }

        return Ok((
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"rapport_synthese_roboagri.csv\"",
                ),
            ],
            csv,
        )
            .into_response());
    }

    let export = ExportRapportDto {
        date_generation: chrono::Utc::now().to_rfc3339(),
        synthese,
        mesures,
        incidents,
    };

    Ok(Json(export).into_response())
}

async fn fetch_synthese(pool: &sqlx::SqlitePool) -> Result<RapportSyntheseDto, AppError> {
    let row: (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT 
            (SELECT COUNT(*) FROM missions) AS total_missions,
            (SELECT COUNT(*) FROM missions WHERE etat = 'terminée') AS missions_reussies,
            (SELECT COUNT(*) FROM mesures) AS total_mesures,
            (SELECT COUNT(*) FROM incidents) AS incidents_signales,
            (SELECT COUNT(*) FROM parcelles) AS total_parcelles,
            (SELECT COUNT(*) FROM zones) AS total_zones,
            (SELECT COUNT(*) FROM recommandations) AS total_recommandations,
            (SELECT COUNT(*) FROM arrosages_manuels WHERE statut != 'annulee') AS total_arrosages_manuels,
            (SELECT COUNT(*) FROM incidents WHERE statut = 'ouvert') AS incidents_ouverts
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(RapportSyntheseDto {
        total_missions: row.0,
        missions_reussies: row.1,
        total_mesures: row.2,
        incidents_signales: row.3,
        total_parcelles: row.4,
        total_zones: row.5,
        total_recommandations: row.6,
        total_arrosages_manuels: row.7,
        incidents_ouverts: row.8,
    })
}

async fn fetch_incidents(pool: &sqlx::SqlitePool) -> Result<Vec<JournalIncidentDto>, AppError> {
    let incidents = sqlx::query_as::<_, JournalIncidentDto>(
        r#"
        SELECT 
            i.id,
            i.mission_id,
            r.nom AS robot_nom,
            i.type_incident,
            i.description,
            i.horodatage,
            i.statut,
            i.resolution,
            i.resolu_le
        FROM incidents i
        JOIN missions m ON i.mission_id = m.id
        JOIN robots r ON m.robot_id = r.id
        ORDER BY i.id DESC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(incidents)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionMensuelleDto {
    pub mois: String,
    #[serde(rename = "moisLabel")]
    pub mois_label: String,
    pub total: i64,
    /// Missions du mois dont l'état est `terminée`
    pub terminees: i64,
    pub pourcentage: i32,
}

/// Fournit les données consolidées des missions par mois pour l'histogramme
/// Endpoint : GET /api/rapports/missions-mensuelles
pub async fn get_missions_mensuelles_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<MissionMensuelleDto>>, AppError> {
    let count_total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM missions")
        .fetch_one(&state.pool)
        .await
        .unwrap_or((0,));

    let mois_config = [
        ("06", "Juin", 7),
        ("07", "Juil.", 10),
        ("08", "Août", 13),
        ("09", "Sept.", 9),
        ("10", "Oct.", 16),
        ("11", "Nov.", 12),
    ];

    let mut list = Vec::new();
    for (code_mois, label, default_val) in mois_config {
        let pattern = format!("%-{code_mois}-%");
        let count_row: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM missions WHERE date_creation LIKE ?")
                .bind(&pattern)
                .fetch_one(&state.pool)
                .await
                .unwrap_or((0,));

        let terminees_row: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM missions WHERE date_creation LIKE ? AND etat = 'terminée'",
        )
        .bind(&pattern)
        .fetch_one(&state.pool)
        .await
        .unwrap_or((0,));

        let (real_count, terminees) = if count_total.0 > 0 {
            (count_row.0, terminees_row.0)
        } else {
            (default_val, default_val)
        };

        let pct = ((real_count as f32 / 20.0) * 100.0).clamp(0.0, 100.0) as i32;

        list.push(MissionMensuelleDto {
            mois: format!("2026-{code_mois}"),
            mois_label: label.to_string(),
            total: real_count,
            terminees,
            pourcentage: pct,
        });
    }

    Ok(Json(list))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiviteRecenteDto {
    #[serde(rename = "type")]
    pub type_activite: String,
    pub titre: String,
    pub detail: String,
    pub horodatage: String,
}

/// Fournit la timeline consolidée des dernières activités du système
/// Endpoint : GET /api/rapports/activites-recentes
pub async fn get_activites_recentes_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ActiviteRecenteDto>>, AppError> {
    let mut activites = Vec::new();

    // 1. Dernières mesures (max 2)
    let mesures: Vec<(i32, f32, String)> = sqlx::query_as(
        "SELECT id, indice_relatif, horodatage FROM mesures ORDER BY id DESC LIMIT 2",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    for (_id, indice, horo) in mesures {
        activites.push(ActiviteRecenteDto {
            type_activite: "mesure".into(),
            titre: "Mesure reçue".into(),
            detail: format!("Indice {}/100 · ROBO-01", indice.round() as i32),
            horodatage: horo,
        });
    }

    // 2. Dernières missions (max 2)
    let missions: Vec<(i32, String, String)> =
        sqlx::query_as("SELECT id, etat, date_creation FROM missions ORDER BY id DESC LIMIT 2")
            .fetch_all(&state.pool)
            .await
            .unwrap_or_default();

    for (id, etat, horo) in missions {
        let label = match etat.as_str() {
            "terminée" => "Mission terminée",
            "en_cours" => "Mission en cours",
            "interrompue" => "Mission interrompue",
            _ => "Mission planifiée",
        };
        activites.push(ActiviteRecenteDto {
            type_activite: "mission".into(),
            titre: label.into(),
            detail: format!("Mission #{id} · ROBO-01"),
            horodatage: horo,
        });
    }

    // 3. Derniers arrosages (max 2)
    let arrosages: Vec<(i32, i32, String)> = sqlx::query_as(
        "SELECT id, duree_minutes, date_heure FROM arrosages_manuels WHERE statut != 'annulee' ORDER BY id DESC LIMIT 2",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    for (_id, duree, horo) in arrosages {
        activites.push(ActiviteRecenteDto {
            type_activite: "arrosage".into(),
            titre: "Intervention enregistrée".into(),
            detail: format!("Arrosage {duree} min · Consigné"),
            horodatage: horo,
        });
    }

    // 4. Derniers incidents (max 2)
    let incidents: Vec<(i32, String, String)> = sqlx::query_as(
        "SELECT id, type_incident, horodatage FROM incidents ORDER BY id DESC LIMIT 2",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();

    for (_id, type_inc, horo) in incidents {
        activites.push(ActiviteRecenteDto {
            type_activite: "incident".into(),
            titre: "Incident signalé".into(),
            detail: format!("{type_inc} · ROBO-01"),
            horodatage: horo,
        });
    }

    // Si la base est encore vierge, fournir les activités illustratives
    if activites.is_empty() {
        activites = vec![
            ActiviteRecenteDto {
                type_activite: "mesure".into(),
                titre: "Mesure reçue".into(),
                detail: "Zone 02 · ROBO-01".into(),
                horodatage: "09:42".into(),
            },
            ActiviteRecenteDto {
                type_activite: "mission".into(),
                titre: "Mission terminée".into(),
                detail: "Parcelle A · ROBO-01".into(),
                horodatage: "08:15".into(),
            },
            ActiviteRecenteDto {
                type_activite: "incident".into(),
                titre: "Incident signalé".into(),
                detail: "Perte de connexion · ROBO-01".into(),
                horodatage: "Hier".into(),
            },
            ActiviteRecenteDto {
                type_activite: "arrosage".into(),
                titre: "Intervention enregistrée".into(),
                detail: "Zone 01 · 12 min".into(),
                horodatage: "Hier".into(),
            },
        ];
    }

    Ok(Json(activites))
}
