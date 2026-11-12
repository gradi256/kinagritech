use crate::error::AppError;
use serde::{Deserialize, Serialize};

/// Représentation d'un capteur matériel en base de données.
/// Les champs détaillés (phase 5) sont facultatifs : `null` tant qu'ils ne sont pas renseignés.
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
    pub libelle: Option<String>,
    pub modele: Option<String>,
    pub fabricant: Option<String>,
    #[serde(rename = "numeroSerie")]
    pub numero_serie: Option<String>,
    #[serde(rename = "uniteMesure")]
    pub unite_mesure: Option<String>,
    #[serde(rename = "plageMin")]
    pub plage_min: Option<f64>,
    #[serde(rename = "plageMax")]
    pub plage_max: Option<f64>,
    #[serde(rename = "precisionMesure")]
    pub precision_mesure: Option<f64>,
    #[serde(rename = "dateInstallation")]
    pub date_installation: Option<String>,
    #[serde(rename = "dateDernierEtalonnage")]
    pub date_dernier_etalonnage: Option<String>,
    #[serde(rename = "zoneId")]
    pub zone_id: Option<i32>,
    #[serde(rename = "zoneNom")]
    pub zone_nom: Option<String>,
    pub remarques: Option<String>,
    #[serde(rename = "misAJourLe")]
    pub mis_a_jour_le: Option<String>,
}

/// Fiche d'un capteur (`GET /api/capteurs/{id}`) : le capteur et ses mesures rattachées.
#[derive(Debug, Clone, Serialize)]
pub struct CapteurFicheDto {
    #[serde(flatten)]
    pub capteur: Capteur,
    #[serde(rename = "robotNom")]
    pub robot_nom: Option<String>,
    #[serde(rename = "nombreMesures")]
    pub nombre_mesures: i64,
    #[serde(rename = "derniereMesure")]
    pub derniere_mesure: Option<String>,
}

/// Champs détaillés communs à la création et à la modification d'un capteur.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetailsCapteurDto {
    pub libelle: Option<String>,
    pub modele: Option<String>,
    pub fabricant: Option<String>,
    #[serde(alias = "numeroSerie")]
    pub numero_serie: Option<String>,
    #[serde(alias = "uniteMesure")]
    pub unite_mesure: Option<String>,
    #[serde(alias = "plageMin")]
    pub plage_min: Option<f64>,
    #[serde(alias = "plageMax")]
    pub plage_max: Option<f64>,
    #[serde(alias = "precisionMesure")]
    pub precision_mesure: Option<f64>,
    #[serde(alias = "dateInstallation")]
    pub date_installation: Option<String>,
    #[serde(alias = "dateDernierEtalonnage")]
    pub date_dernier_etalonnage: Option<String>,
    #[serde(alias = "zoneId")]
    pub zone_id: Option<i32>,
    pub remarques: Option<String>,
}

/// Détails validés et normalisés (textes rognés, chaînes vides ramenées à `None`).
#[derive(Debug, Clone, Default)]
pub struct DetailsCapteur {
    pub libelle: Option<String>,
    pub modele: Option<String>,
    pub fabricant: Option<String>,
    pub numero_serie: Option<String>,
    pub unite_mesure: Option<String>,
    pub plage_min: Option<f64>,
    pub plage_max: Option<f64>,
    pub precision_mesure: Option<f64>,
    pub date_installation: Option<String>,
    pub date_dernier_etalonnage: Option<String>,
    pub zone_id: Option<i32>,
    pub remarques: Option<String>,
}

/// Texte facultatif : rogné, vide → `None`, longueur maximale contrôlée.
fn texte_facultatif(
    valeur: &Option<String>,
    libelle: &str,
    max: usize,
) -> Result<Option<String>, AppError> {
    match valeur.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) if t.chars().count() > max => Err(AppError::BadRequest(format!(
            "{libelle} ne doit pas dépasser {max} caractères."
        ))),
        Some(t) => Ok(Some(t.to_string())),
    }
}

