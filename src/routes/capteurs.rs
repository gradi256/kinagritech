use crate::AppState;
use crate::error::AppError;
use crate::models::capteur::{
    Capteur, CapteurFicheDto, CreateCapteurDto, DetailsCapteur, UpdateCapteurDto,
};
use crate::routes::parse_corps;
use crate::security::extractor::{AdminUser, AuthenticatedUser};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};

/// Colonnes d'un capteur, avec le nom de sa zone d'affectation éventuelle.
const SELECT_CAPTEUR: &str = r#"
    SELECT c.id, c.code, c.type_capteur, c.robot_id, c.statut, c.dernier_signal, c.cree_le,
           c.libelle, c.modele, c.fabricant, c.numero_serie, c.unite_mesure,
           c.plage_min, c.plage_max, c.precision_mesure,
           c.date_installation, c.date_dernier_etalonnage,
           c.zone_id, z.nom AS zone_nom, c.remarques, c.mis_a_jour_le
    FROM capteurs c
    LEFT JOIN zones z ON z.id = c.zone_id
"#;

async fn charger_capteur(state: &AppState, id: i32) -> Result<Capteur, AppError> {
    sqlx::query_as::<_, Capteur>(&format!("{SELECT_CAPTEUR} WHERE c.id = ?"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Capteur avec l'ID {id} introuvable.")))
}

/// Vérifie l'existence du robot porteur et de la zone d'affectation éventuelle.
async fn verifier_rattachements(
    state: &AppState,
    robot_id: i32,
    details: &DetailsCapteur,
) -> Result<(), AppError> {
    let robot_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM robots WHERE id = ?")
        .bind(robot_id)
        .fetch_optional(&state.pool)
        .await?;
    if robot_existe.is_none() {
        return Err(AppError::BadRequest(format!(
            "Le robot avec l'ID {robot_id} n'existe pas."
        )));
    }

    if let Some(zone_id) = details.zone_id {
        let zone_existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM zones WHERE id = ?")
            .bind(zone_id)
            .fetch_optional(&state.pool)
            .await?;
        if zone_existe.is_none() {
            return Err(AppError::BadRequest(format!(
                "La zone d'affectation avec l'ID {zone_id} n'existe pas."
            )));
        }
    }
    Ok(())
}

fn statut_valide(statut: Option<String>) -> Result<Option<String>, AppError> {
    match statut.as_deref().map(str::trim) {
        None => Ok(None),
        Some("") => Err(AppError::BadRequest(
            "Le statut du capteur ne peut pas être vide lorsqu'il est indiqué.".into(),
        )),
        Some(s) if s.chars().count() > 40 => Err(AppError::BadRequest(
            "Le statut du capteur ne doit pas dépasser 40 caractères.".into(),
        )),
        Some(s) => Ok(Some(s.to_string())),
    }
}

/// Liste de l'inventaire des capteurs
/// Endpoint : GET /api/capteurs
pub async fn list_capteurs_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Capteur>>, AppError> {
    let capteurs: Vec<Capteur> = sqlx::query_as(&format!("{SELECT_CAPTEUR} ORDER BY c.id ASC"))
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(capteurs))
}

/// Fiche détaillée d'un capteur (consultable par tous les rôles)
/// Endpoint : GET /api/capteurs/{id}
pub async fn get_capteur_handler(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<CapteurFicheDto>, AppError> {
    let capteur = charger_capteur(&state, id).await?;

    let robot_nom: Option<(String,)> = sqlx::query_as("SELECT nom FROM robots WHERE id = ?")
        .bind(capteur.robot_id)
        .fetch_optional(&state.pool)
        .await?;
    let (nombre_mesures, derniere_mesure): (i64, Option<String>) =
        sqlx::query_as("SELECT COUNT(*), MAX(horodatage) FROM mesures WHERE capteur_ref = ?")
            .bind(id)
            .fetch_one(&state.pool)
            .await?;

    Ok(Json(CapteurFicheDto {
        capteur,
        robot_nom: robot_nom.map(|(nom,)| nom),
        nombre_mesures,
        derniere_mesure,
    }))
}

/// Enregistrement d'un nouveau capteur matériel (administrateur)
/// Endpoint : POST /api/capteurs
pub async fn create_capteur_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(corps): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<Capteur>), AppError> {
    let payload: CreateCapteurDto = parse_corps(corps)?;
    let code = payload.code.trim().to_string();
    let type_capteur = payload.type_capteur.trim().to_string();
    let robot_id = payload.robot_id.unwrap_or(1);
    let statut = statut_valide(payload.statut)?.unwrap_or_else(|| "Connecté".to_string());

    if code.is_empty() || type_capteur.is_empty() {
        return Err(AppError::BadRequest(
            "Le code matériel et le type de capteur sont obligatoires.".into(),
        ));
    }
    if code.chars().count() > 40 || type_capteur.chars().count() > 60 {
        return Err(AppError::BadRequest(
            "Le code (40 caractères) ou le type (60 caractères) est trop long.".into(),
        ));
    }
    let details = payload.details.valider()?;
    verifier_rattachements(&state, robot_id, &details).await?;

    // Vérification d'unicité
    let existe: Option<(i32,)> = sqlx::query_as("SELECT id FROM capteurs WHERE code = ?")
        .bind(&code)
        .fetch_optional(&state.pool)
        .await?;

    if existe.is_some() {
        return Err(AppError::Conflict(format!(
            "Un capteur avec l'identifiant '{code}' existe déjà."
        )));
    }

    let result = sqlx::query(
        r#"
        INSERT INTO capteurs (
            code, type_capteur, robot_id, statut, dernier_signal,
            libelle, modele, fabricant, numero_serie, unite_mesure,
            plage_min, plage_max, precision_mesure,
            date_installation, date_dernier_etalonnage, zone_id, remarques
        )
        VALUES (?, ?, ?, ?, 'Actif', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&code)
    .bind(&type_capteur)
    .bind(robot_id)
    .bind(&statut)
    .bind(&details.libelle)
    .bind(&details.modele)
    .bind(&details.fabricant)
    .bind(&details.numero_serie)
    .bind(&details.unite_mesure)
    .bind(details.plage_min)
    .bind(details.plage_max)
    .bind(details.precision_mesure)
    .bind(&details.date_installation)
    .bind(&details.date_dernier_etalonnage)
    .bind(details.zone_id)
    .bind(&details.remarques)
    .execute(&state.pool)
    .await?;

    let inserted_id = result.last_insert_rowid() as i32;

    // Mesures déjà reçues sous ce code (avant l'enregistrement du capteur) : rattachement immédiat.
    sqlx::query(
        "UPDATE mesures SET capteur_ref = ? WHERE capteur_ref IS NULL AND TRIM(capteur_id) = ?",
    )
    .bind(inserted_id)
    .bind(&code)
    .execute(&state.pool)
    .await?;

    tracing::info!(capteur_id = inserted_id, code = %code, "Capteur enregistré.");

    let capteur = charger_capteur(&state, inserted_id).await?;
    Ok((StatusCode::CREATED, Json(capteur)))
}

/// Modification des informations d'un capteur (administrateur). Le code n'est pas modifiable.
/// Endpoint : PUT /api/capteurs/{id}
pub async fn update_capteur_handler(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(corps): Json<serde_json::Value>,
) -> Result<Json<Capteur>, AppError> {
    let existant = charger_capteur(&state, id).await?;
    let payload: UpdateCapteurDto = parse_corps(corps)?;

    if let Some(code) = &payload.code
        && code.trim() != existant.code
    {
        return Err(AppError::BadRequest(
            "Le code d'un capteur n'est pas modifiable : il relie les mesures reçues au capteur."
                .into(),
        ));
    }
    let type_capteur = payload.type_capteur.trim().to_string();
    if type_capteur.is_empty() || type_capteur.chars().count() > 60 {
        return Err(AppError::BadRequest(
            "Le type de capteur est obligatoire (60 caractères au plus).".into(),
        ));
    }
    let statut = statut_valide(payload.statut)?.unwrap_or(existant.statut);
    let details = payload.details.valider()?;
    verifier_rattachements(&state, payload.robot_id, &details).await?;

    sqlx::query(
        r#"
        UPDATE capteurs
        SET type_capteur = ?, robot_id = ?, statut = ?,
            libelle = ?, modele = ?, fabricant = ?, numero_serie = ?, unite_mesure = ?,
            plage_min = ?, plage_max = ?, precision_mesure = ?,
            date_installation = ?, date_dernier_etalonnage = ?, zone_id = ?, remarques = ?,
            mis_a_jour_le = CURRENT_TIMESTAMP
        WHERE id = ?
        "#,
    )
    .bind(&type_capteur)
    .bind(payload.robot_id)
    .bind(&statut)
    .bind(&details.libelle)
    .bind(&details.modele)
    .bind(&details.fabricant)
    .bind(&details.numero_serie)
    .bind(&details.unite_mesure)
    .bind(details.plage_min)
    .bind(details.plage_max)
    .bind(details.precision_mesure)
    .bind(&details.date_installation)
    .bind(&details.date_dernier_etalonnage)
    .bind(details.zone_id)
    .bind(&details.remarques)
    .bind(id)
    .execute(&state.pool)
    .await?;

    tracing::info!(capteur_id = id, "Capteur mis à jour.");

    Ok(Json(charger_capteur(&state, id).await?))
}
