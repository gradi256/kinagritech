use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    DatabaseError(sqlx::Error),
    Conflict(String),
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    TooManyRequests(String),
    Internal(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::DatabaseError(err) => write!(f, "Erreur de base de données: {err}"),
            AppError::Conflict(msg) => write!(f, "Conflit: {msg}"),
            AppError::BadRequest(msg) => write!(f, "Requête invalide: {msg}"),
            AppError::Unauthorized(msg) => write!(f, "Non autorisé: {msg}"),
            AppError::Forbidden(msg) => write!(f, "Accès interdit: {msg}"),
            AppError::NotFound(msg) => write!(f, "Ressource introuvable: {msg}"),
            AppError::TooManyRequests(msg) => write!(f, "Trop de requêtes: {msg}"),
            AppError::Internal(msg) => write!(f, "Erreur interne: {msg}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(ref db_err) = err {
            let msg = db_err.message();
            if msg.contains("UNIQUE constraint failed") {
                if msg.contains("identifiant_connexion") {
                    return AppError::Conflict(
                        "L'identifiant de connexion est déjà utilisé par un autre compte."
                            .to_string(),
                    );
                } else if msg.contains("ordre_parcours") {
                    return AppError::Conflict(
                        "Un ordre de parcours identique existe déjà pour cette parcelle."
                            .to_string(),
                    );
                } else if msg.contains("cultures.nom") {
                    return AppError::Conflict(
                        "Une culture portant ce nom existe déjà.".to_string(),
                    );
                }
                return AppError::Conflict(format!("Violation de contrainte d'unicité : {msg}"));
            }
            if msg.contains("FOREIGN KEY constraint failed") {
                return AppError::BadRequest(
                    "Contrainte d'intégrité relationnelle violée : la référence parente spécifiée n'existe pas."
                        .to_string(),
                );
            }
        }
        AppError::DatabaseError(err)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_message) = match &self {
            AppError::DatabaseError(err) => {
                tracing::error!("Erreur base de données SQLx: {:?}", err);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Une erreur interne de base de données est survenue.".to_string(),
                )
            }
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg.clone()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg.clone()),
            AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg.clone()),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
            AppError::TooManyRequests(msg) => (StatusCode::TOO_MANY_REQUESTS, msg.clone()),
            AppError::Internal(msg) => {
                tracing::error!("Erreur interne de l'application: {}", msg);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Une erreur technique interne s'est produite.".to_string(),
                )
            }
        };

        let body = Json(json!({
            "succes": false,
            "statut": "erreur",
            "message": error_message
        }));

        (status, body).into_response()
    }
}
