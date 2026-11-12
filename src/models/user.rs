use crate::error::AppError;
use serde::{Deserialize, Serialize};

/// Rôles autorisés dans l'application RoboAgri-Kin
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Administrateur,
    Gestionnaire,
}

impl Role {
    pub const ADMINISTRATEUR: &'static str = "administrateur";
    pub const GESTIONNAIRE: &'static str = "gestionnaire";

    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Administrateur => Self::ADMINISTRATEUR,
            Role::Gestionnaire => Self::GESTIONNAIRE,
        }
    }

    pub fn parse_str(s: &str) -> Result<Self, AppError> {
        match s.trim().to_lowercase().as_str() {
            "administrateur" | "admin" => Ok(Role::Administrateur),
            "gestionnaire" => Ok(Role::Gestionnaire),
            _ => Err(AppError::BadRequest(format!(
                "Rôle invalide: '{}'. Les rôles autorisés sont uniquement 'administrateur' et 'gestionnaire'.",
                s
            ))),
        }
    }
}

/// Modèle utilisateur stocké en base de données SQLite
/// Strictement conforme aux structures définies au cahier des charges (Section 1.C)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Utilisateur {
    pub id: i32,
    pub nom: String,
    pub identifiant_connexion: String,
    pub mot_de_passe_hash: String,
    pub role: String, // "administrateur" ou "gestionnaire"
}

/// DTO reçu lors de la création d'un utilisateur (Réservé Admin)
/// Conforme à la structure `CreateUtilisateurDto` du cahier des charges
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUtilisateurDto {
    pub nom: String,
    #[serde(alias = "identifiantConnexion")]
    pub identifiant_connexion: String,
    #[serde(alias = "motDePasse")]
    pub mot_de_passe: String,
    pub role: String,
}

impl CreateUtilisateurDto {
    pub fn valider(&self) -> Result<Role, AppError> {
        let nom = self.nom.trim();
        if nom.is_empty() {
            return Err(AppError::BadRequest(
                "Le champ 'nom' ne peut pas être vide.".into(),
            ));
        }
        if nom.len() < 2 || nom.len() > 100 {
            return Err(AppError::BadRequest(
                "Le champ 'nom' doit contenir entre 2 et 100 caractères.".into(),
            ));
        }

        let identifiant = self.identifiant_connexion.trim();
        if identifiant.is_empty() {
            return Err(AppError::BadRequest(
                "L'identifiant de connexion ne peut pas être vide.".into(),
            ));
        }
        if identifiant.len() < 3 || identifiant.len() > 50 {
            return Err(AppError::BadRequest(
                "L'identifiant de connexion doit contenir entre 3 et 50 caractères.".into(),
            ));
        }
        if !identifiant
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
        {
            return Err(AppError::BadRequest(
                "L'identifiant de connexion ne doit contenir que des caractères alphanumériques, tirets ou underscores.".into(),
            ));
        }

        if self.mot_de_passe.len() < 8 {
            return Err(AppError::BadRequest(
                "Le mot de passe doit comporter au moins 8 caractères.".into(),
            ));
        }

        Role::parse_str(&self.role)
    }
}

/// DTO reçu lors de la modification d'un compte utilisateur (PUT /api/utilisateurs/:id)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateUtilisateurDto {
    pub nom: Option<String>,
    #[serde(alias = "identifiantConnexion")]
    pub identifiant_connexion: Option<String>,
    #[serde(alias = "motDePasse")]
    pub mot_de_passe: Option<String>,
    pub role: Option<String>,
}

impl UpdateUtilisateurDto {
    pub fn valider(&self) -> Result<Option<Role>, AppError> {
        if let Some(ref nom) = self.nom {
            let nom = nom.trim();
            if nom.is_empty() || nom.len() < 2 || nom.len() > 100 {
                return Err(AppError::BadRequest(
                    "Le champ 'nom' doit comporter entre 2 et 100 caractères.".into(),
                ));
            }
        }

        if let Some(ref id) = self.identifiant_connexion {
            let id = id.trim();
            if id.len() < 3 || id.len() > 50 {
                return Err(AppError::BadRequest(
                    "L'identifiant de connexion doit contenir entre 3 et 50 caractères.".into(),
                ));
            }
            if !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
            {
                return Err(AppError::BadRequest(
                    "L'identifiant de connexion ne doit contenir que des caractères alphanumériques, tirets ou underscores.".into(),
                ));
            }
        }

        if let Some(ref mdp) = self.mot_de_passe
            && !mdp.is_empty()
            && mdp.len() < 8
        {
            return Err(AppError::BadRequest(
                "Le mot de passe doit comporter au moins 8 caractères s'il est renseigné.".into(),
            ));
        }

        match self.role.as_deref() {
            Some(r) => Role::parse_str(r).map(Some),
            None => Ok(None),
        }
    }
}

