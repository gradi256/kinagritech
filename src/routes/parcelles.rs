use crate::AppState;
use crate::error::AppError;
use crate::models::agriculture::{CreateParcelleDto, Parcelle, UpdateParcelleDto};
use crate::security::extractor::{AdminUser, AuthenticatedUser};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

/// Création d'une nouvelle parcelle agricole
/// Endpoint : POST /api/parcelles
pub async fn create_parcelle_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateParcelleDto>,
) -> Result<(StatusCode, Json<Parcelle>), AppError> {
    payload.valider()?;

    let nom = payload.nom.trim();
    let localisation = payload.localisation.trim();

    let result = sqlx::query(
        r#"
        INSERT INTO parcelles (nom, localisation)
        VALUES (?, ?)
        "#,
    )
    .bind(nom)
    .bind(localisation)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    tracing::info!(
        parcelle_id = inserted_id,
        nom = nom,
        "Parcelle créée avec succès."
    );

    let parcelle = Parcelle {
        id: inserted_id,
        nom: nom.to_string(),
        localisation: localisation.to_string(),
    };

    Ok((StatusCode::CREATED, Json(parcelle)))
}

/// Consultation de l'ensemble des parcelles
/// Endpoint : GET /api/parcelles
pub async fn list_parcelles_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Parcelle>>, AppError> {
    let parcelles: Vec<Parcelle> = sqlx::query_as(
        r#"
        SELECT id, nom, localisation
        FROM parcelles
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(parcelles))
}

/// Consultation d'une parcelle par son identifiant
/// Endpoint : GET /api/parcelles/:id
pub async fn get_parcelle_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<Parcelle>, AppError> {
    let parcelle: Option<Parcelle> = sqlx::query_as(
        r#"
        SELECT id, nom, localisation
        FROM parcelles
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    match parcelle {
        Some(p) => Ok(Json(p)),
        None => Err(AppError::NotFound(format!(
            "Parcelle avec l'ID {id} introuvable."
        ))),
    }
}

/// Modification d'une parcelle existante (administrateur)
/// Endpoint : PUT /api/parcelles/:id
pub async fn update_parcelle_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<Parcelle>, AppError> {
    let payload: UpdateParcelleDto = crate::routes::parse_corps(corps)?;
    payload.valider()?;

    let parcelle_existante: Option<Parcelle> = sqlx::query_as(
        r#"
        SELECT id, nom, localisation
        FROM parcelles
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let mut parcelle = match parcelle_existante {
        Some(p) => p,
        None => {
            return Err(AppError::NotFound(format!(
                "Parcelle avec l'ID {id} introuvable."
            )));
        }
    };

    if let Some(ref new_nom) = payload.nom {
        parcelle.nom = new_nom.trim().to_string();
    }
    if let Some(ref new_loc) = payload.localisation {
        parcelle.localisation = new_loc.trim().to_string();
    }

    sqlx::query(
        r#"
        UPDATE parcelles
        SET nom = ?, localisation = ?, mis_a_jour_le = CURRENT_TIMESTAMP
        WHERE id = ?
        "#,
    )
    .bind(&parcelle.nom)
    .bind(&parcelle.localisation)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(parcelle_id = id, "Parcelle mise à jour avec succès.");

    Ok(Json(parcelle))
}

/// Suppression d'une parcelle existante
/// Endpoint : DELETE /api/parcelles/:id
pub async fn delete_parcelle_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    let existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM parcelles WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;

    if existe.is_none() {
        return Err(AppError::NotFound(format!(
            "Parcelle avec l'ID {id} introuvable."
        )));
    }

    sqlx::query("DELETE FROM parcelles WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await?;

    tracing::info!(parcelle_id = id, "Parcelle supprimée avec succès.");
    Ok(StatusCode::NO_CONTENT)
}
