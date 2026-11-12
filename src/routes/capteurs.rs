use crate::AppState;
use crate::error::AppError;
use crate::models::capteur::{Capteur, CreateCapteurDto};
use crate::security::extractor::AuthenticatedUser;
use axum::{Json, extract::State, http::StatusCode};

/// Liste de l'inventaire des capteurs
/// Endpoint : GET /api/capteurs
pub async fn list_capteurs_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Capteur>>, AppError> {
    let capteurs: Vec<Capteur> = sqlx::query_as(
        r#"
        SELECT id, code, type_capteur, robot_id, statut, dernier_signal, cree_le
        FROM capteurs
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(capteurs))
}

/// Enregistrement d'un nouveau capteur matériel
/// Endpoint : POST /api/capteurs
pub async fn create_capteur_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateCapteurDto>,
) -> Result<(StatusCode, Json<Capteur>), AppError> {
    let code = payload.code.trim();
    let type_capteur = payload.type_capteur.trim();
    let robot_id = payload.robot_id.unwrap_or(1);
    let statut = payload.statut.unwrap_or_else(|| "Connecté".to_string());
    let dernier_signal = "Actif".to_string();

    if code.is_empty() || type_capteur.is_empty() {
        return Err(AppError::BadRequest(
            "Le code matériel et le type de capteur sont obligatoires.".into(),
        ));
    }

    // Le robot rattaché doit exister (pas de repli silencieux sur un robot inconnu)
    let robot_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM robots WHERE id = ?")
        .bind(robot_id)
        .fetch_optional(&state.pool)
        .await?;
    if robot_existe.is_none() {
        return Err(AppError::BadRequest(format!(
            "Le robot avec l'ID {robot_id} n'existe pas."
        )));
    }

    // Vérification d'unicité
    let existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM capteurs WHERE code = ?")
        .bind(code)
        .fetch_optional(&state.pool)
        .await?;

    if existe.is_some() {
        return Err(AppError::Conflict(format!(
            "Un capteur avec l'identifiant '{code}' existe déjà."
        )));
    }

    let result = sqlx::query(
        r#"
        INSERT INTO capteurs (code, type_capteur, robot_id, statut, dernier_signal)
        VALUES (?, ?, ?, ?, ?)
        "#,
    )
    .bind(code)
    .bind(type_capteur)
    .bind(robot_id)
    .bind(&statut)
    .bind(&dernier_signal)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    let capteur = Capteur {
        id: inserted_id,
        code: code.to_string(),
        type_capteur: type_capteur.to_string(),
        robot_id,
        statut,
        dernier_signal,
        cree_le: chrono::Utc::now().to_rfc3339(),
    };

    Ok((StatusCode::CREATED, Json(capteur)))
}