/// Payload reçu pour la tentative d'authentification (POST /api/auth/login)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginDto {
    #[serde(alias = "identifiantConnexion")]
    pub identifiant_connexion: String,
    #[serde(alias = "motDePasse")]
    pub mot_de_passe: String,
}

impl LoginDto {
    pub fn valider(&self) -> Result<(), AppError> {
        if self.identifiant_connexion.trim().is_empty() || self.mot_de_passe.is_empty() {
            return Err(AppError::BadRequest(
                "Identifiant de connexion et mot de passe requis.".into(),
            ));
        }
        Ok(())
    }
}

/// Réponse retournée après authentification réussie
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponseDto {
    pub jeton: String,
    pub token: String,
    pub role: String,
    pub nom: String,
    #[serde(rename = "identifiantConnexion")]
    pub identifiant_connexion: String,
    #[serde(rename = "expiresEn")]
    pub expires_en: i64,
}

/// Réponse publique décrivant un compte utilisateur (sans mot de passe hashé)
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct UtilisateurResponseDto {
    pub id: i32,
    pub nom: String,
    #[serde(rename = "identifiantConnexion")]
    pub identifiant_connexion: String,
    pub role: String,
    pub actif: bool,
}

impl UtilisateurResponseDto {
    pub fn from_utilisateur(u: Utilisateur, actif: bool) -> Self {
        Self {
            id: u.id,
            nom: u.nom,
            identifiant_connexion: u.identifiant_connexion,
            role: u.role,
            actif,
        }
    }
}

/// Corps de `PATCH /api/utilisateurs/{id}/statut`
#[derive(Debug, Clone, Deserialize)]
pub struct StatutUtilisateurDto {
    pub actif: bool,
}

/// Statuts possibles d'une demande de compte (table `demandes_compte`)
pub const STATUTS_DEMANDE: [&str; 3] = ["en_attente", "approuvee", "rejetee"];

/// Corps de `POST /api/auth/demandes-compte` (public). Aucun champ de rôle n'est lu :
/// un éventuel `role` envoyé par le client est ignoré, le compte approuvé sera toujours
/// `gestionnaire` (SQ01 : seul un administrateur crée les comptes, par approbation).
#[derive(Debug, Clone, Deserialize)]
pub struct DemandeCompteDto {
    pub nom: String,
    #[serde(alias = "identifiantConnexion")]
    pub identifiant_connexion: String,
    #[serde(alias = "motDePasse")]
    pub mot_de_passe: String,
    pub motif: Option<String>,
}

impl DemandeCompteDto {
    /// Mêmes règles que la création d'un compte par un administrateur ; renvoie le motif
    /// nettoyé (`None` s'il est vide).
    pub fn valider(&self) -> Result<Option<String>, AppError> {
        CreateUtilisateurDto {
            nom: self.nom.clone(),
            identifiant_connexion: self.identifiant_connexion.clone(),
            mot_de_passe: self.mot_de_passe.clone(),
            role: Role::GESTIONNAIRE.to_string(),
        }
        .valider()?;

        let motif = self
            .motif
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty());
        if motif.is_some_and(|m| m.chars().count() > 500) {
            return Err(AppError::BadRequest(
                "Le motif de la demande ne doit pas dépasser 500 caractères.".into(),
            ));
        }
        Ok(motif.map(str::to_string))
    }
}

/// Corps de `PATCH /api/demandes-compte/{id}` (administrateur)
#[derive(Debug, Clone, Deserialize)]
pub struct DecisionDemandeDto {
    pub decision: String,
    #[serde(rename = "motifRejet")]
    pub motif_rejet: Option<String>,
}

/// Demande de compte telle que renvoyée aux administrateurs (jamais le hash du mot de passe)
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DemandeCompteResponseDto {
    pub id: i64,
    pub nom: String,
    #[serde(rename = "identifiantConnexion")]
    pub identifiant_connexion: String,
    pub motif: Option<String>,
    pub statut: String,
    #[serde(rename = "motifRejet")]
    pub motif_rejet: Option<String>,
    /// Nom de l'administrateur qui a traité la demande
    #[serde(rename = "traitePar")]
    pub traite_par: Option<String>,
    #[serde(rename = "traiteLe")]
    pub traite_le: Option<String>,
    #[serde(rename = "utilisateurId")]
    pub utilisateur_id: Option<i64>,
    #[serde(rename = "creeLe")]
    pub cree_le: String,
}
