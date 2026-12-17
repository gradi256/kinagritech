use crate::error::AppError;
use crate::models::user::Role;
use crate::security::password::hash_password;
use sqlx::{Pool, Sqlite, sqlite::SqlitePoolOptions};

pub type DbPool = Pool<Sqlite>;

pub async fn init_db(database_url: &str) -> Result<DbPool, AppError> {
    let pool = SqlitePoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
        .map_err(AppError::DatabaseError)?;

    // Activation des contraintes de clés étrangères sous SQLite
    sqlx::query("PRAGMA foreign_keys = ON;")
        .execute(&pool)
        .await
        .map_err(AppError::DatabaseError)?;

    // 1. Table Utilisateurs (Module 1 - SQ01)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS utilisateurs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            identifiant_connexion TEXT NOT NULL UNIQUE,
            mot_de_passe_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK(role IN ('administrateur', 'gestionnaire')),
            actif INTEGER NOT NULL DEFAULT 1,
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_utilisateurs_identifiant 
        ON utilisateurs(identifiant_connexion);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 2. Table Parcelles (Module 2 - SQ06 & CO02)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS parcelles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            localisation TEXT NOT NULL,
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 3. Table Cultures (Module 2 - SQ06 & CO02)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS cultures (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL UNIQUE,
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 4. Table Zones (Module 2 - SQ06 & CO02)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS zones (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            localisation TEXT,
            ordre_parcours INTEGER NOT NULL CHECK(ordre_parcours >= 1),
            parcelle_id INTEGER NOT NULL REFERENCES parcelles(id) ON DELETE CASCADE,
            culture_id INTEGER NOT NULL REFERENCES cultures(id) ON DELETE RESTRICT,
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(parcelle_id, ordre_parcours)
        );
        CREATE INDEX IF NOT EXISTS idx_zones_parcelle ON zones(parcelle_id);
        CREATE INDEX IF NOT EXISTS idx_zones_culture ON zones(culture_id);
        CREATE INDEX IF NOT EXISTS idx_zones_ordre ON zones(parcelle_id, ordre_parcours);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 5. Table Robots (Module 3 - SQ05, SQ07, SQ10)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS robots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL UNIQUE,
            code_serie TEXT NOT NULL UNIQUE,
            actif BOOLEAN NOT NULL DEFAULT 1,
            niveau_batterie INTEGER NOT NULL DEFAULT 92,
            derniere_position TEXT NOT NULL DEFAULT 'Base d''amarrage',
            force_signal INTEGER NOT NULL DEFAULT -68,
            derniere_activite DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 5bis. Table Capteurs (Inventaire technique matériel)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS capteurs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            code TEXT NOT NULL UNIQUE,
            type_capteur TEXT NOT NULL,
            robot_id INTEGER NOT NULL REFERENCES robots(id),
            statut TEXT NOT NULL DEFAULT 'Connecté',
            dernier_signal TEXT NOT NULL DEFAULT 'Actif',
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 6. Table Missions (Module 3 - SQ05, SQ07, SQ10)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS missions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            robot_id INTEGER NOT NULL REFERENCES robots(id),
            utilisateur_id INTEGER NOT NULL REFERENCES utilisateurs(id),
            etat TEXT NOT NULL CHECK(etat IN ('planifiée', 'en_cours', 'terminée', 'interrompue')),
            date_creation DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_missions_robot ON missions(robot_id);
        CREATE INDEX IF NOT EXISTS idx_missions_etat ON missions(etat);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 7. Table Étapes de Mission (Module 3)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS etape_missions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            mission_id INTEGER NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
            zone_id INTEGER NOT NULL REFERENCES zones(id) ON DELETE RESTRICT,
            ordre INTEGER NOT NULL CHECK(ordre >= 1),
            statut TEXT NOT NULL CHECK(statut IN ('en_attente', 'en_cours', 'validee', 'echouee', 'interrompue')),
            UNIQUE(mission_id, ordre)
        );
        CREATE INDEX IF NOT EXISTS idx_etapes_mission ON etape_missions(mission_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 8. Table Incidents (Module 3)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS incidents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            mission_id INTEGER NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
            type_incident TEXT NOT NULL,
            description TEXT NOT NULL,
            horodatage DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            statut TEXT NOT NULL DEFAULT 'ouvert' CHECK(statut IN ('ouvert','resolu')),
            resolution TEXT,
            resolu_par INTEGER REFERENCES utilisateurs(id),
            resolu_le DATETIME
        );
        CREATE INDEX IF NOT EXISTS idx_incidents_mission ON incidents(mission_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 9. Table Mesures (Module 4 - SQ12, SQ14, SQ16)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS mesures (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            version_schema TEXT NOT NULL,
            type_evenement TEXT NOT NULL DEFAULT 'mesure_humidite',
            robot_id INTEGER NOT NULL REFERENCES robots(id),
            boot_id TEXT NOT NULL,
            numero_sequence INTEGER NOT NULL,
            mission_id INTEGER NOT NULL REFERENCES missions(id),
            etape_id INTEGER REFERENCES etape_missions(id),
            zone_id INTEGER NOT NULL REFERENCES zones(id),
            capteur_id TEXT NOT NULL,
            valeur_brute REAL NOT NULL,
            indice_relatif REAL NOT NULL,
            statut TEXT NOT NULL CHECK(statut IN ('valide', 'invalide')),
            horodatage DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(robot_id, boot_id, numero_sequence)
        );
        CREATE INDEX IF NOT EXISTS idx_mesures_triptyque ON mesures(robot_id, boot_id, numero_sequence);
        CREATE INDEX IF NOT EXISTS idx_mesures_mission ON mesures(mission_id);
        CREATE INDEX IF NOT EXISTS idx_mesures_zone ON mesures(zone_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 10. Table Seuils (Module 5 - SQ02, SQ03, SQ09, SQ13)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS seuils (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            zone_id INTEGER NOT NULL UNIQUE REFERENCES zones(id) ON DELETE CASCADE,
            valeur_basse REAL NOT NULL CHECK(valeur_basse >= 0.0 AND valeur_basse < valeur_haute),
            valeur_haute REAL NOT NULL CHECK(valeur_haute <= 100.0 AND valeur_haute > valeur_basse),
            mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_seuils_zone ON seuils(zone_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 11. Table Historique des Seuils (Module 5)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS historique_seuils (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            zone_id INTEGER NOT NULL REFERENCES zones(id) ON DELETE CASCADE,
            utilisateur_id INTEGER NOT NULL REFERENCES utilisateurs(id),
            ancienne_valeur_basse REAL NOT NULL,
            ancienne_valeur_haute REAL NOT NULL,
            nouvelle_valeur_basse REAL NOT NULL,
            nouvelle_valeur_haute REAL NOT NULL,
            date_modification DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        CREATE INDEX IF NOT EXISTS idx_hist_seuils_zone ON historique_seuils(zone_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 12. Table Recommandations d'Arrosage (Module 5)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS recommandations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            mesure_id INTEGER NOT NULL REFERENCES mesures(id) ON DELETE CASCADE,
            zone_id INTEGER NOT NULL REFERENCES zones(id) ON DELETE CASCADE,
            date_heure DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            statut_action TEXT NOT NULL,
            decision TEXT NOT NULL DEFAULT 'en_attente' CHECK(decision IN ('en_attente','validee','rejetee')),
            decide_par INTEGER REFERENCES utilisateurs(id),
            decide_le DATETIME,
            commentaire TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_recom_mesure ON recommandations(mesure_id);
        CREATE INDEX IF NOT EXISTS idx_recom_zone ON recommandations(zone_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 13. Table Arrosages Manuels (Module 5)
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS arrosages_manuels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            zone_id INTEGER NOT NULL REFERENCES zones(id) ON DELETE CASCADE,
            utilisateur_id INTEGER NOT NULL REFERENCES utilisateurs(id),
            duree_minutes INTEGER NOT NULL CHECK(duree_minutes > 0),
            date_heure DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
            statut TEXT NOT NULL DEFAULT 'enregistree' CHECK(statut IN ('enregistree','annulee')),
            motif_annulation TEXT,
            annule_par INTEGER REFERENCES utilisateurs(id),
            annule_le DATETIME
        );
        CREATE INDEX IF NOT EXISTS idx_arrosage_zone ON arrosages_manuels(zone_id);
        CREATE INDEX IF NOT EXISTS idx_arrosage_user ON arrosages_manuels(utilisateur_id);
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // 14. Table Demandes de compte (Module 1 - SQ01) : une demande publique ne crée aucun
    // compte ; seul un administrateur, en l'approuvant, crée un compte `gestionnaire`.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS demandes_compte (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            identifiant_connexion TEXT NOT NULL UNIQUE,
            mot_de_passe_hash TEXT NOT NULL,
            motif TEXT,
            statut TEXT NOT NULL DEFAULT 'en_attente' CHECK(statut IN ('en_attente','approuvee','rejetee')),
            motif_rejet TEXT,
            traite_par INTEGER REFERENCES utilisateurs(id),
            traite_le DATETIME,
            utilisateur_id INTEGER REFERENCES utilisateurs(id),
            cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        "#,
    )
    .execute(&pool)
    .await
    .map_err(AppError::DatabaseError)?;

    // Migrations de colonnes pour les bases existantes (phase 2)
    migrate_schema(&pool).await?;

    // Vues de compatibilité avec le schéma de référence du cahier des charges (robo.db)
    create_robo_db_compat_views(&pool).await?;

    // Amorçages initiaux (Admin, Robots & Capteurs)
    seed_admin_if_empty(&pool).await?;
    seed_robots_if_empty(&pool).await?;
    seed_capteurs_if_empty(&pool).await?;

    Ok(pool)
}

/// Colonnes ajoutées en phase 2 : (table, colonne, définition SQL pour `ALTER TABLE ADD COLUMN`).
const PHASE2_COLUMNS: &[(&str, &str, &str)] = &[
    (
        "recommandations",
        "decision",
        "TEXT NOT NULL DEFAULT 'en_attente' CHECK(decision IN ('en_attente','validee','rejetee'))",
    ),
    (
        "recommandations",
        "decide_par",
        "INTEGER REFERENCES utilisateurs(id)",
    ),
    ("recommandations", "decide_le", "DATETIME"),
    ("recommandations", "commentaire", "TEXT"),
    (
        "incidents",
        "statut",
        "TEXT NOT NULL DEFAULT 'ouvert' CHECK(statut IN ('ouvert','resolu'))",
    ),
    ("incidents", "resolution", "TEXT"),
    (
        "incidents",
        "resolu_par",
        "INTEGER REFERENCES utilisateurs(id)",
    ),
    ("incidents", "resolu_le", "DATETIME"),
    ("utilisateurs", "actif", "INTEGER NOT NULL DEFAULT 1"),
    (
        "arrosages_manuels",
        "statut",
        "TEXT NOT NULL DEFAULT 'enregistree' CHECK(statut IN ('enregistree','annulee'))",
    ),
    ("arrosages_manuels", "motif_annulation", "TEXT"),
    (
        "arrosages_manuels",
        "annule_par",
        "INTEGER REFERENCES utilisateurs(id)",
    ),
    ("arrosages_manuels", "annule_le", "DATETIME"),
];

/// Colonnes ajoutées en phase 5 : capteurs détaillés et rattachement d'une mesure à son
/// capteur d'inventaire (voir `orchestration/schema-prise-de-mesure.md`). Toutes nullables et
/// sans valeur par défaut, comme l'exige `ALTER TABLE ADD COLUMN` pour une clé étrangère.
const PHASE5_COLUMNS: &[(&str, &str, &str)] = &[
    ("capteurs", "libelle", "TEXT"),
    ("capteurs", "modele", "TEXT"),
    ("capteurs", "fabricant", "TEXT"),
    ("capteurs", "numero_serie", "TEXT"),
    ("capteurs", "unite_mesure", "TEXT"),
    ("capteurs", "plage_min", "REAL"),
    ("capteurs", "plage_max", "REAL"),
    ("capteurs", "precision_mesure", "REAL"),
    ("capteurs", "date_installation", "TEXT"),
    ("capteurs", "date_dernier_etalonnage", "TEXT"),
    ("capteurs", "zone_id", "INTEGER REFERENCES zones(id)"),
    ("capteurs", "remarques", "TEXT"),
    ("capteurs", "mis_a_jour_le", "DATETIME"),
    ("mesures", "capteur_ref", "INTEGER REFERENCES capteurs(id)"),
];

/// Ajoute, de façon idempotente, les colonnes des phases 2 et 5 aux bases créées avant
/// celles-ci (`CREATE TABLE IF NOT EXISTS` n'ajoute jamais de colonne à une table existante),
/// puis rattache les mesures encore non rattachées à leur capteur d'inventaire.
async fn migrate_schema(pool: &DbPool) -> Result<(), AppError> {
    for (table, colonne, definition) in PHASE2_COLUMNS.iter().chain(PHASE5_COLUMNS) {
        // `table` provient de la constante ci-dessus : aucune donnée externe n'est interpolée.
        let existantes: Vec<(String,)> =
            sqlx::query_as(&format!("SELECT name FROM pragma_table_info('{table}')"))
                .fetch_all(pool)
                .await
                .map_err(AppError::DatabaseError)?;

        if existantes.iter().any(|(nom,)| nom == colonne) {
            continue;
        }

        sqlx::query(&format!(
            "ALTER TABLE {table} ADD COLUMN {colonne} {definition}"
        ))
        .execute(pool)
        .await
        .map_err(AppError::DatabaseError)?;

        tracing::info!(
            table = *table,
            colonne = *colonne,
            "Migration : colonne ajoutée."
        );
    }

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mesures_capteur_ref ON mesures(capteur_ref)")
        .execute(pool)
        .await
        .map_err(AppError::DatabaseError)?;

    // Rattrapage idempotent : seules les mesures encore non rattachées dont le texte reçu
    // correspond exactement au code d'un capteur sont mises à jour.
    let rattachees = sqlx::query(
        r#"
        UPDATE mesures
        SET capteur_ref = (SELECT c.id FROM capteurs c WHERE c.code = TRIM(mesures.capteur_id))
        WHERE capteur_ref IS NULL
          AND EXISTS (SELECT 1 FROM capteurs c WHERE c.code = TRIM(mesures.capteur_id))
        "#,
    )
    .execute(pool)
    .await
    .map_err(AppError::DatabaseError)?
    .rows_affected();

    if rattachees > 0 {
        tracing::info!(
            mesures = rattachees,
            "Migration : mesures rattachées à leur capteur d'inventaire."
        );
    }

    Ok(())
}

/// Vues SQL en lecture seule faisant correspondre le schéma opérationnel du backend
/// (tables en minuscules, clés entières auto-incrémentées) au Modèle Conceptuel de
/// Données de référence du cahier des charges tel qu'observé dans `robo.db` (tables
/// en MAJUSCULES, clés métier textuelles). Objectif : permettre à quiconque interroge
/// la base avec les noms de table/colonne du MCD de référence d'obtenir les données
/// réelles de l'application, sans dupliquer ni modifier la logique métier déjà
/// validée par les 29 tests d'intégration (voir `rapport-conciliation-db-backend.md`
/// pour le détail de la correspondance et de ses limites).
async fn create_robo_db_compat_views(pool: &DbPool) -> Result<(), AppError> {
    sqlx::query(
        r#"
        CREATE VIEW IF NOT EXISTS PARCELLE AS
        SELECT 'P' || printf('%02d', id) AS codeParcelle, nom AS nomParcelle,
               localisation, NULL AS superficie
        FROM parcelles;

        CREATE VIEW IF NOT EXISTS CULTURE AS
        SELECT 'C' || printf('%02d', id) AS codeCulture, nom AS libelleCulture
        FROM cultures;

        CREATE VIEW IF NOT EXISTS ZONE AS
        SELECT 'Z' || printf('%02d', z.id) AS codeZone, z.nom AS nomZone,
               'ARUCO-' || printf('%02d', z.id) AS idMarqueurArUco,
               z.localisation AS emplacement,
               'P' || printf('%02d', z.parcelle_id) AS codeParcelle
        FROM zones z;

        CREATE VIEW IF NOT EXISTS CULTIVER AS
        SELECT 'Z' || printf('%02d', z.id) AS codeZone,
               'C' || printf('%02d', z.culture_id) AS codeCulture,
               date(z.cree_le) AS dateDebut, NULL AS dateFin
        FROM zones z;

        CREATE VIEW IF NOT EXISTS ROBOT AS
        SELECT 'R' || printf('%02d', id) AS codeRobot, nom AS nomRobot,
               '0.0.0.0' AS adresseIP, NULL AS versionFirmware,
               CASE WHEN actif THEN 'Actif' ELSE 'Inactif' END AS statutRobot
        FROM robots;

        CREATE VIEW IF NOT EXISTS CAPTEUR AS
        SELECT code AS codeCapteur,
               CASE WHEN type_capteur LIKE '%umidit%' THEN 'humidite' ELSE 'distance' END AS typeCapteur,
               code AS reference,
               'R' || printf('%02d', robot_id) AS codeRobot
        FROM capteurs;

        CREATE VIEW IF NOT EXISTS UTILISATEUR AS
        SELECT 'U' || printf('%02d', id) AS codeUtilisateur, nom AS nomUtilisateur, role AS roleUtilisateur
        FROM utilisateurs;

        CREATE VIEW IF NOT EXISTS MISSION AS
        SELECT 'M' || printf('%03d', id) AS codeMission, 1 AS revision,
               CASE etat
                   WHEN 'planifiée' THEN 'Planifiee'
                   WHEN 'en_cours' THEN 'En cours'
                   WHEN 'terminée' THEN 'Terminee'
                   WHEN 'interrompue' THEN 'Interrompue'
               END AS statutMission,
               CASE WHEN etat IN ('terminée', 'interrompue') THEN 1 ELSE 0 END AS confirmation,
               date_creation AS dateCreation,
               date_creation AS dateDebut,
               CASE WHEN etat IN ('terminée', 'interrompue') THEN mis_a_jour_le ELSE NULL END AS dateFin,
               'U' || printf('%02d', utilisateur_id) AS codeUtilisateur,
               'R' || printf('%02d', robot_id) AS codeRobot
        FROM missions;

        CREATE VIEW IF NOT EXISTS ETAPE AS
        SELECT 'E' || printf('%03d', id) AS codeEtape, ordre AS ordreEtape,
               CASE statut
                   WHEN 'validee' THEN 'Effectuee'
                   WHEN 'echouee' THEN 'Ignoree'
                   WHEN 'interrompue' THEN 'Ignoree'
                   ELSE 'Prevue'
               END AS statutEtape,
               'M' || printf('%03d', mission_id) AS codeMission,
               'Z' || printf('%02d', zone_id) AS codeZone
        FROM etape_missions;

        CREATE VIEW IF NOT EXISTS SEUIL AS
        SELECT 'S' || printf('%02d', id) AS codeSeuil, valeur_basse AS seuilMin, valeur_haute AS seuilMax,
               mis_a_jour_le AS dateEffet, 'Z' || printf('%02d', zone_id) AS codeZone
        FROM seuils;

        CREATE VIEW IF NOT EXISTS MESURE AS
        SELECT 'ME' || printf('%04d', id) AS codeMesure,
               'EV-' || printf('%06d', id) AS eventId,
               boot_id AS bootId, numero_sequence AS sequence,
               horodatage AS dateCollecte, cree_le AS dateReception, 'fiable' AS qualiteHorloge,
               CAST(valeur_brute AS INTEGER) AS valeurBrute, indice_relatif AS indiceHumidite,
               CASE statut WHEN 'valide' THEN 'valide' ELSE 'capteur_defaillant' END AS qualite,
               'E' || printf('%03d', etape_id) AS codeEtape,
               capteur_id AS codeCapteur, NULL AS codeEtalonnage
        FROM mesures;

        DROP VIEW IF EXISTS RECOMMANDATION;
        CREATE VIEW RECOMMANDATION AS
        SELECT 'RC' || printf('%03d', id) AS codeRecommandation,
               CASE
                   WHEN statut_action = 'mesure_invalide' THEN 'invalide'
                   WHEN statut_action LIKE 'arrosage%' THEN 'insuffisante'
                   ELSE 'suffisante'
               END AS resultat,
               statut_action AS libelleAvis,
               date_heure AS dateReco,
               'ME' || printf('%04d', mesure_id) AS codeMesure,
               NULL AS codeSeuil
        FROM recommandations;

        DROP VIEW IF EXISTS INTERVENTION;
        CREATE VIEW INTERVENTION AS
        SELECT 'IN' || printf('%03d', id) AS codeIntervention, date_heure AS dateIntervention,
               duree_minutes AS dureeReelle, 'manuelle' AS origine, NULL AS volumeEau,
               'U' || printf('%02d', utilisateur_id) AS auteur,
               'Z' || printf('%02d', zone_id) AS codeZone, NULL AS codeRecommandation
        FROM arrosages_manuels
        WHERE statut != 'annulee';

        DROP VIEW IF EXISTS INCIDENT;
        CREATE VIEW INCIDENT AS
        SELECT 'IC' || printf('%03d', id) AS codeIncident, type_incident AS typeIncident,
               'moyenne' AS graviteIncident, horodatage AS dateIncident, description, resolution,
               'M' || printf('%03d', mission_id) AS codeMission, NULL AS codeZone, NULL AS codeRobot
        FROM incidents;
        "#,
    )
    .execute(pool)
    .await
    .map_err(AppError::DatabaseError)?;

    Ok(())
}

async fn seed_admin_if_empty(pool: &DbPool) -> Result<(), AppError> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM utilisateurs")
        .fetch_one(pool)
        .await
        .map_err(AppError::DatabaseError)?;

    if count.0 == 0 {
        let default_admin_id = "admin";
        // En production, définir ADMIN_INITIAL_PASSWORD pour ne pas exposer le mot de passe par défaut.
        let default_admin_pass = std::env::var("ADMIN_INITIAL_PASSWORD")
            .unwrap_or_else(|_| "AdminPassword123!".to_string());
        let default_admin_nom = "Administrateur Système";
        let hashed = hash_password(&default_admin_pass)?;

        sqlx::query(
            r#"
            INSERT INTO utilisateurs (nom, identifiant_connexion, mot_de_passe_hash, role)
            VALUES (?, ?, ?, ?)
            "#,
        )
        .bind(default_admin_nom)
        .bind(default_admin_id)
        .bind(&hashed)
        .bind(Role::ADMINISTRATEUR)
        .execute(pool)
        .await
        .map_err(AppError::DatabaseError)?;

        tracing::info!(
            identifiant = default_admin_id,
            "Compte administrateur par défaut initialisé avec succès."
        );
    }

    Ok(())
}

async fn seed_robots_if_empty(pool: &DbPool) -> Result<(), AppError> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM robots")
        .fetch_one(pool)
        .await
        .map_err(AppError::DatabaseError)?;

    if count.0 == 0 {
        sqlx::query(
            r#"
            INSERT INTO robots (id, nom, code_serie, actif)
            VALUES 
                (1, 'RoboAgri-01', 'ROBO-ESP32-K1N-001', 1),
                (2, 'RoboAgri-02', 'ROBO-ESP32-K1N-002', 1)
            "#,
        )
        .execute(pool)
        .await
        .map_err(AppError::DatabaseError)?;

        tracing::info!("Robots d'exploitation par défaut initialisés (RoboAgri-01, RoboAgri-02).");
    }

    Ok(())
}

async fn seed_capteurs_if_empty(pool: &DbPool) -> Result<(), AppError> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM capteurs")
        .fetch_one(pool)
        .await
        .map_err(AppError::DatabaseError)?;

    if count.0 == 0 {
        sqlx::query(
            r#"
            INSERT INTO capteurs (id, code, type_capteur, robot_id, statut, dernier_signal)
            VALUES 
                (1, 'CAP-001', 'Humidité du sol', 1, 'Connecté', 'Actif'),
                (2, 'CAP-002', 'Distance / obstacle', 1, 'Connecté', 'Actif')
            "#,
        )
        .execute(pool)
        .await
        .map_err(AppError::DatabaseError)?;

        tracing::info!("Capteurs d'inventaire par défaut initialisés (CAP-001, CAP-002).");
    }

    Ok(())
}
