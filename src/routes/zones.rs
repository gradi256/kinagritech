use crate::AppState;
use crate::error::AppError;
use crate::models::agriculture::{CreateZoneDto, UpdateZoneDto, Zone, ZoneDetailDto};
use crate::security::extractor::{AdminUser, AuthenticatedUser};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ZoneQuery {
    pub parcelle_id: Option<i32>,
}

/// Création d'une nouvelle zone avec vérification stricte de rattachement
/// Endpoint : POST /api/zones
pub async fn create_zone_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateZoneDto>,
) -> Result<(StatusCode, Json<Zone>), AppError> {
    payload.valider()?;

    let nom = payload.nom.trim();

    // 1. Validateur de rattachement : Vérification de l'existence de la parcelle parente
    let parcelle_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM parcelles WHERE id = ?")
        .bind(payload.parcelle_id)
        .fetch_optional(&state.pool)
        .await?;

    if parcelle_existe.is_none() {
        tracing::warn!(
            parcelle_id = payload.parcelle_id,
            "Rejet de la création de zone : parcelle parente inexistante."
        );
        return Err(AppError::BadRequest(format!(
            "Rattachement impossible : La parcelle parente avec l'ID {} n'existe pas.",
            payload.parcelle_id
        )));
    }

    // 2. Validateur de rattachement : Vérification de l'existence de la culture associée
    let culture_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM cultures WHERE id = ?")
        .bind(payload.culture_id)
        .fetch_optional(&state.pool)
        .await?;

    if culture_existe.is_none() {
        tracing::warn!(
            culture_id = payload.culture_id,
            "Rejet de la création de zone : culture associée inexistante."
        );
        return Err(AppError::BadRequest(format!(
            "Rattachement impossible : La culture spécifiée avec l'ID {} n'existe pas.",
            payload.culture_id
        )));
    }

    // 3. Gestion et intégrité de l'ordre de parcours : Vérification d'unicité au sein de la parcelle
    let conflit_ordre: Option<(i32,)> =
        sqlx::query_as("SELECT id FROM zones WHERE parcelle_id = ? AND ordre_parcours = ?")
            .bind(payload.parcelle_id)
            .bind(payload.ordre_parcours)
            .fetch_optional(&state.pool)
            .await?;

    if conflit_ordre.is_some() {
        tracing::warn!(
            parcelle_id = payload.parcelle_id,
            ordre_parcours = payload.ordre_parcours,
            "Rejet : conflit sur l'ordre de parcours au sein de la parcelle."
        );
        return Err(AppError::Conflict(format!(
            "L'ordre de parcours {} est déjà assigné à une zone dans la parcelle {}.",
            payload.ordre_parcours, payload.parcelle_id
        )));
    }

    // 4. Insertion en base de données
    let result = sqlx::query(
        r#"
        INSERT INTO zones (nom, localisation, ordre_parcours, parcelle_id, culture_id)
        VALUES (?, ?, ?, ?, ?)
        "#,
    )
    .bind(nom)
    .bind(&payload.localisation)
    .bind(payload.ordre_parcours)
    .bind(payload.parcelle_id)
    .bind(payload.culture_id)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    tracing::info!(
        zone_id = inserted_id,
        nom = nom,
        parcelle_id = payload.parcelle_id,
        ordre_parcours = payload.ordre_parcours,
        "Zone agricole créée et rattachée avec succès."
    );

    let zone = Zone {
        id: inserted_id,
        nom: nom.to_string(),
        ordre_parcours: payload.ordre_parcours,
        parcelle_id: payload.parcelle_id,
        culture_id: payload.culture_id,
        localisation: payload.localisation,
    };

    Ok((StatusCode::CREATED, Json(zone)))
}

