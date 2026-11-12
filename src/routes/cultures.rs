use crate::AppState;
use crate::error::AppError;
use crate::models::agriculture::{CreateCultureDto, Culture, UpdateCultureDto};
use crate::security::extractor::AuthenticatedUser;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

/// Création d'un nouveau type de culture
/// Endpoint : POST /api/cultures
pub async fn create_culture_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateCultureDto>,
) -> Result<(StatusCode, Json<Culture>), AppError> {
    payload.valider()?;

    let nom = payload.nom.trim();

    // Vérification préalable d'unicité du nom de la culture
    let existe: Option<(i32,)> =
        sqlx::query_as("SELECT id FROM cultures WHERE LOWER(nom) = LOWER(?)")
            .bind(nom)
            .fetch_optional(&state.pool)
            .await?;

    if existe.is_some() {
        return Err(AppError::Conflict(format!(
            "Une culture portant le nom '{nom}' existe déjà."
        )));
    }

    let result = sqlx::query(
        r#"
        INSERT INTO cultures (nom)
        VALUES (?)
        "#,
    )
    .bind(nom)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    tracing::info!(
        culture_id = inserted_id,
        nom = nom,
        "Culture créée avec succès."
    );

    let culture = Culture {
        id: inserted_id,
        nom: nom.to_string(),
    };

    Ok((StatusCode::CREATED, Json(culture)))
}

/// Consultation de l'ensemble des cultures référencées
/// Endpoint : GET /api/cultures
pub async fn list_cultures_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Culture>>, AppError> {
    let cultures: Vec<Culture> = sqlx::query_as(
        r#"
        SELECT id, nom
        FROM cultures
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(cultures))
}

/// Consultation d'une culture par son identifiant
/// Endpoint : GET /api/cultures/:id
pub async fn get_culture_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Culture>, AppError> {
    let culture: Option<Culture> = sqlx::query_as(
        r#"
        SELECT id, nom
        FROM cultures
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    match culture {
        Some(c) => Ok(Json(c)),
        None => Err(AppError::NotFound(format!(
            "Culture avec l'ID {id} introuvable."
        ))),
    }
}

/// Modification d'une culture existante
/// Endpoint : PUT /api/cultures/:id
pub async fn update_culture_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(payload): Json<UpdateCultureDto>,
) -> Result<Json<Culture>, AppError> {
    payload.valider()?;

    let culture_existante: Option<Culture> = sqlx::query_as(
        r#"
        SELECT id, nom
        FROM cultures
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let mut culture = match culture_existante {
        Some(c) => c,
        None => {
            return Err(AppError::NotFound(format!(
                "Culture avec l'ID {id} introuvable."
            )));
        }
    };

    if let Some(ref new_nom) = payload.nom {
        let new_nom_trimmed = new_nom.trim();
        if !new_nom_trimmed.eq_ignore_ascii_case(&culture.nom) {
            let doublon: Option<(i32,)> =
                sqlx::query_as("SELECT id FROM cultures WHERE LOWER(nom) = LOWER(?) AND id != ?")
                    .bind(new_nom_trimmed)
                    .bind(id)
                    .fetch_optional(&state.pool)
                    .await?;

            if doublon.is_some() {
                return Err(AppError::Conflict(format!(
                    "Une autre culture porte déjà le nom '{new_nom_trimmed}'."
                )));
            }
        }
        culture.nom = new_nom_trimmed.to_string();
    }

    sqlx::query(
        r#"
        UPDATE cultures
        SET nom = ?
        WHERE id = ?
        "#,
    )
    .bind(&culture.nom)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(culture_id = id, "Culture mise à jour avec succès.");

    Ok(Json(culture))
}