/// Date facultative au format `AAAA-MM-JJ`.
fn date_facultative(valeur: &Option<String>, libelle: &str) -> Result<Option<String>, AppError> {
    match valeur.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
            .map(|d| Some(d.format("%Y-%m-%d").to_string()))
            .map_err(|_| {
                AppError::BadRequest(format!(
                    "{libelle} doit être une date valide au format AAAA-MM-JJ."
                ))
            }),
    }
}

impl DetailsCapteurDto {
    pub fn valider(&self) -> Result<DetailsCapteur, AppError> {
        // Une unité transmise ne peut pas être vide (une unité absente reste permise pour les
        // clients existants qui ne connaissent pas les champs détaillés).
        if let Some(unite) = &self.unite_mesure
            && unite.trim().is_empty()
        {
            return Err(AppError::BadRequest(
                "L'unité de mesure ne peut pas être vide lorsqu'elle est indiquée.".into(),
            ));
        }

        for (valeur, libelle) in [
            (self.plage_min, "La borne minimale de la plage de mesure"),
            (self.plage_max, "La borne maximale de la plage de mesure"),
            (self.precision_mesure, "La précision"),
        ] {
            if let Some(v) = valeur
                && !v.is_finite()
            {
                return Err(AppError::BadRequest(format!(
                    "{libelle} doit être un nombre."
                )));
            }
        }
        if let (Some(min), Some(max)) = (self.plage_min, self.plage_max)
            && min >= max
        {
            return Err(AppError::BadRequest(
                "La plage de mesure est invalide : le minimum doit être strictement inférieur au maximum."
                    .into(),
            ));
        }
        if let Some(p) = self.precision_mesure
            && p < 0.0
        {
            return Err(AppError::BadRequest(
                "La précision doit être un nombre positif ou nul.".into(),
            ));
        }

        let date_installation =
            date_facultative(&self.date_installation, "La date d'installation")?;
        let date_dernier_etalonnage = date_facultative(
            &self.date_dernier_etalonnage,
            "La date du dernier étalonnage",
        )?;
        if let (Some(installation), Some(etalonnage)) =
            (&date_installation, &date_dernier_etalonnage)
            && etalonnage < installation
        {
            return Err(AppError::BadRequest(
                "La date du dernier étalonnage ne peut pas précéder la date d'installation.".into(),
            ));
        }

        if let Some(zid) = self.zone_id
            && zid <= 0
        {
            return Err(AppError::BadRequest(
                "L'identifiant de la zone d'affectation doit être supérieur à 0.".into(),
            ));
        }

        Ok(DetailsCapteur {
            libelle: texte_facultatif(&self.libelle, "Le libellé", 100)?,
            modele: texte_facultatif(&self.modele, "Le modèle", 100)?,
            fabricant: texte_facultatif(&self.fabricant, "Le fabricant", 100)?,
            numero_serie: texte_facultatif(&self.numero_serie, "Le numéro de série", 100)?,
            unite_mesure: texte_facultatif(&self.unite_mesure, "L'unité de mesure", 20)?,
            plage_min: self.plage_min,
            plage_max: self.plage_max,
            precision_mesure: self.precision_mesure,
            date_installation,
            date_dernier_etalonnage,
            zone_id: self.zone_id,
            remarques: texte_facultatif(&self.remarques, "Les remarques", 500)?,
        })
    }
}

/// DTO de création d'un nouveau capteur matériel
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCapteurDto {
    #[serde(alias = "hardwareId")]
    pub code: String,
    #[serde(alias = "type", alias = "typeCapteur")]
    pub type_capteur: String,
    #[serde(alias = "robot", alias = "robotId")]
    pub robot_id: Option<i32>,
    pub statut: Option<String>,
    #[serde(flatten)]
    pub details: DetailsCapteurDto,
}

/// DTO de modification d'un capteur (remplacement complet des champs modifiables).
/// Le code n'est pas modifiable : s'il est transmis, il doit être identique au code actuel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCapteurDto {
    #[serde(alias = "hardwareId")]
    pub code: Option<String>,
    #[serde(alias = "type", alias = "typeCapteur")]
    pub type_capteur: String,
    #[serde(alias = "robot", alias = "robotId")]
    pub robot_id: i32,
    pub statut: Option<String>,
    #[serde(flatten)]
    pub details: DetailsCapteurDto,
}