/// Consultation de l'ensemble des zones (avec filtrage optionnel par parcelle_id)
/// Endpoint : GET /api/zones
pub async fn list_zones_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Query(query): Query<ZoneQuery>,
) -> Result<Json<Vec<ZoneDetailDto>>, AppError> {
    let zones = if let Some(pid) = query.parcelle_id {
        sqlx::query_as::<_, ZoneDetailDto>(
            r#"
            SELECT 
                z.id, 
                z.nom, 
                z.ordre_parcours, 
                z.parcelle_id, 
                p.nom AS parcelle_nom, 
                z.culture_id, 
                c.nom AS culture_nom, 
                z.localisation
            FROM zones z
            JOIN parcelles p ON z.parcelle_id = p.id
            JOIN cultures c ON z.culture_id = c.id
            WHERE z.parcelle_id = ?
            ORDER BY z.ordre_parcours ASC
            "#,
        )
        .bind(pid)
        .fetch_all(&state.pool)
        .await?
    } else {
        sqlx::query_as::<_, ZoneDetailDto>(
            r#"
            SELECT 
                z.id, 
                z.nom, 
                z.ordre_parcours, 
                z.parcelle_id, 
                p.nom AS parcelle_nom, 
                z.culture_id, 
                c.nom AS culture_nom, 
                z.localisation
            FROM zones z
            JOIN parcelles p ON z.parcelle_id = p.id
            JOIN cultures c ON z.culture_id = c.id
            ORDER BY z.parcelle_id ASC, z.ordre_parcours ASC
            "#,
        )
        .fetch_all(&state.pool)
        .await?
    };

    Ok(Json(zones))
}

