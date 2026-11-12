# RoboAgri-Kin Backend (`kin_agri_tech`)

Backend Rust asynchrone haute performance pour le projet **RoboAgri-Kin**, développé avec **Axum**, **Tokio**, **SQLx (SQLite)** et **Argon2id**.

---

## Architecture Complète des Modules Développés

### Module 1 : Authentification et Gestion des Comptes (SQ01)
- Authentification sécurisée par jetons signés JWT (RFC 7519) (`POST /api/auth/login`).
- Hachage cryptographique des mots de passe avec **Argon2id** (sel aléatoire fort, protection contre attaques GPU/ASIC).
- Contrôle d'accès basé sur les rôles (RBAC) via extracteurs typés Axum (`AdminUser` vs `AuthenticatedUser`).
- CRUD complet des comptes utilisateurs (`POST /api/utilisateurs`, `GET /api/utilisateurs`, `PUT /api/utilisateurs/:id`) strictement restreint au rôle `administrateur`.
- Garantie absolue d'unicité sur `identifiantConnexion` (au niveau applicatif et index SQL).
- Initialisation automatique (*seed*) d'un compte administrateur initial si la base de données est vierge (`admin` / `AdminPassword123!`).

### Module 2 : Gestion Agricole - Parcelles, Zones et Cultures (SQ06 & CO02)
- Gestion des parcelles expérimentales (`POST`, `GET`, `PUT /api/parcelles`).
- Gestion des types de cultures de référence (`POST`, `GET`, `PUT /api/cultures`).
- Gestion des zones agricoles (`POST`, `GET`, `PUT /api/zones`).
- **Validateurs de rattachement stricts** : vérification préalable de l'existence de la parcelle parente et de la culture associée avant création/modification de zone.
- **Gestion de l'ordre de parcours** : contrôle strict (`ordreParcours >= 1`), unicité par parcelle (`UNIQUE(parcelle_id, ordre_parcours)`), et tri automatique pour les trajectoires du robot ESP32.
- Restitution enrichie (`ZoneDetailDto`) avec jointures SQL (`parcelleNom`, `cultureNom`).
- Accès restreint aux utilisateurs authentifiés (Gestionnaires et Administrateurs).

### Module 3 : Planification et Suivi des Missions (SQ05, SQ07, SQ10 & CO02)
- Création et planification des missions (`POST /api/missions`) avec :
  - Vérification de la disponibilité du robot (interdiction de missions concurrentes).
  - Validation de la règle métier SQ05 : **au moins 3 zones valides requises** dans le parcours.
  - Transaction atomique pour l'insertion de la mission et de ses étapes ordonnées.
- Consultation de l'historique et des états d'avancement (`GET /api/missions`, `GET /api/missions/:id`).
- Interface ESP32 pour le robot (`GET /api/robot/mission`) avec transition automatique à `en_cours`.
- Suivi en temps réel et signalement d'incidents via heartbeat (`POST /api/robot/heartbeat`).
- **Gestion stricte des incidents (SQ10)** : enregistrement d'incidents (obstacles, rupture réseau > 3s), passage en `interrompue`, et interdiction absolue de reprise ou rejeu sans intervention explicite.

### Module 4 : Collecte des Mesures et Contrat ESP32 (SQ12, SQ14, SQ16 & CO02)
- Réception de la télémétrie robot (`POST /api/robot/events`).
- **Sécurité et en-tête dédié** : validation obligatoire de la clé secrète partagée via `X-Robot-Key`.
- **Gestion anti-doublon idempotente (SQ14)** : triptyque `(robot_id, boot_id, numero_sequence)` garantissant qu'une retransmission Wi-Fi renvoie le même acquittement sans réécriture, tandis qu'une donnée divergente déclenche un rejet `409 Conflict`.
- **Validation qualité & métrologie (SQ16)** : vérification du domaine physique (0.0 à 100.0 %) et détection des capteurs défectueux.
- **Transactions atomiques SQLx** : enregistrement conjoint de la mesure et de l'incident technique dans une unique transaction ACID.
- Consultation de l'historique des mesures (`GET /api/mesures`, `GET /api/mesures/{id}`).

