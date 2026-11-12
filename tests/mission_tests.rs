use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, String, Vec<i32>) {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "cle_jwt_mission_securisee_sq05_sq07_sq10_2026".to_string();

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

    // 2. Créer une parcelle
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
                        &json!({ "nom": "Parcelle Principale", "localisation": "Kinkole" }),
                    )
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_p = res_p.into_body().collect().await.unwrap().to_bytes();
    let parcelle: Value = serde_json::from_slice(&bytes_p).unwrap();
    let p_id = parcelle["id"].as_i64().unwrap();

    // 3. Créer une culture
    let res_c = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Piment Jaune" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_c = res_c.into_body().collect().await.unwrap().to_bytes();
    let culture: Value = serde_json::from_slice(&bytes_c).unwrap();
    let c_id = culture["id"].as_i64().unwrap();

    // 4. Créer 4 zones valides
    let mut zone_ids = Vec::new();
    for i in 1..=4 {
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
                            "nom": format!("Zone Parcours {i}"),
                            "ordreParcours": i,
                            "parcelleId": p_id,
                            "cultureId": c_id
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

    (app, token, zone_ids)
}

#[tokio::test]
async fn test_regle_sq05_minimum_trois_zones() {
    let (app, token, zone_ids) = setup_test_app().await;

    // Tentative avec 2 zones seulement (< 3)
    let payload = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1]]
    });

    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("au moins 3 zones")
    );
}

#[tokio::test]
async fn test_disponibilite_du_robot_et_unicite_mission_active() {
    let (app, token, zone_ids) = setup_test_app().await;

    // 1. Création mission 1 avec 3 zones pour Robot #1 -> SUCCÈS (planifiée)
    let payload1 = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let res1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload1).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::CREATED);
    let bytes1 = res1.into_body().collect().await.unwrap().to_bytes();
    let mission1: Value = serde_json::from_slice(&bytes1).unwrap();
    assert_eq!(mission1["etat"], "planifiée");
    assert_eq!(mission1["etapes"].as_array().unwrap().len(), 3);

    // 2. Tentative de créer une 2ème mission pour Robot #1 -> REJET CONFLIT (Robot indisponible)
    let payload2 = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[3]]
    });
    let res_conflict = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload2).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_conflict.status(), StatusCode::CONFLICT);
    let bytes_c = res_conflict.into_body().collect().await.unwrap().to_bytes();
    let body_c: Value = serde_json::from_slice(&bytes_c).unwrap();
    assert!(
        body_c["message"]
            .as_str()
            .unwrap()
            .contains("n'est pas disponible")
    );

    // 3. Création d'une mission pour Robot #2 -> SUCCÈS (Robot #2 disponible)
    let payload_robot2 = json!({
        "robotId": 2,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let res2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_robot2).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res2.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn test_recuperation_mission_robot_et_transition_en_cours() {
    let (app, token, zone_ids) = setup_test_app().await;

    // Créer une mission planifiée pour Robot #1
    let payload = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    // Robot #1 récupère sa mission via GET /api/robot/mission?robot_id=1
    let res_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robot/mission?robot_id=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_get.status(), StatusCode::OK);
    let bytes = res_get.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["robotId"], 1);
    assert_eq!(body["etat"], "en_cours"); // Transition automatique à en_cours
    assert_eq!(body["etapes"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn test_incident_de_parcours_obstacle_et_interruption() {
    let (app, token, zone_ids) = setup_test_app().await;

    // 1. Créer une mission
    let payload = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let mission: Value = serde_json::from_slice(&bytes_m).unwrap();
    let mission_id = mission["id"].as_i64().unwrap();

    // 2. Le robot prend en charge la mission
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robot/mission?robot_id=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 3. Le robot signale un obstacle infranchissable via /api/robot/heartbeat
    let incident_payload = json!({
        "robotId": 1,
        "missionId": mission_id,
        "etat": "interrompue",
        "etapeOrdre": 2,
        "typeIncident": "obstacle",
        "description": "Obstacle rocheux détecté par le capteur ultrasonique à l'étape 2."
    });

    let res_heartbeat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&incident_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_heartbeat.status(), StatusCode::OK);
    let bytes_hb = res_heartbeat
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let hb_body: Value = serde_json::from_slice(&bytes_hb).unwrap();
    assert_eq!(hb_body["etatMission"], "interrompue");

    // 4. Consultation de la mission : vérification de l'état et de l'enregistrement de l'incident (SQ07, SQ10)
    let res_detail = app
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
    assert_eq!(res_detail.status(), StatusCode::OK);
    let bytes_det = res_detail.into_body().collect().await.unwrap().to_bytes();
    let detail: Value = serde_json::from_slice(&bytes_det).unwrap();
    assert_eq!(detail["etat"], "interrompue");
    assert_eq!(detail["incidents"].as_array().unwrap().len(), 1);
    assert_eq!(detail["incidents"][0]["type_incident"], "obstacle");

    // 5. Règle SQ10 : Interdiction formelle de rejeu ou de reprise automatique sans intervention
    let res_rejeu = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "missionId": mission_id,
                        "etat": "en_cours"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_rejeu.status(), StatusCode::CONFLICT);
    let bytes_rej = res_rejeu.into_body().collect().await.unwrap().to_bytes();
    let rej_body: Value = serde_json::from_slice(&bytes_rej).unwrap();
    assert!(
        rej_body["message"]
            .as_str()
            .unwrap()
            .contains("déjà en état 'interrompue'")
    );
}

