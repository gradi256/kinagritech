use serde::{Deserialize, Serialize};

/// Représentation d'un capteur matériel en base de données
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Capteur {
    pub id: i32,
    pub code: String,
    #[serde(rename = "typeCapteur")]
    pub type_capteur: String,
    #[serde(rename = "robotId")]
    pub robot_id: i32,
    pub statut: String,
    #[serde(rename = "dernierSignal")]
    pub dernier_signal: String,
    #[serde(rename = "creeLe")]
    pub cree_le: String,
}

/// DTO de création d'un nouveau capteur matériel
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCapteurDto {
    #[serde(alias = "hardwareId")]
    pub code: String,
    #[serde(alias = "type")]
    pub type_capteur: String,
    #[serde(alias = "robot", alias = "robotId")]
    pub robot_id: Option<i32>,
    pub statut: Option<String>,
}
