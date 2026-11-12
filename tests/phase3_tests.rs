//! Tests de la phase 3 : demandes de compte (SQ01 : approbation par un administrateur),
//! rôle lu en base (P4), incidents ouverts (P2), activités récentes (P3), missions
//! terminées par mois (P5).

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use kin_agri_tech::{config::Config, create_app, db::init_db};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Ctx {
    app: Router,
    pool: sqlx::SqlitePool,
    admin: String,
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

async fn setup() -> Ctx {
    let mut config = Config::from_env();
    config.database_url = "sqlite::memory:".to_string();
    config.jwt_secret = "jwt_secret_pour_tests_phase3_accueil_2026".to_string();
    config.robot_secret_key = "secret_robot_phase3_tests_2026".to_string();

    let pool = init_db(&config.database_url).await.unwrap();
    let app = create_app(pool.clone(), config);
    let admin = token_de(&app, "admin", "AdminPassword123!").await;
    Ctx { app, pool, admin }
}

async fn creer_utilisateur(ctx: &Ctx, ident: &str, role: &str) -> i64 {
    let (st, v) = call(
        &ctx.app,
        "POST",
        "/api/utilisateurs",
        Some(&ctx.admin),
        Some(json!({
            "nom": format!("Compte {ident}"),
            "identifiantConnexion": ident,
            "motDePasse": "MotDePasse123!",
            "role": role
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    v["utilisateur"]["id"].as_i64().unwrap()
}

async fn demander(ctx: &Ctx, corps: Value) -> (StatusCode, Value) {
    call(
        &ctx.app,
        "POST",
        "/api/auth/demandes-compte",
        None,
        Some(corps),
    )
    .await
}

fn corps_demande(ident: &str) -> Value {
    json!({
        "nom": format!("Demandeur {ident}"),
        "identifiantConnexion": ident,
        "motDePasse": "Demande2026!",
        "motif": "Suivi des parcelles de la zone B"
    })
}

async fn deposer(ctx: &Ctx, ident: &str) -> i64 {
    let (st, v) = demander(ctx, corps_demande(ident)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    v["id"].as_i64().unwrap()
}

async fn decider(ctx: &Ctx, tok: &str, id: i64, corps: Value) -> (StatusCode, Value) {
    call(
        &ctx.app,
        "PATCH",
        &format!("/api/demandes-compte/{id}"),
        Some(tok),
        Some(corps),
    )
    .await
}

// ------------------------------------------------------------ demandes de compte

#[tokio::test]
async fn demande_publique_role_ignore_approbation_puis_connexion() {
    let ctx = setup().await;

    // Public : aucun jeton ; un champ `role` éventuel est ignoré
    let mut corps = corps_demande("nouveau_gest");
    corps["role"] = json!("administrateur");
    let (st, v) = demander(&ctx, corps).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(v["statut"], "en_attente");
    assert!(v["message"].as_str().unwrap().contains("administrateur"));
    let id = v["id"].as_i64().unwrap();

    // Tant que la demande est en attente : même 401 neutre qu'un mauvais mot de passe
    let (st_attente, v_attente) = login(&ctx.app, "nouveau_gest", "Demande2026!").await;
    assert_eq!(st_attente, StatusCode::UNAUTHORIZED);
    let (st_mauvais, v_mauvais) = login(&ctx.app, "admin", "MauvaisMotDePasse").await;
    assert_eq!(st_mauvais, StatusCode::UNAUTHORIZED);
    assert_eq!(v_attente, v_mauvais);

    // Liste administrateur, sans hash de mot de passe
    let (st, liste) = call(
        &ctx.app,
        "GET",
        "/api/demandes-compte?statut=en_attente",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let liste = liste.as_array().unwrap();
    assert_eq!(liste.len(), 1);
    let d = &liste[0];
    assert_eq!(d["identifiantConnexion"], "nouveau_gest");
    assert_eq!(d["nom"], "Demandeur nouveau_gest");
    assert_eq!(d["motif"], "Suivi des parcelles de la zone B");
    assert!(d["creeLe"].is_string());
    assert!(d["traitePar"].is_null());
    let texte = serde_json::to_string(d).unwrap();
    assert!(!texte.contains("argon2") && !texte.to_lowercase().contains("hash"));

    // Approbation : compte gestionnaire actif, même mot de passe
    let (st, v) = decider(&ctx, &ctx.admin, id, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["statut"], "approuvee");
    assert_eq!(v["traitePar"], "Administrateur Système");
    assert!(v["traiteLe"].is_string());
    let uid = v["utilisateurId"].as_i64().unwrap();

    let (st, v) = login(&ctx.app, "nouveau_gest", "Demande2026!").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["role"], "gestionnaire");

    let (_, users) = call(&ctx.app, "GET", "/api/utilisateurs", Some(&ctx.admin), None).await;
    let u = users
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["id"].as_i64() == Some(uid))
        .unwrap();
    assert_eq!(u["role"], "gestionnaire");
    assert_eq!(u["actif"], true);

    // Double décision -> 409
    let (st, _) = decider(&ctx, &ctx.admin, id, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (st, _) = decider(
        &ctx,
        &ctx.admin,
        id,
        json!({ "decision": "rejetee", "motifRejet": "Trop tard" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn demande_doublons_409() {
    let ctx = setup().await;

    // Identifiant d'un utilisateur existant
    let (st, _) = demander(&ctx, corps_demande("admin")).await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Identifiant d'une demande en attente
    deposer(&ctx, "doublon").await;
    let (st, _) = demander(&ctx, corps_demande("doublon")).await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Création directe par un admin avec l'identifiant d'une demande en attente -> 409
    let (st, _) = call(
        &ctx.app,
        "POST",
        "/api/utilisateurs",
        Some(&ctx.admin),
        Some(json!({
            "nom": "Compte direct",
            "identifiantConnexion": "doublon",
            "motDePasse": "MotDePasse123!",
            "role": "gestionnaire"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn demande_validations_400() {
    let ctx = setup().await;
    let cas = [
        json!({ "nom": "Demandeur", "identifiantConnexion": "ab", "motDePasse": "Demande2026!" }),
        json!({ "nom": "Demandeur", "identifiantConnexion": "avec espace", "motDePasse": "Demande2026!" }),
        json!({ "nom": "Demandeur", "identifiantConnexion": "court_mdp", "motDePasse": "1234567" }),
        json!({ "nom": "", "identifiantConnexion": "sans_nom", "motDePasse": "Demande2026!" }),
        json!({ "identifiantConnexion": "manque_nom", "motDePasse": "Demande2026!" }),
    ];
    for corps in cas {
        let (st, v) = demander(&ctx, corps.clone()).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{corps} -> {v}");
        assert!(v["message"].is_string());
    }
}

#[tokio::test]
async fn demande_plafond_429() {
    let ctx = setup().await;
    for i in 0..50 {
        sqlx::query(
            "INSERT INTO demandes_compte (nom, identifiant_connexion, mot_de_passe_hash) VALUES (?, ?, 'x')",
        )
        .bind(format!("Demandeur {i}"))
        .bind(format!("remplissage_{i}"))
        .execute(&ctx.pool)
        .await
        .unwrap();
    }
    let (st, v) = demander(&ctx, corps_demande("une_de_trop")).await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS, "{v}");
    assert!(v["message"].is_string());

    // Une demande traitée libère une place
    sqlx::query("UPDATE demandes_compte SET statut = 'rejetee', motif_rejet = 'test' WHERE id = 1")
        .execute(&ctx.pool)
        .await
        .unwrap();
    let (st, _) = demander(&ctx, corps_demande("une_de_trop")).await;
    assert_eq!(st, StatusCode::CREATED);
}

#[tokio::test]
async fn demande_gestionnaire_403_sur_liste_et_decision() {
    let ctx = setup().await;
    let id = deposer(&ctx, "cible_403").await;
    creer_utilisateur(&ctx, "gest_403", "gestionnaire").await;
    let gtok = token_de(&ctx.app, "gest_403", "MotDePasse123!").await;

    let (st, _) = call(&ctx.app, "GET", "/api/demandes-compte", Some(&gtok), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = decider(&ctx, &gtok, id, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Sans jeton : 401
    let (st, _) = call(&ctx.app, "GET", "/api/demandes-compte", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn demande_rejet_motif_obligatoire_et_historique() {
    let ctx = setup().await;
    let id = deposer(&ctx, "a_rejeter").await;

    let (st, _) = decider(&ctx, &ctx.admin, id, json!({ "decision": "rejetee" })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = decider(
        &ctx,
        &ctx.admin,
        id,
        json!({ "decision": "rejetee", "motifRejet": "   " }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = decider(&ctx, &ctx.admin, id, json!({ "decision": "peut-etre" })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = decider(&ctx, &ctx.admin, 9999, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, v) = decider(
        &ctx,
        &ctx.admin,
        id,
        json!({ "decision": "rejetee", "motifRejet": "Personne inconnue de l'exploitation" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["statut"], "rejetee");
    assert_eq!(v["motifRejet"], "Personne inconnue de l'exploitation");
    assert!(v["utilisateurId"].is_null());

    // Aucun compte créé ; connexion toujours refusée
    let (st, _) = login(&ctx.app, "a_rejeter", "Demande2026!").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    // Double décision -> 409
    let (st, _) = decider(&ctx, &ctx.admin, id, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Filtres de la liste
    let (_, rejetees) = call(
        &ctx.app,
        "GET",
        "/api/demandes-compte?statut=rejetee",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(rejetees.as_array().unwrap().len(), 1);
    let (_, attente) = call(
        &ctx.app,
        "GET",
        "/api/demandes-compte?statut=en_attente",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(attente.as_array().unwrap().len(), 0);
    let (st, _) = call(
        &ctx.app,
        "GET",
        "/api/demandes-compte?statut=inconnu",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn approbation_409_si_identifiant_pris_entre_temps() {
    let ctx = setup().await;
    let id = deposer(&ctx, "course").await;
    // Simule un compte créé hors API avec le même identifiant
    sqlx::query(
        "INSERT INTO utilisateurs (nom, identifiant_connexion, mot_de_passe_hash, role) VALUES ('Autre', 'course', 'x', 'gestionnaire')",
    )
    .execute(&ctx.pool)
    .await
    .unwrap();
    let (st, _) = decider(&ctx, &ctx.admin, id, json!({ "decision": "approuvee" })).await;
    assert_eq!(st, StatusCode::CONFLICT);
    // Transaction annulée : la demande reste en attente
    let (statut,): (String,) = sqlx::query_as("SELECT statut FROM demandes_compte WHERE id = ?")
        .bind(id)
        .fetch_one(&ctx.pool)
        .await
        .unwrap();
    assert_eq!(statut, "en_attente");
}

// ------------------------------------------------------------ P4 : rôle lu en base

#[tokio::test]
async fn admin_retrograde_perd_ses_droits_avec_son_ancien_jeton() {
    let ctx = setup().await;
    let id = creer_utilisateur(&ctx, "admin_temp", "administrateur").await;
    let ancien = token_de(&ctx.app, "admin_temp", "MotDePasse123!").await;

    let (st, _) = call(&ctx.app, "GET", "/api/utilisateurs", Some(&ancien), None).await;
    assert_eq!(st, StatusCode::OK);

    let (st, v) = call(
        &ctx.app,
        "PUT",
        &format!("/api/utilisateurs/{id}"),
        Some(&ctx.admin),
        Some(json!({ "role": "gestionnaire" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");

    let (st, _) = call(&ctx.app, "GET", "/api/utilisateurs", Some(&ancien), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    // Il reste un utilisateur authentifié (routes non administrateur)
    let (st, _) = call(
        &ctx.app,
        "GET",
        "/api/rapports/synthese",
        Some(&ancien),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
}

// ------------------------------------------------------------ P2, P3, P5 : rapports

/// Crée parcelle, culture, 3 zones et une mission ; renvoie (première zone, mission_id).
async fn donnees_agricoles(ctx: &Ctx) -> (i64, i64) {
    let (_, p) = call(
        &ctx.app,
        "POST",
        "/api/parcelles",
        Some(&ctx.admin),
        Some(json!({ "nom": "Parcelle P3", "localisation": "Kinshasa" })),
    )
    .await;
    let (_, c) = call(
        &ctx.app,
        "POST",
        "/api/cultures",
        Some(&ctx.admin),
        Some(json!({ "nom": "Culture P3" })),
    )
    .await;
    let mut zones = vec![];
    for i in 1..=3 {
        let (st, z) = call(
            &ctx.app,
            "POST",
            "/api/zones",
            Some(&ctx.admin),
            Some(json!({
                "nom": format!("Zone P3-{i}"),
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
        &ctx.app,
        "POST",
        "/api/missions",
        Some(&ctx.admin),
        Some(json!({ "robotId": 1, "zones": zones })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{m}");
    (zones[0], m["id"].as_i64().unwrap())
}

#[tokio::test]
async fn synthese_incidents_ouverts() {
    let ctx = setup().await;
    let (_, mission) = donnees_agricoles(&ctx).await;
    for statut in ["ouvert", "resolu", "ouvert"] {
        sqlx::query(
            "INSERT INTO incidents (mission_id, type_incident, description, statut) VALUES (?, 'obstacle', 'test', ?)",
        )
        .bind(mission)
        .bind(statut)
        .execute(&ctx.pool)
        .await
        .unwrap();
    }
    let (st, s) = call(
        &ctx.app,
        "GET",
        "/api/rapports/synthese",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(s["incidentsSignales"], 3);
    assert_eq!(s["incidentsOuverts"], 2);
}

#[tokio::test]
async fn activites_recentes_sans_intervention_annulee() {
    let ctx = setup().await;
    let (zone, _) = donnees_agricoles(&ctx).await;
    let mut ids = vec![];
    for duree in [7, 9] {
        let (st, v) = call(
            &ctx.app,
            "POST",
            "/api/arrosages-manuels",
            Some(&ctx.admin),
            Some(json!({ "zoneId": zone, "dureeMinutes": duree })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
        ids.push(v["id"].as_i64().unwrap());
    }
    let (st, _) = call(
        &ctx.app,
        "PATCH",
        &format!("/api/arrosages-manuels/{}/annulation", ids[1]),
        Some(&ctx.admin),
        Some(json!({ "motif": "Erreur de saisie" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (_, act) = call(
        &ctx.app,
        "GET",
        "/api/rapports/activites-recentes",
        Some(&ctx.admin),
        None,
    )
    .await;
    let arrosages: Vec<&Value> = act
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["type"] == "arrosage")
        .collect();
    assert_eq!(arrosages.len(), 1);
    assert!(arrosages[0]["detail"].as_str().unwrap().contains("7 min"));
}

#[tokio::test]
async fn missions_mensuelles_terminees() {
    let ctx = setup().await;
    let (_, mission) = donnees_agricoles(&ctx).await;
    sqlx::query("UPDATE missions SET date_creation = '2026-11-03 09:00:00' WHERE id = ?")
        .bind(mission)
        .execute(&ctx.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO missions (robot_id, utilisateur_id, etat, date_creation) VALUES (1, 1, 'terminée', '2026-11-04 09:00:00')",
    )
    .execute(&ctx.pool)
    .await
    .unwrap();

    let (st, v) = call(
        &ctx.app,
        "GET",
        "/api/rapports/missions-mensuelles",
        Some(&ctx.admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let nov = v
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["mois"] == "2026-11")
        .unwrap();
    assert_eq!(nov["total"], 2);
    assert_eq!(nov["terminees"], 1);
    for m in v.as_array().unwrap() {
        assert!(m["terminees"].as_i64().unwrap() <= m["total"].as_i64().unwrap());
    }
}
