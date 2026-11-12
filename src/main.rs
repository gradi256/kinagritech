use kin_agri_tech::{config::Config, create_app, db::init_db};
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialisation des logs structurés
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kin_agri_tech=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Chargement de la configuration
    let config = Config::from_env();
    tracing::info!("Démarrage du backend RoboAgri-Kin...");

    // Initialisation de la base de données SQLite et seed
    let pool = init_db(&config.database_url).await?;
    tracing::info!(
        database_url = %config.database_url,
        "Base de données SQLite connectée et schémas vérifiés."
    );

    // Construction de l'application Axum
    let app = create_app(pool, config.clone());

    let addr: SocketAddr = format!("{}:{}", config.server_host, config.server_port).parse()?;
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Serveur Axum en écoute sur http://{}", addr);

    axum::serve(listener, app).await?;

    Ok(())
}
