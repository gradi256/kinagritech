use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

const ROBOT_SECRET: &str = "secret_robot_irrigation_tests_2026";

async fn setup_test_app() -> (axum::Router, String, String, i32, i32) {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_irrigation_sq02_sq03_sq09_sq13".to_string();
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
        "nom": "Gestionnaire Irrigation",
        "identifiantConnexion": "gest_irrig",
        "motDePasse": "PasswordIrrig123!",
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
        "identifiantConnexion": "gest_irrig",
        "motDePasse": "PasswordIrrig123!"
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
                    serde_json::to_vec(
                        &json!({ "nom": "Parcelle Maraîchère Nord", "localisation": "Kinshasa" }),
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
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Épinard" })).unwrap(),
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
                            "nom": format!("Zone Irrigation {i}"),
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
async fn test_regles_decision_trois_cas_automatiques() {
    let (app, token, _, mission_id, zone_id) = setup_test_app().await;

    // 1. Cas 1 : Humidité sous le seuil bas (< 30%) -> Recommandation d'arrosage générée
    let payload_sec = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-irrigation-01",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 1,
        "valeurBrute": 300.0,
        "indiceRelatif": 24.5, // < 30% : Humidité insuffisante
        "statut": "valide",
        "horodatage": "2026-11-01T20:30:00Z"
    });
    let res1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_sec).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res1.status(), StatusCode::CREATED);

    // Vérification de la recommandation générée pour le Cas 1
    let res_recom1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/recommandations?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_recom1.status(), StatusCode::OK);
    let bytes_r1 = res_recom1.into_body().collect().await.unwrap().to_bytes();
    let recoms: Value = serde_json::from_slice(&bytes_r1).unwrap();
    let arr = recoms.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["statutAction"], "arrosage_recommande");

    // 2. Cas 2 : Humidité optimale entre 30% et 70% -> Aucune recommandation
    let payload_opt = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-irrigation-01",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 2,
        "valeurBrute": 550.0,
        "indiceRelatif": 52.0, // 30% à 70% : Optimale
        "statut": "valide",
        "horodatage": "2026-11-01T20:31:00Z"
    });
    let res2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_opt).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res2.status(), StatusCode::CREATED);

    // Le nombre de recommandations n'a pas augmenté (toujours 1)
    let res_recom2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/recommandations?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_r2 = res_recom2.into_body().collect().await.unwrap().to_bytes();
    let recoms2: Value = serde_json::from_slice(&bytes_r2).unwrap();
    assert_eq!(recoms2.as_array().unwrap().len(), 1);

    // 3. Cas 3 : Humidité supérieure à 70% -> Arrosage non nécessaire -> Aucune recommandation
    let payload_hum = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-irrigation-01",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 3,
        "valeurBrute": 850.0,
        "indiceRelatif": 82.0, // > 70% : Suffisante
        "statut": "valide",
        "horodatage": "2026-11-01T20:32:00Z"
    });
    let res3 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_hum).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res3.status(), StatusCode::CREATED);

    let res_recom3 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/recommandations?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_r3 = res_recom3.into_body().collect().await.unwrap().to_bytes();
    let recoms3: Value = serde_json::from_slice(&bytes_r3).unwrap();
    assert_eq!(recoms3.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_interdiction_absolue_recommandation_sur_mesure_invalide() {
    let (app, token, _, mission_id, zone_id) = setup_test_app().await;

    // Règle 4 : Mesure invalide (sonde défectueuse et valeur hors domaine)
    // Interdiction absolue de recommander un arrosage même si la valeur est < 30%
    let payload_defectueux = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-irrigation-err",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 1,
        "valeurBrute": -50.0, // Erreur matérielle
        "indiceRelatif": 15.0, // Paraîtrait "insuffisant" mais la sonde est défaillante !
        "statut": "valide",
        "statutSonde": "defectueuse",
        "horodatage": "2026-11-01T20:33:00Z"
    });

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_defectueux).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    // Vérification formelle : AUCUNE recommandation d'arrosage ne doit être générée !
    let res_recom = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/recommandations?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_r = res_recom.into_body().collect().await.unwrap().to_bytes();
    let recoms: Value = serde_json::from_slice(&bytes_r).unwrap();
    assert_eq!(recoms.as_array().unwrap().len(), 0);

    // Par contre, un incident a bien été créé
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
    let bytes_m = res_m.into_body().collect().await.unwrap().to_bytes();
    let m: Value = serde_json::from_slice(&bytes_m).unwrap();
    assert_eq!(m["incidents"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_gestion_des_seuils_par_zone_et_historique() {
    let (app, admin_token, gest_token, mission_id, zone_id) = setup_test_app().await;

    // 1. Un gestionnaire ne peut pas modifier les seuils (Réservé Admin) -> 403 Forbidden
    let seuil_dto = json!({
        "valeurBasse": 40.0,
        "valeurHaute": 75.0
    });
    let res_gest = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/seuils/{zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&seuil_dto).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_gest.status(), StatusCode::FORBIDDEN);

    // 2. L'administrateur configure de nouveaux seuils (ex: 40% / 75%) -> 200 OK
    let res_admin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/seuils/{zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&seuil_dto).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_admin.status(), StatusCode::OK);
    let bytes_a = res_admin.into_body().collect().await.unwrap().to_bytes();
    let seuil_res: Value = serde_json::from_slice(&bytes_a).unwrap();
    assert_eq!(seuil_res["valeurBasse"], 40.0);
    assert_eq!(seuil_res["valeurHaute"], 75.0);

    // 3. Consultation du journal d'historique des modifications de seuils
    let res_hist = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/journal/seuils")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_hist.status(), StatusCode::OK);
    let bytes_h = res_hist.into_body().collect().await.unwrap().to_bytes();
    let hist: Value = serde_json::from_slice(&bytes_h).unwrap();
    let hist_arr = hist.as_array().unwrap();
    assert_eq!(hist_arr.len(), 1);
    assert_eq!(hist_arr[0]["ancienneValeurBasse"], 30.0);
    assert_eq!(hist_arr[0]["nouvelleValeurBasse"], 40.0);

    // 4. Une mesure à 35% (qui était optimale avec seuil à 30%) devient maintenant INSUFFISANTE (< 40%) !
    let payload_mesure = json!({
        "versionSchema": "1.0",
        "robotId": 1,
        "bootId": "boot-test-seuil",
        "missionId": mission_id,
        "zoneId": zone_id,
        "numeroSequence": 10,
        "valeurBrute": 400.0,
        "indiceRelatif": 35.0, // < 40.0% : Doit déclencher un arrosage avec le nouveau seuil !
        "statut": "valide",
        "horodatage": "2026-11-01T20:35:00Z"
    });
    let res_m = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/robot/events")
                .header("X-Robot-Key", ROBOT_SECRET)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&payload_mesure).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_m.status(), StatusCode::CREATED);

    let res_recom = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/recommandations?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_r = res_recom.into_body().collect().await.unwrap().to_bytes();
    let recoms: Value = serde_json::from_slice(&bytes_r).unwrap();
    assert_eq!(recoms.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_enregistrement_arrosages_manuels() {
    let (app, _, gest_token, _, zone_id) = setup_test_app().await;

    // Le gestionnaire consigne un arrosage manuel de 35 minutes sur le terrain (SQ13)
    let arrosage_dto = json!({
        "zoneId": zone_id,
        "dureeMinutes": 35
    });

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/arrosages-manuels")
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&arrosage_dto).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::CREATED);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let arrosage: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(arrosage["zoneId"], zone_id);
    assert_eq!(arrosage["dureeMinutes"], 35);

    // Consultation des arrosages manuels
    let res_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/arrosages-manuels?zone_id={zone_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_list.status(), StatusCode::OK);
    let bytes_l = res_list.into_body().collect().await.unwrap().to_bytes();
    let list: Value = serde_json::from_slice(&bytes_l).unwrap();
    let arr = list.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["dureeMinutes"], 35);
    assert_eq!(arr[0]["utilisateurNom"], "Gestionnaire Irrigation");
}
