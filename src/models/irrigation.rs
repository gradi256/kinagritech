use crate::error::AppError;
use serde::{Deserialize, Serialize};

/// Structure Seuil stockée en base (Section 5.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Seuil {
    pub id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "valeurBasse")]
    pub valeur_basse: f32, // ex: 30.0
    #[serde(rename = "valeurHaute")]
    pub valeur_haute: f32, // ex: 70.0
}

/// DTO de configuration ou modification de seuil
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetSeuilDto {
    #[serde(alias = "zoneId")]
    pub zone_id: Option<i32>,
    #[serde(alias = "valeurBasse")]
    pub valeur_basse: f32,
    #[serde(alias = "valeurHaute")]
    pub valeur_haute: f32,
}

impl SetSeuilDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if self.valeur_basse < 0.0 || self.valeur_basse > 100.0 {
            return Err(AppError::BadRequest(
                "Le seuil bas doit être compris entre 0.0 et 100.0 %.".into(),
            ));
        }
        if self.valeur_haute < 0.0 || self.valeur_haute > 100.0 {
            return Err(AppError::BadRequest(
                "Le seuil haut doit être compris entre 0.0 et 100.0 %.".into(),
            ));
        }
        if self.valeur_basse >= self.valeur_haute {
            return Err(AppError::BadRequest(format!(
                "Incohérence des seuils : le seuil bas ({}%) doit être strictement inférieur au seuil haut ({}%).",
                self.valeur_basse, self.valeur_haute
            )));
        }
        Ok(())
    }
}

/// Entité Recommandation (Section 5.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Recommandation {
    pub id: i32,
    #[serde(rename = "mesureId")]
    pub mesure_id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "dateHeure")]
    pub date_heure: String,
    #[serde(rename = "statutAction")]
    pub statut_action: String,
}

/// DTO enrichi pour les recommandations
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct RecommandationDetailDto {
    pub id: i32,
    #[serde(rename = "mesureId")]
    pub mesure_id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: String,
    #[serde(rename = "indiceRelatif")]
    pub indice_relatif: f32,
    #[serde(rename = "seuilBas")]
    pub seuil_bas: f32,
    #[serde(rename = "dateHeure")]
    pub date_heure: String,
    #[serde(rename = "statutAction")]
    pub statut_action: String,
    pub decision: String,
    #[serde(rename = "decidePar")]
    pub decide_par: Option<String>,
    #[serde(rename = "decideLe")]
    pub decide_le: Option<String>,
    pub commentaire: Option<String>,
}

/// Corps de `PATCH /api/recommandations/{id}`
#[derive(Debug, Clone, Deserialize)]
pub struct DecisionRecommandationDto {
    pub decision: String,
    pub commentaire: Option<String>,
}

/// Corps de `PATCH /api/arrosages-manuels/{id}/annulation`
#[derive(Debug, Clone, Deserialize)]
pub struct AnnulationArrosageDto {
    pub motif: String,
}

/// Entité ArrosageManuel (Section 5.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ArrosageManuel {
    pub id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "utilisateurId")]
    pub utilisateur_id: i32,
    #[serde(rename = "dureeMinutes")]
    pub duree_minutes: i32,
    #[serde(rename = "dateHeure")]
    pub date_heure: String,
}

/// DTO pour consigner un arrosage manuel (POST /api/arrosages-manuels)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateArrosageManuelDto {
    #[serde(alias = "zoneId")]
    pub zone_id: i32,
    #[serde(alias = "dureeMinutes")]
    pub duree_minutes: i32,
    #[serde(alias = "dateHeure")]
    pub date_heure: Option<String>,
}

impl CreateArrosageManuelDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if self.zone_id <= 0 {
            return Err(AppError::BadRequest(
                "L'identifiant de zone doit être strictement positif.".into(),
            ));
        }
        if self.duree_minutes <= 0 || self.duree_minutes > 1440 {
            return Err(AppError::BadRequest(
                "La durée d'arrosage doit être comprise entre 1 et 1440 minutes (24h).".into(),
            ));
        }
        Ok(())
    }
}

/// Entité HistoriqueSeuil (Traçabilité des modifications par zone)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct HistoriqueSeuil {
    pub id: i32,
    #[serde(rename = "zoneId")]
    pub zone_id: i32,
    #[serde(rename = "utilisateurId")]
    pub utilisateur_id: i32,
    #[serde(rename = "utilisateurNom")]
    pub utilisateur_nom: String,
    #[serde(rename = "ancienneValeurBasse")]
    pub ancienne_valeur_basse: f32,
    #[serde(rename = "ancienneValeurHaute")]
    pub ancienne_valeur_haute: f32,
    #[serde(rename = "nouvelleValeurBasse")]
    pub nouvelle_valeur_basse: f32,
    #[serde(rename = "nouvelleValeurHaute")]
    pub nouvelle_valeur_haute: f32,
    #[serde(rename = "dateModification")]
    pub date_modification: String,
}
