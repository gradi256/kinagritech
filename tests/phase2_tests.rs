//! Tests de la phase 2 d'alignement : décisions sur recommandations, résolution d'incidents,
//! désactivation de comptes, annulation d'interventions, connexion robot, migrations.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

const ROBOT_SECRET: &str = "secret_robot_phase2_tests_2026";

struct Ctx {
    app: Router,
    pool: sqlx::SqlitePool,
    admin: String,
    mission_id: i64,
    zones: Vec<i64>,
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

async fn login(app: &Router, id: &str, mdp: &str) -> (StatusCode, Value) {
    call(
        app,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "identifiantConnexion": id, "motDePasse": mdp })),
    )
    .await
}

async fn token_de(app: &Router, id: &str, mdp: &str) -> String {
    let (st, v) = login(app, id, mdp).await;
    assert_eq!(st, StatusCode::OK, "login {id}: {v}");
    v["token"].as_str().unwrap().to_string()
}

/// Crée un gestionnaire et renvoie (id, jeton).
async fn creer_gestionnaire(ctx: &Ctx, ident: &str) -> (i64, String) {
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/utilisateurs",
        Some(&ctx.admin),
        Some(json!({
            "nom": format!("Gestionnaire {ident}"),
            "identifiantConnexion": ident,
            "motDePasse": "MotDePasse123!",
            "role": "gestionnaire"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let id = v["utilisateur"]["id"].as_i64().unwrap();
    let tok = token_de(&ctx.app, ident, "MotDePasse123!").await;
    (id, tok)
}

async fn setup() -> Ctx {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_phase2_alignement_2026".to_string();
    config.robot_secret_key = ROBOT_SECRET.to_string();

    let pool = init_db(&config.database_url).await.unwrap();
    let app = create_app(pool.clone(), config);
    let admin = token_de(&app, "admin", "AdminPassword123!").await;

    let (_, p) = call(
        &app,
        "POST",
        "/api/parcelles",
        Some(&admin),
        Some(json!({ "nom": "Parcelle Phase2", "localisation": "Kinshasa" })),
    )
    .await;
    let (_, c) = call(
        &app,
        "POST",
        "/api/cultures",
        Some(&admin),
        Some(json!({ "nom": "Culture Phase2" })),
    )
    .await;
    let mut zones = vec![];
    for i in 1..=3 {
        let (st, z) = call(
            &app,
            "POST",
            "/api/zones",
            Some(&admin),
            Some(json!({
                "nom": format!("Zone P2-{i}"),
                "ordreParcours": i,
                "parcelleId": p["id"],
                "cultureId": c["id"]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{z}");
        zones.push(z["id"].as_i64().unwrap());
    }
    let (st, m) = call(
        &app,
        "POST",
        "/api/missions",
        Some(&admin),
        Some(json!({ "robotId": 1, "zones": zones })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{m}");

    Ctx {
        app,
        pool,
        admin,
        mission_id: m["id"].as_i64().unwrap(),
        zones,
    }
}

/// Envoie une mesure robot ; renvoie l'id de la mesure.
async fn envoyer_mesure(ctx: &Ctx, seq: i32, indice: f64, statut: &str) -> i64 {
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
                        "bootId": "boot-p2",
                        "missionId": ctx.mission_id,
                        "zoneId": ctx.zones[0],
                        "numeroSequence": seq,
                        "valeurBrute": 300.0,
                        "indiceRelatif": indice,
                        "statut": statut,
                        "horodatage": "2026-11-01T20:30:00Z"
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

async fn premiere_recommandation(ctx: &Ctx) -> i64 {
    envoyer_mesure(ctx, 1, 20.0, "valide").await;
    let (_, v) = call(
        &ctx.app,
        "GET",
        "/api/recommandations",
        Some(&ctx.admin),
        None,
    )
    .await;
    v[0]["id"].as_i64().unwrap()
}

// ---------------------------------------------------------------- recommandations

#[tokio::test]
async fn recommandation_validee_sans_creer_dintervention() {
    let ctx = setup().await;
    let (gid, gtok) = creer_gestionnaire(&ctx, "gest_reco").await;
    let rid = premiere_recommandation(&ctx).await;

    let (_, avant) = call(&ctx.app, "GET", "/api/recommandations", Some(&gtok), None).await;
    assert_eq!(avant[0]["decision"], "en_attente");
    assert!(avant[0]["decidePar"].is_null());

    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/recommandations/{rid}"),
        Some(&gtok),
        Some(json!({ "decision": "validee", "commentaire": "Vu sur le terrain" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["decision"], "validee");
    assert_eq!(v["decidePar"], "Gestionnaire gest_reco");
    assert_eq!(v["commentaire"], "Vu sur le terrain");
    assert!(v["decideLe"].is_string());
    assert_eq!(v["statutAction"], "arrosage_recommande");

    // Aucun effet physique : aucune intervention créée
    let (_, interv) = call(&ctx.app, "GET", "/api/arrosages-manuels", Some(&gtok), None).await;
    assert_eq!(interv.as_array().unwrap().len(), 0);
    let (_, synth) = call(&ctx.app, "GET", "/api/rapports/synthese", Some(&gtok), None).await;
    assert_eq!(synth["totalArrosagesManuels"], 0);

    // Filtre ?decision=
    let (_, att) = call(
        &ctx.app,
        "GET",
        "/api/recommandations?decision=en_attente",
        Some(&gtok),
        None,
    )
    .await;
    assert_eq!(att.as_array().unwrap().len(), 0);
    let (_, val) = call(
        &ctx.app,
        "GET",
        "/api/recommandations?decision=validee",
        Some(&gtok),
        None,
    )
    .await;
    assert_eq!(val.as_array().unwrap().len(), 1);
    let (st, _) = call(
        &ctx.app,
        "GET",
        "/api/recommandations?decision=n_importe_quoi",
        Some(&gtok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let _ = gid;
}

#[tokio::test]
async fn recommandation_rejetee_puis_double_decision_409() {
    let ctx = setup().await;
    let rid = premiere_recommandation(&ctx).await;
    let uri = format!("/api/recommandations/{rid}");

    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "decision": "rejetee" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["decision"], "rejetee");
    assert!(v["commentaire"].is_null());

    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "decision": "validee" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn recommandation_erreurs_404_400() {
    let ctx = setup().await;
    let rid = premiere_recommandation(&ctx).await;

    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/recommandations/99999",
        Some(&ctx.admin),
        Some(json!({ "decision": "validee" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    for corps in [
        json!({ "decision": "peut-etre" }),
        json!({}),
        json!({ "decision": 3 }),
    ] {
        let (st, _) = call(
            &ctx.app,
            "PATCH",
            &format!("/api/recommandations/{rid}"),
            Some(&ctx.admin),
            Some(corps),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }

    // Ligne qui n'est pas une recommandation d'arrosage -> 400
    sqlx::query("UPDATE recommandations SET statut_action = 'aucune_action' WHERE id = ?")
        .bind(rid)
        .execute(&ctx.pool)
        .await
        .unwrap();
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/recommandations/{rid}"),
        Some(&ctx.admin),
        Some(json!({ "decision": "validee" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Sans jeton -> 401
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/recommandations/{rid}"),
        None,
        Some(json!({ "decision": "validee" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

// ---------------------------------------------------------------- incidents

#[tokio::test]
async fn incident_resolution_et_409() {
    let ctx = setup().await;
    // Une mesure invalide crée un incident
    envoyer_mesure(&ctx, 1, 150.0, "invalide").await;
    let (_, journal) = call(
        &ctx.app,
        "GET",
        "/api/rapports/incidents",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(journal[0]["statut"], "ouvert");
    assert!(journal[0]["resolution"].is_null());
    let iid = journal[0]["id"].as_i64().unwrap();

    let uri = format!("/api/incidents/{iid}/resolution");
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "resolution": "   " })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(&ctx.app, "PATCH", &uri, Some(&ctx.admin), Some(json!({}))).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "resolution": "Sonde remplacée" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["statut"], "resolu");
    assert_eq!(v["resolution"], "Sonde remplacée");
    assert!(v["resoluLe"].is_string());

    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &uri,
        Some(&ctx.admin),
        Some(json!({ "resolution": "Autre" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/incidents/99999/resolution",
        Some(&ctx.admin),
        Some(json!({ "resolution": "x" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Détail de mission : champs snake_case conservés + nouveaux champs
    let (_, det) = call(
        &ctx.app,
        "GET",
        &format!("/api/missions/{}", ctx.mission_id),
        Some(&ctx.admin),
        None,
    )
    .await;
    let inc = &det["incidents"][0];
    assert_eq!(inc["statut"], "resolu");
    assert_eq!(inc["resolution"], "Sonde remplacée");
    assert!(inc["type_incident"].is_string());
    assert!(inc["resolu_le"].is_string());
}

// ---------------------------------------------------------------- utilisateurs

#[tokio::test]
async fn desactivation_refuse_login_et_jeton() {
    let ctx = setup().await;
    let (gid, gtok) = creer_gestionnaire(&ctx, "gest_off").await;

    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/utilisateurs/{gid}/statut"),
        Some(&ctx.admin),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["actif"], false);

    // Login refusé avec le même 401 neutre qu'un mauvais mot de passe
    let (st, inactif) = login(&ctx.app, "gest_off", "MotDePasse123!").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st2, mauvais) = login(&ctx.app, "gest_off", "mauvais_mdp_123").await;
    assert_eq!(st2, StatusCode::UNAUTHORIZED);
    assert_eq!(inactif["message"], mauvais["message"]);

    // Jeton déjà émis refusé
    let (st, _) = call(&ctx.app, "GET", "/api/parcelles", Some(&gtok), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Liste : champ actif présent
    let (_, liste) = call(&ctx.app, "GET", "/api/utilisateurs", Some(&ctx.admin), None).await;
    let g = liste
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["id"] == gid)
        .unwrap();
    assert_eq!(g["actif"], false);

    // Réactivation
    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/utilisateurs/{gid}/statut"),
        Some(&ctx.admin),
        Some(json!({ "actif": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["actif"], true);
    let (st, _) = login(&ctx.app, "gest_off", "MotDePasse123!").await;
    assert_eq!(st, StatusCode::OK);
}

#[tokio::test]
async fn desactivation_interdits_et_droits() {
    let ctx = setup().await;
    let (gid, gtok) = creer_gestionnaire(&ctx, "gest_droits").await;

    // Auto-désactivation -> 409 (l'administrateur d'amorçage est l'id 1)
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/utilisateurs/1/statut",
        Some(&ctx.admin),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Gestionnaire -> 403
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/utilisateurs/{gid}/statut"),
        Some(&gtok),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Inexistant -> 404 ; corps invalide -> 400
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/utilisateurs/99999/statut",
        Some(&ctx.admin),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/utilisateurs/{gid}/statut"),
        Some(&ctx.admin),
        Some(json!({ "actif": "oui" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn desactivation_dun_autre_admin_puis_dernier_admin_protege() {
    let ctx = setup().await;
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/utilisateurs",
        Some(&ctx.admin),
        Some(json!({
            "nom": "Second Admin", "identifiantConnexion": "admin2",
            "motDePasse": "MotDePasse123!", "role": "administrateur"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let admin2 = v["utilisateur"]["id"].as_i64().unwrap();
    let tok2 = token_de(&ctx.app, "admin2", "MotDePasse123!").await;

    // Deux admins actifs : en désactiver un autre est permis
    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/utilisateurs/{admin2}/statut"),
        Some(&ctx.admin),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    // Le jeton d'admin2 est refusé, donc il ne peut plus agir sur le dernier admin actif
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/utilisateurs/1/statut",
        Some(&tok2),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    // Le dernier administrateur actif (id 1) ne peut pas se désactiver : 409
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/utilisateurs/1/statut",
        Some(&ctx.admin),
        Some(json!({ "actif": false })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (_, liste) = call(&ctx.app, "GET", "/api/utilisateurs", Some(&ctx.admin), None).await;
    assert_eq!(liste[0]["actif"], true);
}

// ---------------------------------------------------------------- arrosages manuels

async fn creer_arrosage(ctx: &Ctx, tok: &str) -> i64 {
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/arrosages-manuels",
        Some(tok),
        Some(json!({ "zoneId": ctx.zones[0], "dureeMinutes": 15 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    v["id"].as_i64().unwrap()
}

#[tokio::test]
async fn annulation_intervention_droits_et_synthese() {
    let ctx = setup().await;
    let (_, tok_a) = creer_gestionnaire(&ctx, "gest_a").await;
    let (_, tok_b) = creer_gestionnaire(&ctx, "gest_b").await;

    let id1 = creer_arrosage(&ctx, &tok_a).await;
    let id2 = creer_arrosage(&ctx, &tok_a).await;
    let (_, synth) = call(
        &ctx.app,
        "GET",
        "/api/rapports/synthese",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(synth["totalArrosagesManuels"], 2);

    // Liste enrichie
    let (_, liste) = call(
        &ctx.app,
        "GET",
        "/api/arrosages-manuels",
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(liste[0]["statut"], "enregistree");
    assert!(liste[0]["motifAnnulation"].is_null());
    assert!(liste[0]["zoneNom"].is_string());
    assert!(liste[0]["parcelleNom"].is_string());
    assert!(liste[0]["utilisateurNom"].is_string());

    // Autre gestionnaire -> 403
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{id1}/annulation"),
        Some(&tok_b),
        Some(json!({ "motif": "Erreur de saisie" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Motif vide -> 400 ; inexistant -> 404
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{id1}/annulation"),
        Some(&tok_a),
        Some(json!({ "motif": " " })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        "/api/arrosages-manuels/99999/annulation",
        Some(&tok_a),
        Some(json!({ "motif": "x" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Auteur -> OK
    let (st, v) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{id1}/annulation"),
        Some(&tok_a),
        Some(json!({ "motif": "Erreur de saisie" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["statut"], "annulee");
    assert_eq!(v["motifAnnulation"], "Erreur de saisie");

    // Déjà annulée -> 409
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{id1}/annulation"),
        Some(&tok_a),
        Some(json!({ "motif": "Encore" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Administrateur -> OK sur l'intervention d'un autre
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{id2}/annulation"),
        Some(&ctx.admin),
        Some(json!({ "motif": "Doublon" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Exclues de la synthèse et de l'export, et de la vue de compatibilité INTERVENTION
    let (_, synth) = call(
        &ctx.app,
        "GET",
        "/api/rapports/synthese",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(synth["totalArrosagesManuels"], 0);
    let (_, export) = call(
        &ctx.app,
        "GET",
        "/api/rapports/export",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(export["synthese"]["totalArrosagesManuels"], 0);
    let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM INTERVENTION")
        .fetch_one(&ctx.pool)
        .await
        .unwrap();
    assert_eq!(n.0, 0);
}

// ---------------------------------------------------------------- enrichissements

#[tokio::test]
async fn capteur_alias_robot_id_et_robot_inexistant() {
    let ctx = setup().await;
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(json!({ "code": "CAP-X1", "type": "Humidité du sol", "robotId": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["robotId"], 2);

    let (st, _) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(json!({ "code": "CAP-X2", "type": "Humidité du sol", "robotId": 999 })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Sans robotId : défaut 1
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/capteurs",
        Some(&ctx.admin),
        Some(json!({ "code": "CAP-X3", "type": "Distance" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(v["robotId"], 1);
}

#[tokio::test]
async fn robot_connecte_selon_heartbeat() {
    let ctx = setup().await;
    // Robot 1 sans heartbeat récent
    sqlx::query(
        "UPDATE robots SET derniere_activite = datetime('now', '-10 minutes') WHERE id = 1",
    )
    .execute(&ctx.pool)
    .await
    .unwrap();
    let (_, r) = call(&ctx.app, "GET", "/api/robot/status?robot_id=1", None, None).await;
    assert_eq!(r["connecte"], false);
    assert_eq!(r["statutConnexion"], "Hors ligne");
    assert_eq!(r["actif"], true);

    // Heartbeat -> connecté
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/robot/heartbeat",
        None,
        Some(json!({
            "robotId": 1, "missionId": ctx.mission_id, "etat": "en_cours", "etapeOrdre": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, r) = call(&ctx.app, "GET", "/api/robot/status?robot_id=1", None, None).await;
    assert_eq!(r["connecte"], true);
    assert_eq!(r["statutConnexion"], "Connecté");

    // Liste : le robot 2 n'a jamais eu de heartbeat récent depuis son amorçage -> reste récent ici,
    // on le rend inactif pour vérifier le libellé.
    sqlx::query("UPDATE robots SET actif = 0 WHERE id = 2")
        .execute(&ctx.pool)
        .await
        .unwrap();
    let (_, liste) = call(&ctx.app, "GET", "/api/robots", Some(&ctx.admin), None).await;
    let r2 = liste
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == 2)
        .unwrap();
    assert_eq!(r2["connecte"], false);
    assert_eq!(r2["statutConnexion"], "Inactif");
}

#[tokio::test]
async fn mesures_et_missions_enrichies() {
    let ctx = setup().await;
    envoyer_mesure(&ctx, 1, 50.0, "valide").await;

    let (_, mesures) = call(&ctx.app, "GET", "/api/mesures", Some(&ctx.admin), None).await;
    assert_eq!(mesures[0]["zoneNom"], "Zone P2-1");
    assert_eq!(mesures[0]["parcelleNom"], "Parcelle Phase2");
    // Champs existants en snake_case conservés
    assert!(mesures[0]["indice_relatif"].is_number());
    assert!(mesures[0]["zone_id"].is_number());

    let (_, missions) = call(&ctx.app, "GET", "/api/missions", Some(&ctx.admin), None).await;
    assert_eq!(missions[0]["parcelleNom"], "Parcelle Phase2");
    assert_eq!(missions[0]["totalEtapes"], 3);
    let zones = missions[0]["zones"].as_array().unwrap();
    assert_eq!(zones.len(), 3);
    assert_eq!(zones[0]["zoneNom"], "Zone P2-1");
    assert_eq!(zones[2]["zoneNom"], "Zone P2-3");
}

// ---------------------------------------------------------------- migrations

#[tokio::test]
async fn migration_idempotente_sur_base_fichier() {
    let chemin =
        std::env::temp_dir().join(format!("kin_phase2_migration_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&chemin);
    let url = format!("sqlite://{}?mode=rwc", chemin.display());

    // Simule une base d'avant la phase 2 : tables sans les nouvelles colonnes.
    {
        let pool = sqlx::SqlitePool::connect(&url).await.unwrap();
        sqlx::query(
            "CREATE TABLE utilisateurs (
                id INTEGER PRIMARY KEY AUTOINCREMENT, nom TEXT NOT NULL,
                identifiant_connexion TEXT NOT NULL UNIQUE, mot_de_passe_hash TEXT NOT NULL,
                role TEXT NOT NULL CHECK(role IN ('administrateur', 'gestionnaire')),
                cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
                mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO utilisateurs (nom, identifiant_connexion, mot_de_passe_hash, role)
             VALUES ('Ancien', 'ancien', 'x', 'administrateur')",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;
    }

    for _ in 0..2 {
        let pool = init_db(&url).await.expect("init_db doit être rejouable");
        let colonnes = |table: &'static str| {
            let pool = pool.clone();
            async move {
                let v: Vec<(String,)> =
                    sqlx::query_as(&format!("SELECT name FROM pragma_table_info('{table}')"))
                        .fetch_all(&pool)
                        .await
                        .unwrap();
                v.into_iter().map(|c| c.0).collect::<Vec<_>>()
            }
        };
        assert!(
            colonnes("utilisateurs")
                .await
                .contains(&"actif".to_string())
        );
        for c in ["decision", "decide_par", "decide_le", "commentaire"] {
            assert!(
                colonnes("recommandations").await.contains(&c.to_string()),
                "{c}"
            );
        }
        for c in ["statut", "resolution", "resolu_par", "resolu_le"] {
            assert!(colonnes("incidents").await.contains(&c.to_string()), "{c}");
        }
        for c in ["statut", "motif_annulation", "annule_par", "annule_le"] {
            assert!(
                colonnes("arrosages_manuels").await.contains(&c.to_string()),
                "{c}"
            );
        }
        // Le compte préexistant est actif par défaut
        let actif: (i64,) =
            sqlx::query_as("SELECT actif FROM utilisateurs WHERE identifiant_connexion = 'ancien'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(actif.0, 1);
        pool.close().await;
    }

    let _ = std::fs::remove_file(&chemin);
}
