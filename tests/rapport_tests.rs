use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

const ROBOT_SECRET: &str = "secret_robot_rapports_tests_2026";

async fn setup_test_app() -> (axum::Router, String, String, i32, i32) {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_rapports_sq04_sq08".to_string();
    config.robot_secret_key = ROBOT_SECRET.to_string();

    let pool = init_db(&config.database_url)
        .await
        .expect("Échec d'initialisation de la base de test en mémoire");

    let app = create_app(pool, config);

    // 1. Connexion Admin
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
    let admin_token = body["token"].as_str().unwrap().to_string();

    // 2. Création d'un Gestionnaire
    let gest_user = json!({
        "nom": "Gestionnaire Rapports",
        "identifiantConnexion": "gest_rapports",
        "motDePasse": "PasswordRapports123!",
        "role": "gestionnaire"
    });
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&gest_user).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    let gest_login = json!({
        "identifiantConnexion": "gest_rapports",
        "motDePasse": "PasswordRapports123!"
    });
    let res_g = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&gest_login).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_g = res_g.into_body().collect().await.unwrap().to_bytes();
    let body_g: Value = serde_json::from_slice(&bytes_g).unwrap();
    let gest_token = body_g["token"].as_str().unwrap().to_string();

    // 3. Créer une parcelle, culture et zones
    let res_p = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Parcelle Supervision", "localisation": "Kinshasa Centre" })).unwrap(),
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
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Gombo" })).unwrap(),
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
                    .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "nom": format!("Zone Supervision {i}"),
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

    // 4. Créer une mission
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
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

    (app, admin_token, gest_token, mission_id, zone_ids[0])
}

#[tokio::test]
async fn test_rapport_synthese_indicateurs_cles() {
    let (app, admin_token, gest_token, mission_id, zone_id) = setup_test_app().await;

    // 1. Envoyer une mesure
    let mesure_payload = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-rapport-01",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 1,
        "valeurBrute": 600.0,
        "indiceRelatif": 50.0,
        "statut": "valide",
        "horodatage": "2026-11-01T21:00:00Z"
    });
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&mesure_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    // 2. Consultation par le gestionnaire (SQ04)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/synthese")
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let synthese: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(synthese["totalMissions"], 1);
    assert_eq!(synthese["totalMesures"], 1);
    assert_eq!(synthese["totalParcelles"], 1);
    assert_eq!(synthese["totalZones"], 3);

    // 3. Consultation par l'administrateur
    let res_adm = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/synthese")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_adm.status(), StatusCode::OK);

    // 4. Rejet pour un utilisateur non authentifié -> 401
    let res_no_auth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/synthese")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_no_auth.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_historique_mesures_pour_graphiques() {
    let (app, admin_token, _, mission_id, zone_id) = setup_test_app().await;

    // Envoi de 2 mesures
    for seq in 1..=2 {
        let payload = json!({
            "versionSchema": "1.0",
            "robotId": 1,
            "bootId": "boot-chart-01",
            "missionId": mission_id,
            "zoneId": zone_id,
            "numeroSequence": seq,
            "valeurBrute": 500.0 + (seq as f32 * 50.0),
            "indiceRelatif": 40.0 + (seq as f32 * 5.0),
            "statut": "valide",
            "horodatage": format!("2026-11-01T21:0{seq}:00Z")
        });
        let _ = app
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
    }

    // Récupération de l'historique chronologique pour Chart.js (SQ04)
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/rapports/historique-mesures?zone_id={zone_id}"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let mesures: Value = serde_json::from_slice(&bytes).unwrap();
    let arr = mesures.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["zoneNom"], "Zone Supervision 1");
    assert_eq!(arr[0]["indiceRelatif"], 45.0);
    assert_eq!(arr[1]["indiceRelatif"], 50.0);
}

#[tokio::test]
async fn test_journal_incidents_et_export_csv_json() {
    let (app, admin_token, _, mission_id, zone_id) = setup_test_app().await;

    // Déclencher un incident via une mesure hors domaine
    let payload_err = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-err-01",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 99,
        "valeurBrute": 1500.0,
        "indiceRelatif": 150.0, // Hors domaine
        "statut": "valide",
        "horodatage": "2026-11-01T21:05:00Z"
    });
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_err).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    // 1. Journal des incidents (SQ08)
    let res_inc = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/incidents")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_inc.status(), StatusCode::OK);
    let bytes_inc = res_inc.into_body().collect().await.unwrap().to_bytes();
    let incidents: Value = serde_json::from_slice(&bytes_inc).unwrap();
    let arr_inc = incidents.as_array().unwrap();
    assert_eq!(arr_inc.len(), 1);
    assert_eq!(arr_inc[0]["missionId"], mission_id);
    assert_eq!(arr_inc[0]["robotNom"], "RoboAgri-01");

    // 2. Export JSON
    let res_exp_json = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/export")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_exp_json.status(), StatusCode::OK);
    let bytes_json = res_exp_json.into_body().collect().await.unwrap().to_bytes();
    let export_json: Value = serde_json::from_slice(&bytes_json).unwrap();
    assert!(export_json["synthese"].is_object());
    assert!(export_json["mesures"].is_array());
    assert!(export_json["incidents"].is_array());

    // 3. Export CSV
    let res_exp_csv = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/rapports/export?format=csv")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_exp_csv.status(), StatusCode::OK);
    assert_eq!(
        res_exp_csv.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/csv; charset=utf-8"
    );
    let bytes_csv = res_exp_csv.into_body().collect().await.unwrap().to_bytes();
    let csv_str = String::from_utf8(bytes_csv.to_vec()).unwrap();
    assert!(csv_str.contains("=== SYNTHESE ROBOAGRI-KIN ==="));
    assert!(csv_str.contains("=== HISTORIQUE DES MESURES ==="));
    assert!(csv_str.contains("=== JOURNAL DES INCIDENTS ==="));
}
