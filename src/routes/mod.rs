pub mod auth;
pub mod capteurs;
pub mod cultures;
pub mod irrigation;
pub mod mesures;
pub mod missions;
pub mod parcelles;
pub mod rapports;
pub mod robot;
pub mod users;
pub mod zones;

use crate::AppState;
use axum::{
    Json, Router,
    routing::{get, patch, post, put},
};
use serde_json::json;

/// Désérialise un corps JSON déjà reçu en `Value` et convertit toute erreur de forme
/// (champ manquant, mauvais type) en 400, au lieu du 422 par défaut d'Axum.
pub fn parse_corps<T: serde::de::DeserializeOwned>(
    corps: serde_json::Value,
) -> Result<T, crate::error::AppError> {
    serde_json::from_value(corps).map_err(|e| {
        crate::error::AppError::BadRequest(format!("Corps de requête invalide : {e}."))
    })
}

pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Health check
        .route("/api/health", get(health_check))
        // Module 1 : Authentification & Gestion des Comptes (SQ01)
        .route("/api/auth/login", post(auth::login_handler))
        .route(
            "/api/auth/demandes-compte",
            post(auth::create_demande_compte_handler),
        )
        .route(
            "/api/utilisateurs",
            get(users::list_users_handler).post(users::create_user_handler),
        )
        .route("/api/utilisateurs/{id}", put(users::update_user_handler))
        .route(
            "/api/utilisateurs/{id}/statut",
            patch(users::update_user_statut_handler),
        )
        .route(
            "/api/demandes-compte",
            get(users::list_demandes_compte_handler),
        )
        .route(
            "/api/demandes-compte/{id}",
            patch(users::decider_demande_compte_handler),
        )
        // Module 2 : Gestion Agricole (Parcelles, Zones, Cultures - SQ06 & CO02)
        .route(
            "/api/parcelles",
            get(parcelles::list_parcelles_handler).post(parcelles::create_parcelle_handler),
        )
        .route(
            "/api/parcelles/{id}",
            get(parcelles::get_parcelle_handler)
                .put(parcelles::update_parcelle_handler)
                .delete(parcelles::delete_parcelle_handler),
        )
        .route(
            "/api/cultures",
            get(cultures::list_cultures_handler).post(cultures::create_culture_handler),
        )
        .route(
            "/api/cultures/{id}",
            get(cultures::get_culture_handler).put(cultures::update_culture_handler),
        )
        .route(
            "/api/zones",
            get(zones::list_zones_handler).post(zones::create_zone_handler),
        )
        .route(
            "/api/zones/{id}",
            get(zones::get_zone_handler)
                .put(zones::update_zone_handler)
                .delete(zones::delete_zone_handler),
        )
        // Module 3 : Planification et Suivi des Missions (SQ05, SQ07, SQ10 & CO02)
        .route(
            "/api/missions",
            get(missions::list_missions_handler).post(missions::create_mission_handler),
        )
        .route("/api/missions/{id}", get(missions::get_mission_handler))
        .route(
            "/api/incidents/{id}/resolution",
            patch(missions::resoudre_incident_handler),
        )
        .route("/api/robot/mission", get(robot::get_robot_mission_handler))
        .route("/api/robot/heartbeat", post(robot::robot_heartbeat_handler))
        .route(
            "/api/robot/status",
            get(robot::get_robot_telemetrie_handler),
        )
        .route("/api/robots", get(robot::list_robots_handler))
        .route(
            "/api/capteurs",
            get(capteurs::list_capteurs_handler).post(capteurs::create_capteur_handler),
        )
        .route(
            "/api/capteurs/{id}",
            get(capteurs::get_capteur_handler).put(capteurs::update_capteur_handler),
        )
        // Module 4 : Collecte des Mesures et Contrat ESP32 (SQ12, SQ14, SQ16 & CO02)
        .route(
            "/api/robot/events",
            post(mesures::receive_robot_event_handler),
        )
        .route("/api/mesures", get(mesures::list_mesures_handler))
        .route("/api/mesures/{id}", get(mesures::get_mesure_handler))
        // Module 5 : Irrigation et Décision (SQ02, SQ03, SQ09, SQ13 & CO02)
        .route("/api/seuils", post(irrigation::create_seuil_handler))
        .route(
            "/api/seuils/{zone_id}",
            get(irrigation::get_seuil_handler).put(irrigation::update_seuil_by_id_handler),
        )
        .route(
            "/api/journal/seuils",
            get(irrigation::get_historique_seuils_handler),
        )
        .route(
            "/api/recommandations",
            get(irrigation::list_recommandations_handler),
        )
        .route(
            "/api/recommandations/{id}",
            patch(irrigation::decider_recommandation_handler),
        )
        .route(
            "/api/arrosages-manuels",
            get(irrigation::list_arrosages_manuels_handler)
                .post(irrigation::create_arrosage_manuel_handler),
        )
        .route(
            "/api/arrosages-manuels/{id}/annulation",
            patch(irrigation::annuler_arrosage_manuel_handler),
        )
        // Module 6 : Supervision, Tableaux de Bord et Rapports (SQ04, SQ08 & CO02)
        .route(
            "/api/rapports/synthese",
            get(rapports::get_rapport_synthese_handler),
        )
        .route(
            "/api/rapports/historique-mesures",
            get(rapports::get_historique_mesures_handler),
        )
        .route(
            "/api/rapports/missions-mensuelles",
            get(rapports::get_missions_mensuelles_handler),
        )
        .route(
            "/api/rapports/activites-recentes",
            get(rapports::get_activites_recentes_handler),
        )
        .route(
            "/api/rapports/incidents",
            get(rapports::get_journal_incidents_handler),
        )
        .route(
            "/api/rapports/export",
            get(rapports::export_rapport_handler),
        )
        .with_state(state)
}

async fn health_check() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "RoboAgri-Kin Backend",
        "modules": [
            "Authentification & Gestion des Comptes (SQ01)",
            "Gestion Agricole : Parcelles, Zones & Cultures (SQ06, CO02)",
            "Planification et Suivi des Missions (SQ05, SQ07, SQ10, CO02)",
            "Collecte des Mesures et Contrat ESP32 (SQ12, SQ14, SQ16, CO02)",
            "Irrigation et Décision (SQ02, SQ03, SQ09, SQ13, CO02)",
            "Supervision, Tableaux de Bord et Rapports (SQ04, SQ08, CO02)"
        ]
    }))
}
