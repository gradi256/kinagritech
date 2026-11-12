use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn setup_test_app() -> (axum::Router, Config) {
    let mut config = Config::from_env();
    // Utilisation d'une base SQLite en mémoire isolée pour chaque suite de tests
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "test_secret_cle_jwt_super_longue_et_securisee_123456".to_string();

    let pool = init_db(&config.database_url)
        .await
        .expect("Échec d'initialisation de la base de test en mémoire");

    let app = create_app(pool, config.clone());
    (app, config)
}

#[tokio::test]
async fn test_health_check() {
    let (app, _) = setup_test_app().await;

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_login_admin_par_defaut() {
    let (app, _) = setup_test_app().await;

    let login_payload = json!({
        "identifiantConnexion": "admin",
        "motDePasse": "AdminPassword123!"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&login_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();

    assert_eq!(body["role"], "administrateur");
    assert_eq!(body["identifiantConnexion"], "admin");
    assert!(body["token"].is_string());
    assert!(body["jeton"].is_string());
}

#[tokio::test]
async fn test_login_echec_mauvais_mot_de_passe() {
    let (app, _) = setup_test_app().await;

    let login_payload = json!({
        "identifiantConnexion": "admin",
        "motDePasse": "MauvaisMotDePasse!"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&login_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["statut"], "erreur");
    assert!(body["message"].as_str().unwrap().contains("incorrect"));
}

#[tokio::test]
async fn test_restriction_role_gestionnaire_sur_routes_admin() {
    let (app, _) = setup_test_app().await;

    // 1. Connexion admin pour créer un gestionnaire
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
    let admin_body: Value = serde_json::from_slice(&bytes).unwrap();
    let admin_token = admin_body["token"].as_str().unwrap();

    // 2. Création d'un compte gestionnaire
    let new_user = json!({
        "nom": "Jean Gestionnaire",
        "identifiantConnexion": "jean_gestion",
        "motDePasse": "Securise2026!",
        "role": "gestionnaire"
    });
    let res_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&new_user).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_create.status(), StatusCode::CREATED);

    // 3. Connexion du gestionnaire
    let gest_login = json!({
        "identifiantConnexion": "jean_gestion",
        "motDePasse": "Securise2026!"
    });
    let res_gest_login = app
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
    assert_eq!(res_gest_login.status(), StatusCode::OK);
    let bytes_gest = res_gest_login
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let gest_body: Value = serde_json::from_slice(&bytes_gest).unwrap();
    let gest_token = gest_body["token"].as_str().unwrap();
    assert_eq!(gest_body["role"], "gestionnaire");

    // 4. Tentative d'accès du gestionnaire à GET /api/utilisateurs -> Doit être FORBIDDEN (403)
    let res_forbidden_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_forbidden_get.status(), StatusCode::FORBIDDEN);

    // 5. Tentative de création par le gestionnaire -> FORBIDDEN (403)
    let res_forbidden_post = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {gest_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&new_user).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_forbidden_post.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_unicite_identifiant_connexion() {
    let (app, _) = setup_test_app().await;

    // Login admin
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
    let admin_body: Value = serde_json::from_slice(&bytes).unwrap();
    let admin_token = admin_body["token"].as_str().unwrap();

    // Tentative d'ajouter un utilisateur avec l'identifiant "admin" qui existe déjà
    let duplicate_payload = json!({
        "nom": "Autre Admin",
        "identifiantConnexion": "admin",
        "motDePasse": "Password2026!",
        "role": "administrateur"
    });

    let res_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&duplicate_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res_dup.status(), StatusCode::CONFLICT);
    let bytes = res_dup.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["statut"], "erreur");
    assert!(body["message"].as_str().unwrap().contains("déjà utilisé"));
}

#[tokio::test]
async fn test_validation_mdp_et_role() {
    let (app, _) = setup_test_app().await;

    // Login admin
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
    let admin_body: Value = serde_json::from_slice(&bytes).unwrap();
    let admin_token = admin_body["token"].as_str().unwrap();

    // 1. Mot de passe trop court (< 8 caractères)
    let weak_pass = json!({
        "nom": "Agent Test",
        "identifiantConnexion": "agent_court",
        "motDePasse": "court",
        "role": "gestionnaire"
    });
    let res_pass = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&weak_pass).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_pass.status(), StatusCode::BAD_REQUEST);

    // 2. Rôle inconnu
    let invalid_role = json!({
        "nom": "Agent Test",
        "identifiantConnexion": "agent_role_invalide",
        "motDePasse": "PasswordValide123!",
        "role": "super_hacker"
    });
    let res_role = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&invalid_role).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_role.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_crud_modification_utilisateur() {
    let (app, _) = setup_test_app().await;

    // Login admin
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
    let admin_body: Value = serde_json::from_slice(&bytes).unwrap();
    let admin_token = admin_body["token"].as_str().unwrap();

    // Créer un utilisateur
    let user_to_create = json!({
        "nom": "Pierre Modif",
        "identifiantConnexion": "pierre_m",
        "motDePasse": "PierrePass123!",
        "role": "gestionnaire"
    });
    let res_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&user_to_create).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_create.status(), StatusCode::CREATED);
    let bytes = res_create.into_body().collect().await.unwrap().to_bytes();
    let created: Value = serde_json::from_slice(&bytes).unwrap();
    let user_id = created["utilisateur"]["id"].as_i64().unwrap();

    // Modification du compte
    let update_payload = json!({
        "nom": "Pierre Modifié Senior",
        "identifiantConnexion": "pierre_senior"
    });
    let res_update = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/utilisateurs/{user_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&update_payload).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_update.status(), StatusCode::OK);
    let bytes = res_update.into_body().collect().await.unwrap().to_bytes();
    let updated: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(updated["nom"], "Pierre Modifié Senior");
    assert_eq!(updated["identifiantConnexion"], "pierre_senior");

    // Vérification de la liste
    let res_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/utilisateurs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_list.status(), StatusCode::OK);
    let bytes = res_list.into_body().collect().await.unwrap().to_bytes();
    let users_list: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(users_list.as_array().unwrap().len() >= 2);
}
