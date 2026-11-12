use crate::error::AppError;
use serde::{Deserialize, Serialize};

/// États autorisés d'une mission (Section 3.A & 3.C)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatMission {
    #[serde(rename = "planifiée")]
    Planifiee,
    #[serde(rename = "en_cours")]
    EnCours,
    #[serde(rename = "terminée")]
    Terminee,
    #[serde(rename = "interrompue")]
    Interrompue,
}

impl EtatMission {
    pub const PLANIFIEE: &'static str = "planifiée";
    pub const EN_COURS: &'static str = "en_cours";
    pub const TERMINEE: &'static str = "terminée";
    pub const INTERROMPUE: &'static str = "interrompue";

    pub fn as_str(&self) -> &'static str {
        match self {
            EtatMission::Planifiee => Self::PLANIFIEE,
            EtatMission::EnCours => Self::EN_COURS,
            EtatMission::Terminee => Self::TERMINEE,
            EtatMission::Interrompue => Self::INTERROMPUE,
        }
    }

    pub fn parse_str(s: &str) -> Result<Self, AppError> {
        match s.trim().to_lowercase().as_str() {
            "planifiée" | "planifiee" => Ok(EtatMission::Planifiee),
            "en_cours" => Ok(EtatMission::EnCours),
            "terminée" | "terminee" => Ok(EtatMission::Terminee),
            "interrompue" => Ok(EtatMission::Interrompue),
            _ => Err(AppError::BadRequest(format!(
                "État de mission invalide: '{s}'. Les états valides sont: planifiée, en_cours, terminée, interrompue."
            ))),
        }
    }
}

/// Modèle Mission stocké en base (Section 3.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Mission {
    pub id: i32,
    pub robot_id: i32,
    pub utilisateur_id: i32,
    pub etat: String, // "planifiée", "en_cours", "terminée", "interrompue"
    pub date_creation: String,
}

/// Modèle EtapeMission stocké en base (Section 3.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct EtapeMission {
    pub id: i32,
    pub mission_id: i32,
    pub zone_id: i32,
    pub ordre: i32,
    pub statut: String, // "en_attente", "en_cours", "validee", "echouee", "interrompue"
}

/// Modèle Incident stocké en base
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Incident {
    pub id: i32,
    pub mission_id: i32,
    pub type_incident: String, // "obstacle", "coupure_reseau", "arret_urgence", "panne"
    pub description: String,
    pub horodatage: String,
    pub statut: String, // "ouvert" ou "resolu"
    pub resolution: Option<String>,
    pub resolu_le: Option<String>,
}

/// Corps de `PATCH /api/incidents/{id}/resolution`
#[derive(Debug, Clone, Deserialize)]
pub struct ResolutionIncidentDto {
    pub resolution: String,
}

/// Élément de zone fourni dans la création de mission
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ZoneItem {
    Id(i32),
    Detailed {
        #[serde(alias = "zoneId")]
        zone_id: i32,
        ordre: Option<i32>,
    },
}

/// Payload de création d'une nouvelle mission (POST /api/missions)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMissionDto {
    #[serde(alias = "robotId")]
    pub robot_id: i32,
    pub zones: Vec<ZoneItem>,
}

impl CreateMissionDto {
    pub fn valider(&self) -> Result<Vec<(i32, i32)>, AppError> {
        if self.robot_id <= 0 {
            return Err(AppError::BadRequest(
                "L'identifiant du robot est invalide (doit être > 0).".into(),
            ));
        }

        // Règle Métier SQ05 : Le parcours doit comporter au moins trois zones valides
        if self.zones.len() < 3 {
            return Err(AppError::BadRequest(format!(
                "Règle métier non satisfaite : Le parcours d'une mission doit comporter au moins 3 zones valides (reçu : {}).",
                self.zones.len()
            )));
        }

        let mut etapes = Vec::with_capacity(self.zones.len());
        for (index, item) in self.zones.iter().enumerate() {
            let (zone_id, ordre) = match item {
                ZoneItem::Id(zid) => (*zid, (index + 1) as i32),
                ZoneItem::Detailed { zone_id, ordre } => {
                    (*zone_id, ordre.unwrap_or((index + 1) as i32))
                }
            };

            if zone_id <= 0 {
                return Err(AppError::BadRequest(format!(
                    "Identifiant de zone invalide à la position {} : {zone_id}.",
                    index + 1
                )));
            }

            if ordre < 1 {
                return Err(AppError::BadRequest(format!(
                    "L'ordre de l'étape pour la zone {zone_id} doit être supérieur ou égal à 1 (reçu : {ordre})."
                )));
            }

            etapes.push((zone_id, ordre));
        }

        // Vérification de doublons d'ordre d'étapes dans la requête
        let mut ordres: Vec<i32> = etapes.iter().map(|(_, o)| *o).collect();
        ordres.sort_unstable();
        for i in 1..ordres.len() {
            if ordres[i] == ordres[i - 1] {
                return Err(AppError::BadRequest(format!(
                    "Conflit d'étapes : L'ordre de parcours {} est dupliqué dans la mission.",
                    ordres[i]
                )));
            }
        }

        Ok(etapes)
    }
}

/// DTO restituant une étape avec informations contextuelles
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct EtapeMissionDetailDto {
    pub id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: String,
    #[serde(rename = "cultureNom")]
    pub culture_nom: String,
    pub localisation: Option<String>,
    pub ordre: i32,
    pub statut: String,
}

/// DTO détaillé d'une mission avec ses étapes ordonnées et ses incidents éventuels
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionDetailDto {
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
    pub etapes: Vec<EtapeMissionDetailDto>,
    pub incidents: Vec<Incident>,
}

/// Payload consommé lors du heartbeat ou des événements d'état du robot (POST /api/robot/heartbeat)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatPayloadDto {
    #[serde(alias = "robotId")]
    pub robot_id: i32,
    #[serde(alias = "missionId")]
    pub mission_id: i32,
    pub etat: String, // "en_cours", "terminée", "interrompue"
    #[serde(alias = "etapeOrdre")]
    pub etape_ordre: Option<i32>,
    #[serde(alias = "typeIncident")]
    pub type_incident: Option<String>, // "obstacle", "coupure_reseau", etc.
    pub description: Option<String>,
    #[serde(alias = "niveauBatterie")]
    pub niveau_batterie: Option<i32>,
    #[serde(alias = "dernierePosition")]
    pub derniere_position: Option<String>,
    #[serde(alias = "forceSignal")]
    pub force_signal: Option<i32>,
}

impl HeartbeatPayloadDto {
    pub fn valider(&self) -> Result<EtatMission, AppError> {
        if self.robot_id <= 0 || self.mission_id <= 0 {
            return Err(AppError::BadRequest(
                "Les identifiants robot_id et mission_id doivent être strictement positifs.".into(),
            ));
        }

        let etat = EtatMission::parse_str(&self.etat)?;
        if etat == EtatMission::Planifiee {
            return Err(AppError::BadRequest(
                "Un heartbeat robot ne peut pas rétrograder l'état à 'planifiée'.".into(),
            ));
        }

        Ok(etat)
    }
}

/// Réponse retournée au robot après traitement du heartbeat
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatResponseDto {
    pub succes: bool,
    pub message: String,
    #[serde(rename = "missionId")]
    pub mission_id: i32,
    #[serde(rename = "etatMission")]
    pub etat_mission: String,
    #[serde(rename = "prochaineEtapeOrdre")]
    pub prochaine_etape_ordre: Option<i32>,
}
