use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expiration_hours: i64,
    pub robot_secret_key: String,
    pub server_host: String,
    pub server_port: u16,
    /// Dossier des fichiers statiques du frontend, servis à la racine `/`.
    pub frontend_dir: String,
}

impl Config {
    pub fn from_env() -> Self {
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://kin_agri_tech.db?mode=rwc".to_string());
        let jwt_secret = env::var("JWT_SECRET")
            .unwrap_or_else(|_| "roboagri_kin_super_secret_jwt_key_2026_securise".to_string());
        let jwt_expiration_hours = env::var("JWT_EXPIRATION_HOURS")
            .ok()
            .and_then(|h| h.parse::<i64>().ok())
            .unwrap_or(24);
        let robot_secret_key = env::var("ROBOT_SECRET_KEY")
            .or_else(|_| env::var("ROBOT_KEY"))
            .unwrap_or_else(|_| "roboagri_esp32_secret_key_k1n_2026".to_string());
        let server_host = env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let server_port = env::var("PORT")
            .or_else(|_| env::var("SERVER_PORT"))
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(8080);
        let frontend_dir = env::var("FRONTEND_DIR").unwrap_or_else(|_| "frontend".to_string());

        Self {
            database_url,
            jwt_secret,
            jwt_expiration_hours,
            robot_secret_key,
            server_host,
            server_port,
            frontend_dir,
        }
    }
}
