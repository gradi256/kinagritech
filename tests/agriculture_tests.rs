use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, String, String) {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "cle_jwt_securisee_pour_les_tests_agricoles_sq06_2026".to_string();

    let pool = init_db(&config.database_url)
        .await
        .expect("Échec d'initialisation de la base de test en mémoire");

    let app = create_app(pool, config);

    // 1. Obtenir le token Admin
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

    // 2. Créer un gestionnaire et obtenir son token
    let gest_user = json!({
        "nom": "Gestionnaire Maraîcher",
        "identifiantConnexion": "gestionnaire_agri",
        "motDePasse": "MotDePasseFort123!",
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
        "identifiantConnexion": "gestionnaire_agri",
        "motDePasse": "MotDePasseFort123!"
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

    (app, admin_token, gest_token)
}

#[tokio::test]
async fn test_acces_non_authentifie_rejete() {
    let (app, _, _) = setup_test_app().await;

    let res = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/parcelles")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_gestionnaire_et_admin_ont_acces_aux_parcelles() {
    let (app, admin_token, gest_token) = setup_test_app().await;

    // Création par l'administrateur
    let parcelle_payload = json!({
        "nom": "Parcelle Expérimentale A",
        "localisation": "Kinshasa Sud - Secteur 1"
    });
    let res_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&parcelle_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_create.status(), StatusCode::CREATED);

    // Consultation par le gestionnaire
    let res_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_get.status(), StatusCode::OK);
    let bytes = res_get.into_body().collect().await.unwrap().to_bytes();
    let parcelles: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parcelles.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn test_crud_cultures_et_unicite() {
    let (app, admin_token, _) = setup_test_app().await;

    // Création culture 1 (Tomates)
    let res_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Tomate Roma" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_create.status(), StatusCode::CREATED);

    // Tentative de doublon sur le nom
    let res_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "tomate roma" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_dup.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_validateurs_rattachement_parcelle_et_culture() {
    let (app, admin_token, _) = setup_test_app().await;

    // 1. Créer une parcelle valide
    let res_p = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Parcelle Maraîchage",
                        "localisation": "Zone Nord"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_p = res_p.into_body().collect().await.unwrap().to_bytes();
    let parcelle: Value = serde_json::from_slice(&bytes_p).unwrap();
    let parcelle_id = parcelle["id"].as_i64().unwrap();

    // 2. Créer une culture valide
    let res_c = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Manioc" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_c = res_c.into_body().collect().await.unwrap().to_bytes();
    let culture: Value = serde_json::from_slice(&bytes_c).unwrap();
    let culture_id = culture["id"].as_i64().unwrap();

    // 3. Test ÉCHEC : Rattachement à une parcelle inexistante (ID: 9999)
    let res_fail_parcelle = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone Invalide Parcelle",
                        "ordreParcours": 1,
                        "parcelleId": 9999,
                        "cultureId": culture_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_fail_parcelle.status(), StatusCode::BAD_REQUEST);
    let bytes = res_fail_parcelle
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("parcelle parente avec l'ID 9999 n'existe pas")
    );

    // 4. Test ÉCHEC : Rattachement à une culture inexistante (ID: 8888)
    let res_fail_culture = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone Invalide Culture",
                        "ordreParcours": 1,
                        "parcelleId": parcelle_id,
                        "cultureId": 8888
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_fail_culture.status(), StatusCode::BAD_REQUEST);
    let bytes = res_fail_culture
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("culture spécifiée avec l'ID 8888 n'existe pas")
    );

    // 5. Test SUCCÈS : Création d'une zone avec références valides
    let res_success_zone = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone Nord 1",
                        "ordreParcours": 1,
                        "parcelleId": parcelle_id,
                        "cultureId": culture_id,
                        "localisation": "GPS -4.325, 15.322"
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_success_zone.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn test_gestion_et_unicite_ordre_de_parcours() {
    let (app, admin_token, _) = setup_test_app().await;

    // Créer 2 parcelles
    let res_p1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Parcelle 1", "localisation": "Loc 1" }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_p1 = res_p1.into_body().collect().await.unwrap().to_bytes();
    let p1: Value = serde_json::from_slice(&bytes_p1).unwrap();
    let p1_id = p1["id"].as_i64().unwrap();

    let res_p2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/parcelles")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Parcelle 2", "localisation": "Loc 2" }))
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_p2 = res_p2.into_body().collect().await.unwrap().to_bytes();
    let p2: Value = serde_json::from_slice(&bytes_p2).unwrap();
    let p2_id = p2["id"].as_i64().unwrap();

    // Créer une culture
    let res_c = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cultures")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "nom": "Maïs Jaune" })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes_c = res_c.into_body().collect().await.unwrap().to_bytes();
    let c: Value = serde_json::from_slice(&bytes_c).unwrap();
    let c_id = c["id"].as_i64().unwrap();

    // 1. Ordre de parcours invalide (< 1)
    let res_invalid_order = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone Ordre Invalide",
                        "ordreParcours": 0,
                        "parcelleId": p1_id,
                        "cultureId": c_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_invalid_order.status(), StatusCode::BAD_REQUEST);

    // 2. Zone 1 sur Parcelle 1 avec ordreParcours = 1 -> SUCCÈS
    let res_z1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone 1-A",
                        "ordreParcours": 1,
                        "parcelleId": p1_id,
                        "cultureId": c_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_z1.status(), StatusCode::CREATED);

    // 3. Zone 2 sur Parcelle 1 avec MEME ordreParcours = 1 -> REJET CONFLIT (409)
    let res_z1_conflict = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone 1-B Conflit",
                        "ordreParcours": 1,
                        "parcelleId": p1_id,
                        "cultureId": c_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_z1_conflict.status(), StatusCode::CONFLICT);

    // 4. Zone 1 sur Parcelle 2 avec ordreParcours = 1 -> SUCCÈS (ordre indépendant par parcelle)
    let res_z2_p2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone 2-A",
                        "ordreParcours": 1,
                        "parcelleId": p2_id,
                        "cultureId": c_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_z2_p2.status(), StatusCode::CREATED);

    // 5. Zone 2 sur Parcelle 1 avec ordreParcours = 2 -> SUCCÈS
    let res_z2_p1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/zones")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "nom": "Zone 1-B",
                        "ordreParcours": 2,
                        "parcelleId": p1_id,
                        "cultureId": c_id
                    }))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_z2_p1.status(), StatusCode::CREATED);

    // 6. Consultation et tri automatique par ordreParcours
    let res_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/zones?parcelle_id={p1_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_list.status(), StatusCode::OK);
    let bytes_list = res_list.into_body().collect().await.unwrap().to_bytes();
    let zones_list: Value = serde_json::from_slice(&bytes_list).unwrap();
    let zones_arr = zones_list.as_array().unwrap();
    assert_eq!(zones_arr.len(), 2);
    assert_eq!(zones_arr[0]["ordreParcours"], 1);
    assert_eq!(zones_arr[0]["parcelleNom"], "Parcelle 1");
    assert_eq!(zones_arr[0]["cultureNom"], "Maïs Jaune");
    assert_eq!(zones_arr[1]["ordreParcours"], 2);
}
