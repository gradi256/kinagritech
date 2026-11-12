use serde::{Deserialize, Serialize};

/// Structure du rapport de synthèse (Section 6.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct RapportSyntheseDto {
    #[serde(rename = "totalMissions")]
    pub total_missions: i64,
    #[serde(rename = "missionsReussies")]
    pub missions_reussies: i64,
    #[serde(rename = "totalMesures")]
    pub total_mesures: i64,
    #[serde(rename = "incidentsSignales")]
    pub incidents_signales: i64,
    /// Incidents dont le statut est encore `ouvert` (les résolus sont exclus)
    #[serde(rename = "incidentsOuverts")]
    pub incidents_ouverts: i64,
    #[serde(rename = "totalParcelles")]
    pub total_parcelles: i64,
    #[serde(rename = "totalZones")]
    pub total_zones: i64,
    #[serde(rename = "totalRecommandations")]
    pub total_recommandations: i64,
    #[serde(rename = "totalArrosagesManuels")]
    pub total_arrosages_manuels: i64,
}

/// Structure pour l'historique chronologique des mesures (Chart.js) (Section 6.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct HistoriqueMesureDto {
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
    #[serde(rename = "indiceRelatif")]
    pub indice_relatif: f32,
    #[serde(rename = "dateHeure")]
    pub date_heure: String,
    pub statut: String,
}

/// Structure d'incident pour le journal de supervision
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct JournalIncidentDto {
    pub id: i32,
    #[serde(rename = "missionId")]
    pub mission_id: i32,
    #[serde(rename = "robotNom")]
    pub robot_nom: String,
    #[serde(rename = "typeIncident")]
    pub type_incident: String,
    pub description: String,
    pub horodatage: String,
    pub statut: String,
    pub resolution: Option<String>,
    #[serde(rename = "resoluLe")]
    pub resolu_le: Option<String>,
}

/// Structure pour l'export global consolidé
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRapportDto {
    #[serde(rename = "dateGeneration")]
    pub date_generation: String,
    pub synthese: RapportSyntheseDto,
    pub mesures: Vec<HistoriqueMesureDto>,
    pub incidents: Vec<JournalIncidentDto>,
}