#[tokio::test]
async fn test_cycle_complet_mission_reussie() {
    let (app, token, zone_ids) = setup_test_app().await;

    // 1. Création de la mission
    let payload = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let mission: Value = serde_json::from_slice(&bytes_m).unwrap();
    let mission_id = mission["id"].as_i64().unwrap();

    // 2. Récupération par ESP32
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robot/mission?robot_id=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 3. Heartbeat étape 1 en cours
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "missionId": mission_id,
                        "etat": "en_cours",
                        "etapeOrdre": 1
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    // 4. Clôture avec succès de la mission par l'ESP32
    let res_end = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "missionId": mission_id,
                        "etat": "terminée"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_end.status(), StatusCode::OK);
    let bytes_end = res_end.into_body().collect().await.unwrap().to_bytes();
    let end_body: Value = serde_json::from_slice(&bytes_end).unwrap();
    assert_eq!(end_body["etatMission"], "terminée");

    // 5. Vérification du détail final
    let res_detail = app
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
    let bytes_det = res_detail.into_body().collect().await.unwrap().to_bytes();
    let detail: Value = serde_json::from_slice(&bytes_det).unwrap();
    assert_eq!(detail["etat"], "terminée");
    assert_eq!(detail["incidents"].as_array().unwrap().len(), 0);

    // 6. Le Robot #1 est à présent libéré et peut se voir affecter une nouvelle mission
    let res_new_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_new_m.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn test_heartbeat_met_a_jour_la_telemetrie_du_robot() {
    let (app, token, zone_ids) = setup_test_app().await;

    // 1. Création et récupération d'une mission par le robot #1
    let payload = json!({
        "robotId": 1,
        "zones": [zone_ids[0], zone_ids[1], zone_ids[2]]
    });
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/missions")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let mission: Value = serde_json::from_slice(&bytes_m).unwrap();
    let mission_id = mission["id"].as_i64().unwrap();

    // 2. Le robot émet un heartbeat avec ses informations de télémétrie (batterie, position, signal)
    let res_hb = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "missionId": mission_id,
                        "etat": "en_cours",
                        "etapeOrdre": 1,
                        "niveauBatterie": 54,
                        "dernierePosition": "Zone 02 · Parcelle Principale",
                        "forceSignal": -71
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_hb.status(), StatusCode::OK);

    // 3. La fiche de télémétrie du robot reflète immédiatement les valeurs transmises
    let res_status = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robot/status?robot_id=1")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_status.status(), StatusCode::OK);
    let bytes_status = res_status.into_body().collect().await.unwrap().to_bytes();
    let statut: Value = serde_json::from_slice(&bytes_status).unwrap();
    assert_eq!(statut["niveauBatterie"], 54);
    assert_eq!(statut["dernierePosition"], "Zone 02 · Parcelle Principale");
    assert_eq!(statut["forceSignal"], -71);

    // 4. Un heartbeat sans télémétrie (ex. simple progression) conserve les dernières valeurs connues
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/heartbeat")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "robotId": 1,
                        "missionId": mission_id,
                        "etat": "en_cours",
                        "etapeOrdre": 2
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    let res_status_2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robot/status?robot_id=1")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_status_2 = res_status_2.into_body().collect().await.unwrap().to_bytes();
    let statut_2: Value = serde_json::from_slice(&bytes_status_2).unwrap();
    assert_eq!(statut_2["niveauBatterie"], 54);
    assert_eq!(
        statut_2["dernierePosition"],
        "Zone 02 · Parcelle Principale"
    );
}

#[tokio::test]
async fn test_liste_des_robots_disponibles() {
    let (app, token, _zone_ids) = setup_test_app().await;

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robots")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let robots: Value = serde_json::from_slice(&bytes).unwrap();
    let robots = robots.as_array().unwrap();

    // Les 2 robots d'exploitation amorcés par défaut doivent être listés
    assert_eq!(robots.len(), 2);
    assert_eq!(robots[0]["nom"], "RoboAgri-01");
    assert_eq!(robots[1]["nom"], "RoboAgri-02");
    assert!(robots[0]["statutConnexion"].as_str().is_some());

    // Accès refusé sans authentification
    let res_unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/robots")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_unauth.status(), StatusCode::UNAUTHORIZED);
}