### Module 5 : Irrigation et Décision (SQ02, SQ03, SQ09, SQ13 & CO02)
- **Moteur de décision à 3 cas** :
  - `< seuil_bas` (ex: < 30%) : Insuffisante $\rightarrow$ recommandation d'arrosage automatique.
  - `seuil_bas <= indice <= seuil_haut` (ex: 30% - 70%) : Optimale $\rightarrow$ aucune intervention.
  - `> seuil_haut` (ex: > 70%) : Suffisante $\rightarrow$ arrosage non nécessaire.
- **Sécurité préventive impérative** : interdiction absolue de recommander un arrosage si la mesure est invalide ou la sonde défaillante.
- **Gestion des seuils avec audit historique** (`POST`, `PUT /api/seuils`, `GET /api/journal/seuils`) réservée aux Administrateurs.
- **Consignation des arrosages physiques manuels** (`POST`, `GET /api/arrosages-manuels`).
- Consultation des recommandations d'arrosage (`GET /api/recommandations`).

### Module 6 : Supervision, Tableaux de Bord et Rapports (SQ04, SQ08 & CO02)
- **Synthèse globale consolidée** (`GET /api/rapports/synthese`) : agrégation SQL scalaire haute performance en une passe unique.
- **Séries chronologiques pour graphiques** (`GET /api/rapports/historique-mesures`) : données temporelles ascendantes pour visualisations Chart.js.
- **Journal unifié des incidents** (`GET /api/rapports/incidents`).
- **Moteur d'exportation universel** (`GET /api/rapports/export`) : formats JSON et CSV téléchargeables.

---

## Démarrage rapide

### 1. Prérequis
- Rust 1.80+ (avec Cargo).

### 2. Exécution des tests automatisés
Pour lancer la suite complète de 28 tests d'intégration :
```bash
cargo test
```

### 3. Lancement du serveur
```bash
cargo run
```
Le serveur démarre par défaut sur `http://0.0.0.0:8080`.

---

## Configuration par Variables d'Environnement

| Variable | Description | Valeur par défaut |
| :--- | :--- | :--- |
| `DATABASE_URL` | URL de connexion SQLite | `sqlite://kin_agri_tech.db?mode=rwc` |
| `JWT_SECRET` | Clé secrète de signature HMAC des jetons JWT | Clé de développement |
| `JWT_EXPIRATION_HOURS` | Durée de validité des jetons JWT (heures) | `24` |
| `ROBOT_SECRET_KEY` / `ROBOT_KEY` | Clé secrète d'authentification du robot ESP32 | `roboagri_esp32_secret_key_k1n_2026` |
| `SERVER_HOST` | Hôte d'écoute du serveur | `0.0.0.0` |
| `PORT` / `SERVER_PORT` | Port d'écoute HTTP | `8080` |

---

## Documentation Technique & Manifeste
- **Module 1 (Auth & Comptes)** : [rapport-technique-auth.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-auth.md)
- **Module 2 (Gestion Agricole)** : [rapport-technique-gestion-agricole.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-gestion-agricole.md)
- **Module 3 (Planification & Suivi des Missions)** : [rapport-technique-missions.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-missions.md)
- **Module 4 (Collecte des Mesures & Contrat ESP32)** : [rapport-technique-collecte-mesures.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-collecte-mesures.md)
- **Module 5 (Irrigation & Décision)** : [rapport-technique-irrigation.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-irrigation.md)
- **Module 6 (Supervision & Rapports)** : [rapport-technique-supervision.md](file:///Users/pacifiquewangi/kin_agri_tech/rapport-technique-supervision.md)
- **Manifeste d'Implémentation (Append-only)** : [manifeste-implementation.md](file:///Users/pacifiquewangi/kin_agri_tech/manifeste-implementation.md)
