use crate::error::AppError;
use serde::{Deserialize, Serialize};

// ==========================================
// 1. Modèles et DTOs pour les Parcelles
// ==========================================

/// Entité Parcelle conforme à la spécification (Section 2.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Parcelle {
    pub id: i32,
    pub nom: String,
    pub localisation: String,
}

/// DTO de création d'une parcelle
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateParcelleDto {
    pub nom: String,
    pub localisation: String,
}

impl CreateParcelleDto {
    pub fn valider(&self) -> Result<(), AppError> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err(AppError::BadRequest(
                "Le nom de la parcelle ne peut pas être vide.".into(),
            ));
        }
        if nom.len() < 2 || nom.len() > 100 {
            return Err(AppError::BadRequest(
                "Le nom de la parcelle doit comporter entre 2 et 100 caractères.".into(),
            ));
        }

        let loc = self.localisation.trim();
        if loc.is_empty() {
            return Err(AppError::BadRequest(
                "La localisation de la parcelle ne peut pas être vide.".into(),
            ));
        }
        Ok(())
    }
}

/// DTO de mise à jour d'une parcelle
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateParcelleDto {
    pub nom: Option<String>,
    pub localisation: Option<String>,
}

impl UpdateParcelleDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if let Some(ref nom) = self.nom {
            let nom = nom.trim();
            if nom.is_empty() || nom.len() < 2 || nom.len() > 100 {
                return Err(AppError::BadRequest(
                    "Le nom de la parcelle doit comporter entre 2 et 100 caractères.".into(),
                ));
            }
        }
        if let Some(ref loc) = self.localisation {
            let loc = loc.trim();
            if loc.is_empty() {
                return Err(AppError::BadRequest(
                    "La localisation ne peut pas être vide lorsqu'elle est spécifiée.".into(),
                ));
            }
        }
        Ok(())
    }
}

// ==========================================
// 2. Modèles et DTOs pour les Cultures
// ==========================================

/// Entité Culture conforme à la spécification (Section 2.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Culture {
    pub id: i32,
    pub nom: String,
}

/// DTO de création d'une culture
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCultureDto {
    pub nom: String,
}

impl CreateCultureDto {
    pub fn valider(&self) -> Result<(), AppError> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err(AppError::BadRequest(
                "Le nom de la culture ne peut pas être vide.".into(),
            ));
        }
        if nom.len() < 2 || nom.len() > 100 {
            return Err(AppError::BadRequest(
                "Le nom de la culture doit comporter entre 2 et 100 caractères.".into(),
            ));
        }
        Ok(())
    }
}

/// DTO de modification d'une culture
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCultureDto {
    pub nom: Option<String>,
}

impl UpdateCultureDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if let Some(ref nom) = self.nom {
            let nom = nom.trim();
            if nom.is_empty() || nom.len() < 2 || nom.len() > 100 {
                return Err(AppError::BadRequest(
                    "Le nom de la culture doit comporter entre 2 et 100 caractères.".into(),
                ));
            }
        }
        Ok(())
    }
}

// ==========================================
// 3. Modèles et DTOs pour les Zones
// ==========================================

/// Entité Zone conforme à la spécification (Section 2.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Zone {
    pub id: i32,
    pub nom: String,
    pub ordre_parcours: i32,
    pub parcelle_id: i32,
    pub culture_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub localisation: Option<String>,
}

/// DTO de création d'une zone
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateZoneDto {
    pub nom: String,
    #[serde(alias = "ordreParcours")]
    pub ordre_parcours: i32,
    #[serde(alias = "parcelleId")]
    pub parcelle_id: i32,
    #[serde(alias = "cultureId")]
    pub culture_id: i32,
    pub localisation: Option<String>,
}

impl CreateZoneDto {
    pub fn valider(&self) -> Result<(), AppError> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err(AppError::BadRequest(
                "Le nom de la zone ne peut pas être vide.".into(),
            ));
        }
        if nom.len() < 2 || nom.len() > 100 {
            return Err(AppError::BadRequest(
                "Le nom de la zone doit comporter entre 2 et 100 caractères.".into(),
            ));
        }

        if self.ordre_parcours < 1 {
            return Err(AppError::BadRequest(
                "L'ordre de parcours doit être un entier strictement positif (>= 1).".into(),
            ));
        }

        if self.parcelle_id <= 0 {
            return Err(AppError::BadRequest(
                "L'identifiant de la parcelle parente doit être valide (> 0).".into(),
            ));
        }

        if self.culture_id <= 0 {
            return Err(AppError::BadRequest(
                "L'identifiant de la culture associée doit être valide (> 0).".into(),
            ));
        }

        Ok(())
    }
}

/// DTO de mise à jour d'une zone
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateZoneDto {
    pub nom: Option<String>,
    #[serde(alias = "ordreParcours")]
    pub ordre_parcours: Option<i32>,
    #[serde(alias = "parcelleId")]
    pub parcelle_id: Option<i32>,
    #[serde(alias = "cultureId")]
    pub culture_id: Option<i32>,
    pub localisation: Option<String>,
}

impl UpdateZoneDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if let Some(ref nom) = self.nom {
            let nom = nom.trim();
            if nom.is_empty() || nom.len() < 2 || nom.len() > 100 {
                return Err(AppError::BadRequest(
                    "Le nom de la zone doit comporter entre 2 et 100 caractères.".into(),
                ));
            }
        }

        if let Some(ordre) = self.ordre_parcours
            && ordre < 1
        {
            return Err(AppError::BadRequest(
                "L'ordre de parcours doit être un entier strictement positif (>= 1).".into(),
            ));
        }

        if let Some(pid) = self.parcelle_id
            && pid <= 0
        {
            return Err(AppError::BadRequest(
                "L'identifiant de la parcelle parente doit être supérieur à 0.".into(),
            ));
        }

        if let Some(cid) = self.culture_id
            && cid <= 0
        {
            return Err(AppError::BadRequest(
                "L'identifiant de la culture associée doit être supérieur à 0.".into(),
            ));
        }

        Ok(())
    }
}

/// DTO enrichi pour la restitution d'une zone avec les noms de sa parcelle et culture
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ZoneDetailDto {
    pub id: i32,
    pub nom: String,
    #[serde(rename = "ordreParcours")]
    pub ordre_parcours: i32,
    #[serde(rename = "parcelleId")]
    pub parcelle_id: i32,
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: String,
    #[serde(rename = "cultureId")]
    pub culture_id: i32,
    #[serde(rename = "cultureNom")]
    pub culture_nom: String,
    pub localisation: Option<String>,
}
