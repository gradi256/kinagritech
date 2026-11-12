use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

const ROBOT_SECRET: &str = "test_esp32_secret_key_collecte_2026";

async fn setup_test_app() -> (axum::Router, String, i32, i32) {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_mesures_sq12_sq14_sq16".to_string();
    config.robot_secret_key = ROBOT_SECRET.to_string();

    let pool = init_db(&config.database_url)
        .await
        .expect("Échec d'initialisation de la base de test en mémoire");

    let app = create_app(pool, config);

    // 1. Connexion admin
    let admin_login = json!({
        "identifiantConnexion": "admin",
        "motDePasse": "AdminPassword123!"
    });
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&admin_login).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let token = body["token"].as_str().unwrap().to_string();

    // 2. Créer parcelle, culture, et 3 zones
    let res_p = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(
                        &json!({ "nom": "Parcelle Maraîchère", "localisation": "Kinshasa Est" }),
                    )
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_p = res_p.into_body().collect().await.unwrap().to_bytes();
    let p: Value = serde_json::from_slice(&bytes_p).unwrap();
    let parcelle_id = p["id"].as_i64().unwrap();

    let res_c = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Aubergine" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_c = res_c.into_body().collect().await.unwrap().to_bytes();
    let c: Value = serde_json::from_slice(&bytes_c).unwrap();
    let culture_id = c["id"].as_i64().unwrap();

    let mut zone_ids = Vec::new();
    for i in 1..=3 {
        let res_z = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/zones")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "nom": format!("Zone Test {i}"),
                            "ordreParcours": i,
                            "parcelleId": parcelle_id,
                            "cultureId": culture_id
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes_z = res_z.into_body().collect().await.unwrap().to_bytes();
        let z: Value = serde_json::from_slice(&bytes_z).unwrap();
        zone_ids.push(z["id"].as_i64().unwrap() as i32);
    }

    // 3. Créer une mission avec les 3 zones
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "zones": zone_ids
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let m: Value = serde_json::from_slice(&bytes_m).unwrap();
    let mission_id = m["id"].as_i64().unwrap() as i32;
    let zone_id = zone_ids[0];

    (app, token, mission_id, zone_id)
}

#[tokio::test]
async fn test_authentification_robot_par_cle_secrete() {
    let (app, _, mission_id, zone_id) = setup_test_app().await;

    let payload = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "esp32-boot-001",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 1,
        "valeurBrute": 512.0,
        "indiceRelatif": 45.0,
        "statut": "valide",
        "horodatage": "2026-11-01T20:25:00Z"
    });

    // 1. Requête sans clé secrète -> 401 Unauthorized
    let res_no_auth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_no_auth.status(), StatusCode::UNAUTHORIZED);

    // 2. Requête avec mauvaise clé secrète -> 401 Unauthorized
    let res_bad_key = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", "cle_completement_fausse")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_bad_key.status(), StatusCode::UNAUTHORIZED);

    // 3. Requête avec clé valide -> 201 Created
    let res_valid = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_valid.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn test_collecte_nominale_et_anti_doublon_idempotent() {
    let (app, token, mission_id, zone_id) = setup_test_app().await;

    let payload = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-session-42",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 100,
        "valeurBrute": 640.5,
        "indiceRelatif": 58.2,
        "statut": "valide",
        "horodatage": "2026-11-01T20:25:30Z"
    });

    // 1. Première émission : Enregistrement de la mesure -> 201 Created
    let res1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::CREATED);
    let bytes1 = res1.into_body().collect().await.unwrap().to_bytes();
    let body1: Value = serde_json::from_slice(&bytes1).unwrap();
    assert_eq!(body1["acquittement"], true);
    assert_eq!(body1["doublon"], false);
    assert_eq!(body1["statut"], "enregistre");
    let mesure_id = body1["mesureId"].as_i64().unwrap();

    // 2. Règle SQ14 : Retransmission exacte (doublon réseau Wi-Fi) -> 200 OK avec même acquittement sans réécriture
    let res_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_dup.status(), StatusCode::OK);
    let bytes_dup = res_dup.into_body().collect().await.unwrap().to_bytes();
    let body_dup: Value = serde_json::from_slice(&bytes_dup).unwrap();
    assert_eq!(body_dup["acquittement"], true);
    assert_eq!(body_dup["doublon"], true);
    assert_eq!(body_dup["statut"], "deja_traite");
    assert_eq!(body_dup["mesureId"], mesure_id);

    // 3. Vérification en base qu'une seule et unique mesure existe
    let res_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/mesures?mission_id={mission_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_list.status(), StatusCode::OK);
    let bytes_list = res_list.into_body().collect().await.unwrap().to_bytes();
    let list: Value = serde_json::from_slice(&bytes_list).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_conflit_sur_message_contradictoire() {
    let (app, _, mission_id, zone_id) = setup_test_app().await;

    // Première mesure enregistrée
    let payload1 = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-session-42",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 200,
        "valeurBrute": 600.0,
        "indiceRelatif": 50.0,
        "statut": "valide",
        "horodatage": "2026-11-01T20:26:00Z"
    });
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload1).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    // Règle SQ14 : Message contradictoire (même triptyque robot/boot/seq mais valeur_brute différente)
    let payload_conflict = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-session-42",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 200,
        "valeurBrute": 999.0, // Donnée contradictoire
        "indiceRelatif": 85.0,
        "statut": "valide",
        "horodatage": "2026-11-01T20:26:05Z"
    });
    let res_conflict = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_conflict).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res_conflict.status(), StatusCode::CONFLICT);
    let bytes = res_conflict.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("Conflit anti-doublon")
    );
}

#[tokio::test]
async fn test_mesure_invalide_creation_immediate_incident_atomique() {
    let (app, token, mission_id, zone_id) = setup_test_app().await;

    // Règle SQ16 : Mesure hors domaine (ex: indice_relatif > 100%) ou sonde déclarée défectueuse
    let payload_invalide = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-session-99",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 300,
        "valeurBrute": 1250.0,
        "indiceRelatif": 125.0, // Hors domaine ! (> 100%)
        "statut": "valide",
        "statutSonde": "defectueuse",
        "horodatage": "2026-11-01T20:27:00Z"
    });

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_invalide).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["qualite"], "invalide");
    assert_eq!(body["doublon"], false);

    // Vérification de l'atomicité : L'incident DOIT exister immédiatement dans la mission
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/missions/{mission_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_m.status(), StatusCode::OK);
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let mission_detail: Value = serde_json::from_slice(&bytes_m).unwrap();
    let incidents = mission_detail["incidents"].as_array().unwrap();
    assert!(!incidents.is_empty());
    assert!(
        incidents
            .iter()
            .any(|i| i["type_incident"] == "mesure_hors_domaine"
                || i["type_incident"] == "capteur_defectueux")
    );
}
