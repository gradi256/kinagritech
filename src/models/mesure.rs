use serde::{Deserialize, Serialize};

/// Payload reçu lors d'un événement de mesure transmis par le robot ESP32
/// Conforme à la spécification (Section 4.C) et aux règles anti-doublons (SQ12, SQ14, SQ16)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MesurePayload {
    #[serde(alias = "versionSchema")]
    pub version_schema: String,

    #[serde(default = "default_type_evenement", alias = "typeEvenement")]
    pub type_evenement: String,

    #[serde(alias = "robotId")]
    pub robot_id: i32,

    #[serde(default = "default_boot_id", alias = "bootId")]
    pub boot_id: String,

    #[serde(alias = "missionId")]
    pub mission_id: i32,

    #[serde(alias = "etapeId")]
    pub etape_id: Option<i32>,

    #[serde(alias = "zoneId")]
    pub zone_id: i32,

    #[serde(default = "default_capteur_id", alias = "capteurId")]
    pub capteur_id: String,

    #[serde(alias = "numeroSequence", alias = "sequenceNumber")]
    pub numero_sequence: i32,

    #[serde(alias = "valeurBrute")]
    pub valeur_brute: f32,

    #[serde(alias = "indiceRelatif")]
    pub indice_relatif: f32,

    pub statut: String, // "valide" ou "invalide"

    #[serde(alias = "statutSonde")]
    pub statut_sonde: Option<String>,

    pub horodatage: String,
}

fn default_type_evenement() -> String {
    "mesure_humidite".to_string()
}

fn default_boot_id() -> String {
    "boot_default".to_string()
}

fn default_capteur_id() -> String {
    "sonde_capacitive_1".to_string()
}

impl MesurePayload {
    /// Validation de la qualité des données (fraîcheur, étalonnage, domaine 0..100%, sonde fonctionnelle)
    pub fn evaluer_qualite(&mut self) -> (bool, Option<String>) {
        // 1. Contrôle du domaine physique (l'indice relatif doit être compris entre 0 et 100 %)
        if self.indice_relatif < 0.0 || self.indice_relatif > 100.0 || self.valeur_brute < 0.0 {
            self.statut = "invalide".to_string();
            return (
                false,
                Some(format!(
                    "Valeur hors domaine : valeur_brute={}, indice_relatif={}% (plage attendue : 0 à 100%).",
                    self.valeur_brute, self.indice_relatif
                )),
            );
        }

        // 2. Contrôle du statut matériel de la sonde
        if let Some(ref sonde_status) = self.statut_sonde {
            let s = sonde_status.trim().to_lowercase();
            if s == "defectueuse" || s == "hors_domaine" || s == "perimee" || s == "sans_etalonnage"
            {
                self.statut = "invalide".to_string();
                return (
                    false,
                    Some(format!(
                        "Anomalie capteur : statut de la sonde déclaré '{}'.",
                        sonde_status
                    )),
                );
            }
        }

        // 3. Déclaration directe du statut dans le payload
        if self.statut.trim().to_lowercase() == "invalide" {
            return (
                false,
                Some("Mesure marquée explicitement comme invalide par le robot.".to_string()),
            );
        }

        self.statut = "valide".to_string();
        (true, None)
    }

    /// Vérifie si deux mesures avec le même triptyque sont strictement identiques (doublon réseau)
    /// ou contradictoires (conflit de données)
    pub fn est_identique_a(&self, autre: &Mesure) -> bool {
        self.mission_id == autre.mission_id
            && self.zone_id == autre.zone_id
            && (self.valeur_brute - autre.valeur_brute).abs() < 0.001
            && (self.indice_relatif - autre.indice_relatif).abs() < 0.001
            && self.statut == autre.statut
    }
}

/// Entité Mesure stockée en base de données
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Mesure {
    pub id: i32,
    pub version_schema: String,
    pub type_evenement: String,
    pub robot_id: i32,
    pub boot_id: String,
    pub numero_sequence: i32,
    pub mission_id: i32,
    pub etape_id: Option<i32>,
    pub zone_id: i32,
    pub capteur_id: String,
    pub valeur_brute: f32,
    pub indice_relatif: f32,
    pub statut: String,
    pub horodatage: String,
}

/// Réponse d'acquittement émise au robot ESP32
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventAckDto {
    pub succes: bool,
    pub acquittement: bool,
    pub message: String,
    pub statut: String, // "enregistre" ou "deja_traite"
    #[serde(rename = "mesureId")]
    pub mesure_id: i32,
    pub doublon: bool,
    pub qualite: String, // "valide" ou "invalide"
}

/// Mesure enrichie du nom de zone et de parcelle et du capteur rattaché (GET /api/mesures).
/// Les champs de `Mesure` restent à plat, en snake_case, comme avant.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct MesureDetailDto {
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub mesure: Mesure,
    #[serde(rename = "zoneNom")]
    pub zone_nom: String,
    #[serde(rename = "parcelleNom")]
    pub parcelle_nom: String,
    /// Capteur d'inventaire rattaché (phase 5) : `null` si le texte reçu ne correspond à aucun code.
    #[serde(rename = "capteurRef")]
    pub capteur_ref: Option<i32>,
    #[serde(rename = "capteurCode")]
    pub capteur_code: Option<String>,
    #[serde(rename = "capteurLibelle")]
    pub capteur_libelle: Option<String>,
}