/// Consultation d'une zone par son identifiant
/// Endpoint : GET /api/zones/:id
pub async fn get_zone_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<ZoneDetailDto>, AppError> {
    let zone: Option<ZoneDetailDto> = sqlx::query_as(
        r#"
        SELECT 
            z.id, 
            z.nom, 
            z.ordre_parcours, 
            z.parcelle_id, 
            p.nom AS parcelle_nom, 
            z.culture_id, 
            c.nom AS culture_nom, 
            z.localisation
        FROM zones z
        JOIN parcelles p ON z.parcelle_id = p.id
        JOIN cultures c ON z.culture_id = c.id
        WHERE z.id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    match zone {
        Some(z) => Ok(Json(z)),
        None => Err(AppError::NotFound(format!(
            "Zone avec l'ID {id} introuvable."
        ))),
    }
}

/// Modification d'une zone avec revérification des rattachements et de l'ordre de parcours
/// (administrateur)
/// Endpoint : PUT /api/zones/:id
pub async fn update_zone_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<Zone>, AppError> {
    let payload: UpdateZoneDto = crate::routes::parse_corps(corps)?;
    payload.valider()?;

    // 1. Vérification de l'existence de la zone ciblée
    let zone_existante: Option<Zone> = sqlx::query_as(
        r#"
        SELECT id, nom, ordre_parcours, parcelle_id, culture_id, localisation
        FROM zones
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;

    let mut zone = match zone_existante {
        Some(z) => z,
        None => {
            return Err(AppError::NotFound(format!(
                "Zone avec l'ID {id} introuvable."
            )));
        }
    };

    // 2. Vérification du rattachement parcelle si modifié
    if let Some(nouveau_pid) = payload.parcelle_id
        && nouveau_pid != zone.parcelle_id
    {
        let parcelle_existe: Option<(i32,)> =
            sqlx::query_as("SELECT id FROM parcelles WHERE id = ?")
                .bind(nouveau_pid)
                .fetch_optional(&state.pool)
                .await?;

        if parcelle_existe.is_none() {
            return Err(AppError::BadRequest(format!(
                "Rattachement impossible : La nouvelle parcelle avec l'ID {} n'existe pas.",
                nouveau_pid
            )));
        }
        zone.parcelle_id = nouveau_pid;
    }

    // 3. Vérification du rattachement culture si modifié
    if let Some(nouvelle_cid) = payload.culture_id
        && nouvelle_cid != zone.culture_id
    {
        let culture_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM cultures WHERE id = ?")
            .bind(nouvelle_cid)
            .fetch_optional(&state.pool)
            .await?;

        if culture_existe.is_none() {
            return Err(AppError::BadRequest(format!(
                "Rattachement impossible : La nouvelle culture avec l'ID {} n'existe pas.",
                nouvelle_cid
            )));
        }
        zone.culture_id = nouvelle_cid;
    }

    // 4. Vérification et intégrité de l'ordre de parcours
    if let Some(nouvel_ordre) = payload.ordre_parcours
        && (nouvel_ordre != zone.ordre_parcours || payload.parcelle_id.is_some())
    {
        let conflit: Option<(i32,)> = sqlx::query_as(
            "SELECT id FROM zones WHERE parcelle_id = ? AND ordre_parcours = ? AND id != ?",
        )
        .bind(zone.parcelle_id)
        .bind(nouvel_ordre)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?;

        if conflit.is_some() {
            return Err(AppError::Conflict(format!(
                "L'ordre de parcours {} est déjà assigné à une autre zone dans la parcelle {}.",
                nouvel_ordre, zone.parcelle_id
            )));
        }
        zone.ordre_parcours = nouvel_ordre;
    }

    if let Some(ref new_nom) = payload.nom {
        zone.nom = new_nom.trim().to_string();
    }

    if payload.localisation.is_some() {
        zone.localisation = payload.localisation;
    }

    // 5. Exécution de la mise à jour
    sqlx::query(
        r#"
        UPDATE zones
        SET nom = ?, ordre_parcours = ?, parcelle_id = ?, culture_id = ?, localisation = ?, mis_a_jour_le = CURRENT_TIMESTAMP
        WHERE id = ?
        "#,
    )
    .bind(&zone.nom)
    .bind(zone.ordre_parcours)
    .bind(zone.parcelle_id)
    .bind(zone.culture_id)
    .bind(&zone.localisation)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(zone_id = id, "Zone agricole mise à jour avec succès.");

    Ok(Json(zone))
}

/// Tables qui conservent l'historique d'une zone : (requête de comptage, libellé au pluriel).
/// Une seule ligne dans l'une d'elles interdit la suppression (aucun effacement d'historique,
/// même si la clé étrangère est déclarée `ON DELETE CASCADE`).
const HISTORIQUE_ZONE: &[(&str, &str)] = &[
    ("SELECT COUNT(*) FROM mesures WHERE zone_id = ?", "mesure(s)"),
    (
        "SELECT COUNT(*) FROM etape_missions WHERE zone_id = ?",
        "étape(s) de mission",
    ),
    (
        "SELECT COUNT(*) FROM recommandations WHERE zone_id = ?",
        "recommandation(s)",
    ),
    (
        "SELECT COUNT(*) FROM incidents i
         WHERE EXISTS (SELECT 1 FROM etape_missions e WHERE e.mission_id = i.mission_id AND e.zone_id = ?1)
            OR i.description LIKE '%- Zone #' || ?1 || ']%'",
        "incident(s)",
    ),
    (
        "SELECT COUNT(*) FROM arrosages_manuels WHERE zone_id = ?",
        "intervention(s) d'arrosage",
    ),
    (
        "SELECT COUNT(*) FROM historique_seuils WHERE zone_id = ?",
        "modification(s) de seuils journalisée(s)",
    ),
    (
        "SELECT COUNT(*) FROM capteurs WHERE zone_id = ?",
        "capteur(s) affecté(s)",
    ),
];

/// Suppression d'une zone vierge (administrateur)
/// Endpoint : DELETE /api/zones/:id
///
/// Refus 409 dès que la zone possède un historique ou des capteurs affectés ; seule sa ligne de
/// seuils (configuration, non historique) est supprimée avec elle.
pub async fn delete_zone_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    let mut tx = state.pool.begin().await.map_err(AppError::DatabaseError)?;

    let zone: Option<(String,)> = sqlx::query_as("SELECT nom FROM zones WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((nom,)) = zone else {
        return Err(AppError::NotFound(format!(
            "Zone avec l'ID {id} introuvable."
        )));
    };

    let mut blocages = Vec::new();
    for (requete, libelle) in HISTORIQUE_ZONE {
        let (n,): (i64,) = sqlx::query_as(requete).bind(id).fetch_one(&mut *tx).await?;
        if n > 0 {
            blocages.push(format!("{n} {libelle}"));
        }
    }

    if !blocages.is_empty() {
        tracing::warn!(
            zone_id = id,
            "Suppression de zone refusée : historique présent."
        );
        return Err(AppError::Conflict(format!(
            "Suppression refusée : la zone « {nom} » possède un historique ({}). \
             L'historique n'est jamais effacé ; seule une zone vierge peut être supprimée.",
            blocages.join(", ")
        )));
    }

    sqlx::query("DELETE FROM seuils WHERE zone_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM zones WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await.map_err(AppError::DatabaseError)?;

    tracing::info!(zone_id = id, "Zone vierge supprimée.");
    Ok(StatusCode::NO_CONTENT)
}
