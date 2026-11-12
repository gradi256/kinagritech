//! Tests de la phase 5 : modification de parcelle et de zone (administrateur), suppression d'une
//! zone vierge (jamais d'effacement d'historique), capteurs détaillés, rattachement d'une mesure
//! à son capteur d'inventaire (`capteur_ref`) et migration idempotente.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

const ROBOT_SECRET: &str = "secret_robot_phase5_tests_2026";

struct Ctx {
    app: Router,
    pool: sqlx::SqlitePool,
    admin: String,
    gest: String,
    parcelle_id: i64,
    culture_id: i64,
    /// Zones parcourues par la mission de test (donc avec historique).
    zones_mission: Vec<i64>,
    mission_id: i64,
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let body = match body {
        Some(b) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&b).unwrap())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, v)
}

async fn token_de(app: &Router, id: &str, mdp: &str) -> String {
    let (st, v) = call(
        app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "identifiantConnexion": id, "motDePasse": mdp })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login {id}: {v}");
    v["token"].as_str().unwrap().to_string()
}

async fn setup() -> Ctx {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_phase5_evolutions_2026".to_string();
    config.robot_secret_key = ROBOT_SECRET.to_string();

    let pool = init_db(&config.database_url).await.unwrap();
    let app = create_app(pool.clone(), config);
    let admin = token_de(&app, "admin", "AdminPassword123!").await;

    let (st, v) = call(
        &app,
        "POST",
        "/api/utilisateurs",
        Some(&admin),
        Some(json!({
            "nom": "Gestionnaire Phase5",
            "identifiantConnexion": "gest_p5",
            "motDePasse": "MotDePasse123!",
            "role": "gestionnaire"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let gest = token_de(&app, "gest_p5", "MotDePasse123!").await;

    let (_, p) = call(
        &app,
        "POST",
        "/api/parcelles",
        Some(&admin),
        Some(json!({ "nom": "Parcelle Phase5", "localisation": "Kinshasa" })),
    )
    .await;
    let (_, c) = call(
        &app,
        "POST",
        "/api/cultures",
        Some(&admin),
        Some(json!({ "nom": "Culture Phase5" })),
    )
    .await;
    let parcelle_id = p["id"].as_i64().unwrap();
    let culture_id = c["id"].as_i64().unwrap();

    let mut zones_mission = vec![];
    for i in 1..=3 {
        zones_mission.push(
            creer_zone(
                &app,
                &admin,
                parcelle_id,
                culture_id,
                &format!("Zone M{i}"),
                i,
            )
            .await,
        );
    }
    let (st, m) = call(
        &app,
        "POST",
        "/api/missions",
        Some(&admin),
        Some(json!({ "robotId": 1, "zones": zones_mission })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{m}");

    Ctx {
        app,
        pool,
        admin,
        gest,
        parcelle_id,
        culture_id,
        zones_mission,
        mission_id: m["id"].as_i64().unwrap(),
    }
}

async fn creer_zone(
    app: &Router,
    admin: &str,
    parcelle_id: i64,
    culture_id: i64,
    nom: &str,
    ordre: i64,
) -> i64 {
    let (st, z) = call(
        app,
        "POST",
        "/api/zones",
        Some(admin),
        Some(json!({
            "nom": nom,
            "ordreParcours": ordre,
            "parcelleId": parcelle_id,
            "cultureId": culture_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{z}");
    z["id"].as_i64().unwrap()
}

/// Envoie une mesure robot avec le texte capteur donné ; renvoie l'id de la mesure.
async fn envoyer_mesure(ctx: &Ctx, seq: i64, capteur: &str) -> i64 {
    let res = ctx
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "versionSchema": "1.0",
                        "robotId": 1,
                        "bootId": "boot-p5",
                        "missionId": ctx.mission_id,
                        "zoneId": ctx.zones_mission[0],
                        "capteurId": capteur,
                        "numeroSequence": seq,
                        "valeurBrute": 2100.0,
                        "indiceRelatif": 45.0,
                        "statut": "valide",
                        "horodatage": "2026-11-12T10:00:00Z"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    v["mesureId"].as_i64().unwrap()
}

async fn capteur_ref_de(ctx: &Ctx, mesure_id: i64) -> Option<i64> {
    let (r,): (Option<i64>,) = sqlx::query_as("SELECT capteur_ref FROM mesures WHERE id = ?")
        .bind(mesure_id)
        .fetch_one(&ctx.pool)
        .await
        .unwrap();
    r
}

// ---------------------------------------------------------------- A. parcelle

#[tokio::test]
async fn modifier_parcelle_admin_seulement() {
    let ctx = setup().await;
    let uri = format!("/api/parcelles/{}", ctx.parcelle_id);
    let corps = json!({ "nom": "Parcelle renommée", "localisation": "Kimwenza" });

    let (st, v) = call(&ctx.app, "PUT", &uri, Some(&ctx.gest), Some(corps.clone())).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{v}");

    let (st, v) = call(&ctx.app, "PUT", &uri, Some(&ctx.admin), Some(corps)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["nom"], "Parcelle renommée");
    assert_eq!(v["localisation"], "Kimwenza");

    let (st, _) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "nom": "x" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "nom": 42 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PUT",
        "/api/parcelles/9999",
        Some(&ctx.admin),
        Some(json!({ "nom": "Parcelle X" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------- B. zones

#[tokio::test]
async fn modifier_zone_admin_seulement_et_conflit_ordre() {
    let ctx = setup().await;
    let zone = ctx.zones_mission[0];
    let uri = format!("/api/zones/{zone}");

    let (st, _) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.gest),
        Some(json!({ "nom": "Zone interdite" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, v) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({
            "nom": "Zone M1 bis",
            "localisation": "Bordure est",
            "ordreParcours": 5,
            "parcelleId": ctx.parcelle_id,
            "cultureId": ctx.culture_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["nom"], "Zone M1 bis");
    assert_eq!(v["ordre_parcours"], 5);

    // Ordre de parcours déjà pris par la zone M2 (ordre 2) → 409 lisible
    let (st, v) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "ordreParcours": 2, "parcelleId": ctx.parcelle_id })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(
        v["message"].as_str().unwrap().contains("ordre de parcours"),
        "{v}"
    );

    let (st, _) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "ordreParcours": 0 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PUT",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "ordreParcours": "trois" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PUT",
        "/api/zones/9999",
        Some(&ctx.admin),
        Some(json!({ "nom": "Zone X" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn supprimer_zone_vierge_avec_ses_seuils() {
    let ctx = setup().await;
    let zone = creer_zone(
        &ctx.app,
        &ctx.admin,
        ctx.parcelle_id,
        ctx.culture_id,
        "Zone vierge",
        9,
    )
    .await;
    sqlx::query("INSERT INTO seuils (zone_id, valeur_basse, valeur_haute) VALUES (?, 30, 70)")
        .bind(zone)
        .execute(&ctx.pool)
        .await
        .unwrap();
    let uri = format!("/api/zones/{zone}");

    let (st, _) = call(&ctx.app, "DELETE", &uri, Some(&ctx.gest), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, v) = call(&ctx.app, "DELETE", &uri, Some(&ctx.admin), None).await;
    assert_eq!(st, StatusCode::NO_CONTENT, "{v}");
    let (st, _) = call(&ctx.app, "GET", &uri, Some(&ctx.admin), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM seuils WHERE zone_id = ?")
        .bind(zone)
        .fetch_one(&ctx.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);

    let (st, _) = call(&ctx.app, "DELETE", &uri, Some(&ctx.admin), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn supprimer_zone_avec_historique_refuse_409() {
    let ctx = setup().await;

    // Zone parcourue par une mission (étapes) et portant une mesure.
    let zone = ctx.zones_mission[0];
    envoyer_mesure(&ctx, 1, "CAP-001").await;
    let (st, v) = call(
        &ctx.app,
        "DELETE",
        &format!("/api/zones/{zone}"),
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    let msg = v["message"].as_str().unwrap();
    assert!(
        msg.contains("1 mesure(s)") && msg.contains("étape(s) de mission"),
        "{msg}"
    );
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM mesures WHERE zone_id = ?")
        .bind(zone)
        .fetch_one(&ctx.pool)
        .await
        .unwrap();
    assert_eq!(n, 1, "aucun historique effacé");

    // Zone sans mission mais avec un journal de seuils (table en ON DELETE CASCADE).
    let zone_journal = creer_zone(
        &ctx.app,
        &ctx.admin,
        ctx.parcelle_id,
        ctx.culture_id,
        "Zone journal",
        7,
    )
    .await;
    sqlx::query(
        "INSERT INTO historique_seuils (zone_id, utilisateur_id, ancienne_valeur_basse, ancienne_valeur_haute, nouvelle_valeur_basse, nouvelle_valeur_haute) VALUES (?, 1, 30, 70, 35, 65)",
    )
    .bind(zone_journal)
    .execute(&ctx.pool)
    .await
    .unwrap();
    let (st, v) = call(
        &ctx.app,
        "DELETE",
        &format!("/api/zones/{zone_journal}"),
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("seuils journalisée"),
        "{v}"
    );

    // Zone avec une intervention d'arrosage.
    let zone_arrosage = creer_zone(
        &ctx.app,
        &ctx.admin,
        ctx.parcelle_id,
        ctx.culture_id,
        "Zone arrosée",
        8,
    )
    .await;
    sqlx::query(
        "INSERT INTO arrosages_manuels (zone_id, utilisateur_id, duree_minutes) VALUES (?, 1, 10)",
    )
    .bind(zone_arrosage)
    .execute(&ctx.pool)
    .await
    .unwrap();
    let (st, _) = call(
        &ctx.app,
        "DELETE",
        &format!("/api/zones/{zone_arrosage}"),
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Zone à laquelle un capteur est affecté.
    let zone_capteur = creer_zone(
        &ctx.app,
        &ctx.admin,
        ctx.parcelle_id,
        ctx.culture_id,
        "Zone capteur",
        11,
    )
    .await;
    let (st, _) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(json!({ "code": "CAP-ZONE", "type": "Humidité du sol", "zoneId": zone_capteur })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, v) = call(
        &ctx.app,
        "DELETE",
        &format!("/api/zones/{zone_capteur}"),
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(
        v["message"]
            .as_str()
            .unwrap()
            .contains("capteur(s) affecté(s)"),
        "{v}"
    );
}

// ---------------------------------------------------------------- C. capteurs détaillés

fn capteur_detaille(code: &str) -> Value {
    json!({
        "code": code,
        "typeCapteur": "Humidité du sol",
        "robotId": 1,
        "libelle": "Sonde capacitive zone A",
        "modele": "SEN0193 v2.0",
        "fabricant": "DFRobot",
        "numeroSerie": "SN-0001",
        "uniteMesure": "ADC (0-4095)",
        "plageMin": 0,
        "plageMax": 4095,
        "precisionMesure": 2.5,
        "dateInstallation": "2026-10-01",
        "dateDernierEtalonnage": "2026-11-01",
        "remarques": "Fixée sur le bras du robot"
    })
}

#[tokio::test]
async fn creer_capteur_detaille_et_validations() {
    let ctx = setup().await;

    let (st, _) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.gest),
        Some(capteur_detaille("CAP-G")),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(capteur_detaille("CAP-D1")),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["libelle"], "Sonde capacitive zone A");
    assert_eq!(v["uniteMesure"], "ADC (0-4095)");
    assert_eq!(v["plageMax"], 4095.0);
    assert_eq!(v["dateDernierEtalonnage"], "2026-11-01");
    assert_eq!(v["zoneId"], Value::Null);
    assert_eq!(v["statut"], "Connecté");

    // Code en double → 409
    let (st, _) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(capteur_detaille("CAP-D1")),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let cas_400 = [
        ("plageMin", json!(5000)),
        ("uniteMesure", json!("  ")),
        ("dateInstallation", json!("01/10/2026")),
        ("dateDernierEtalonnage", json!("2026-09-01")),
        ("precisionMesure", json!(-1)),
        ("zoneId", json!(9999)),
        ("plageMax", json!("beaucoup")),
        ("robotId", json!(999)),
    ];
    for (i, (champ, valeur)) in cas_400.into_iter().enumerate() {
        let mut corps = capteur_detaille(&format!("CAP-E{i}"));
        corps[champ] = valeur;
        let (st, v) = call(
            &ctx.app,
            "POST",
            "/api/capteurs",
            Some(&ctx.admin),
            Some(corps),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{champ}: {v}");
    }
}

#[tokio::test]
async fn fiche_et_modification_capteur() {
    let ctx = setup().await;
    let (_, v) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(capteur_detaille("CAP-F1")),
    )
    .await;
    let id = v["id"].as_i64().unwrap();
    envoyer_mesure(&ctx, 1, "CAP-F1").await;

    // Fiche consultable par le gestionnaire
    let (st, f) = call(
        &ctx.app,
        "GET",
        &format!("/api/capteurs/{id}"),
        Some(&ctx.gest),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{f}");
    assert_eq!(f["code"], "CAP-F1");
    assert_eq!(f["robotNom"], "RoboAgri-01");
    assert_eq!(f["nombreMesures"], 1);
    let (st, _) = call(&ctx.app, "GET", "/api/capteurs/9999", Some(&ctx.gest), None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let uri = format!("/api/capteurs/{id}");
    let mut corps = capteur_detaille("CAP-F1");
    corps["zoneId"] = json!(ctx.zones_mission[0]);
    corps["statut"] = json!("Maintenance");
    let (st, _) = call(&ctx.app, "PUT", &uri, Some(&ctx.gest), Some(corps.clone())).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, v) = call(&ctx.app, "PUT", &uri, Some(&ctx.admin), Some(corps)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["zoneNom"], "Zone M1");
    assert_eq!(v["statut"], "Maintenance");
    assert!(v["misAJourLe"].is_string());

    let mut corps = capteur_detaille("CAP-AUTRE");
    let (st, _) = call(&ctx.app, "PUT", &uri, Some(&ctx.admin), Some(corps.clone())).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "code non modifiable");
    corps["code"] = json!("CAP-F1");
    corps["plageMin"] = json!(10);
    corps["plageMax"] = json!(10);
    let (st, _) = call(&ctx.app, "PUT", &uri, Some(&ctx.admin), Some(corps.clone())).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PUT",
        "/api/capteurs/9999",
        Some(&ctx.admin),
        Some(capteur_detaille("CAP-F1")),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------- D. mesure → capteur

#[tokio::test]
async fn mesure_esp32_rattachee_au_capteur_connu_sinon_null() {
    let ctx = setup().await;
    let (cap_id,): (i64,) = sqlx::query_as("SELECT id FROM capteurs WHERE code = 'CAP-001'")
        .fetch_one(&ctx.pool)
        .await
        .unwrap();

    let connue = envoyer_mesure(&ctx, 1, "CAP-001").await;
    assert_eq!(capteur_ref_de(&ctx, connue).await, Some(cap_id));

    let inconnue = envoyer_mesure(&ctx, 2, "SONDE-INCONNUE").await;
    assert_eq!(capteur_ref_de(&ctx, inconnue).await, None);

    let (st, liste) = call(&ctx.app, "GET", "/api/mesures", Some(&ctx.gest), None).await;
    assert_eq!(st, StatusCode::OK);
    let trouve = |id: i64| {
        liste
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .unwrap()
            .clone()
    };
    let m = trouve(connue);
    assert_eq!(m["capteur_id"], "CAP-001", "champ existant conservé");
    assert_eq!(m["capteurRef"], cap_id);
    assert_eq!(m["capteurCode"], "CAP-001");
    assert!(m["zoneNom"].is_string() && m["indice_relatif"].is_number());
    let m = trouve(inconnue);
    assert_eq!(m["capteur_id"], "SONDE-INCONNUE");
    assert_eq!(m["capteurRef"], Value::Null);
    assert_eq!(m["capteurCode"], Value::Null);

    // Enregistrer ensuite le capteur rattache les mesures déjà reçues sous ce code.
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(json!({ "code": "SONDE-INCONNUE", "type": "Humidité du sol" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(capteur_ref_de(&ctx, inconnue).await, v["id"].as_i64());
}

// ---------------------------------------------------------------- migration

#[tokio::test]
async fn migration_phase5_rejouee_deux_fois_sur_base_existante() {
    let chemin = std::env::temp_dir().join(format!(
        "kin_agri_tech_phase5_migration_{}_{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let url = format!("sqlite://{}?mode=rwc", chemin.display());

    // Base « phase 4 » : tables capteurs et mesures sans les colonnes de la phase 5.
    {
        // Clés étrangères coupées : seules les deux tables utiles sont recréées ici.
        let options = <sqlx::sqlite::SqliteConnectOptions as std::str::FromStr>::from_str(&url)
            .unwrap()
            .foreign_keys(false);
        let ancienne = sqlx::SqlitePool::connect_with(options).await.unwrap();
        sqlx::query(
            r#"
            CREATE TABLE capteurs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                code TEXT NOT NULL UNIQUE,
                type_capteur TEXT NOT NULL,
                robot_id INTEGER NOT NULL REFERENCES robots(id),
                statut TEXT NOT NULL DEFAULT 'Connecté',
                dernier_signal TEXT NOT NULL DEFAULT 'Actif',
                cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE mesures (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                version_schema TEXT NOT NULL,
                type_evenement TEXT NOT NULL DEFAULT 'mesure_humidite',
                robot_id INTEGER NOT NULL REFERENCES robots(id),
                boot_id TEXT NOT NULL,
                numero_sequence INTEGER NOT NULL,
                mission_id INTEGER NOT NULL REFERENCES missions(id),
                etape_id INTEGER REFERENCES etape_missions(id),
                zone_id INTEGER NOT NULL REFERENCES zones(id),
                capteur_id TEXT NOT NULL,
                valeur_brute REAL NOT NULL,
                indice_relatif REAL NOT NULL,
                statut TEXT NOT NULL CHECK(statut IN ('valide', 'invalide')),
                horodatage DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                UNIQUE(robot_id, boot_id, numero_sequence)
            );
            INSERT INTO capteurs (id, code, type_capteur, robot_id) VALUES (3, 'CP01', 'Humidité du sol', 1);
            INSERT INTO mesures (version_schema, robot_id, boot_id, numero_sequence, mission_id, zone_id, capteur_id, valeur_brute, indice_relatif, statut)
            VALUES ('1.0', 1, 'B1', 1, 1, 1, 'CP01', 2500, 38.9, 'valide'),
                   ('1.0', 1, 'B1', 2, 1, 1, 'sonde_capacitive_1', 2400, 40.1, 'valide');
            "#,
        )
        .execute(&ancienne)
        .await
        .unwrap();
        ancienne.close().await;
    }

    let lire = |pool: sqlx::SqlitePool| async move {
        let refs: Vec<(String, Option<i64>)> =
            sqlx::query_as("SELECT capteur_id, capteur_ref FROM mesures ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        let colonnes: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('capteurs')")
                .fetch_all(&pool)
                .await
                .unwrap();
        let vues: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM sqlite_master WHERE type = 'view'")
                .fetch_all(&pool)
                .await
                .unwrap();
        for (vue,) in &vues {
            sqlx::query(&format!("SELECT COUNT(*) FROM \"{vue}\""))
                .fetch_one(&pool)
                .await
                .unwrap();
        }
        pool.close().await;
        (refs, colonnes.len(), vues.len())
    };

    let premiere = lire(init_db(&url).await.unwrap()).await;
    let seconde = lire(init_db(&url).await.unwrap()).await;
    let _ = std::fs::remove_file(&chemin);

    assert_eq!(
        premiere.0,
        vec![
            ("CP01".to_string(), Some(3)),
            ("sonde_capacitive_1".to_string(), None)
        ]
    );
    assert_eq!(premiere, seconde, "seconde migration sans effet");
    assert_eq!(premiere.1, 7 + 13, "13 colonnes ajoutées à capteurs");
    assert_eq!(premiere.2, 14, "14 vues de compatibilité");
}
