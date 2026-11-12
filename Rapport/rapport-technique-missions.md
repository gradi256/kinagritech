# Rapport Technique : Module de Planification et Suivi des Missions (SQ05, SQ07, SQ10 & CO02)

**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception technique, l'implémentation logicielle et les garanties de sécurité du **Module de Planification et Suivi des Missions** du projet **RoboAgri-Kin**, élaboré à partir des diagrammes de séquence **SQ05** (Créer une mission), **SQ07** (Suivre l'avancement) et **SQ10** (Gestion des incidents et interruptions), en accord avec le composant d'architecture **CO02**.

Ce module orchestre les activités opérationnelles du robot agricole autonome (ESP32) sur les parcelles de culture. Il a pour responsabilités :
1. De permettre au gestionnaire de planifier des missions d'inspection des sols en contrôlant la disponibilité du robot et la consistance du parcours (minimum 3 zones valides).
2. De transmettre le plan de parcours au firmware ESP32 sous forme d'étapes ordonnées.
3. D'assurer le suivi en temps réel du cycle de vie de la mission via des signaux de vie (*heartbeats*).
4. De journaliser immédiatement les incidents critiques de terrain (obstacles physiques, ruptures de liaison réseau) et de verrouiller la mission dans un état interrompu sans reprise arbitraire non autorisée.

---

## 2. Machine à États Finis (FSM) et Cycle de Vie des Missions

Le cycle de vie d'une mission respecte une machine à états stricte interdisant toute rétrogradation ou exécution concurrente :

```mermaid
stateDiagram-v2
    [*] --> planifiée : Création par le Gestionnaire (SQ05)\n[Robot dispo & >= 3 zones]
    planifiée --> en_cours : Récupération par l'ESP32 (GET /api/robot/mission)\nou 1er Heartbeat
    en_cours --> en_cours : Heartbeat régulier avec progression d'étape
    en_cours --> terminée : Toutes étapes validées (POST /api/robot/heartbeat)
    en_cours --> interrompue : Obstacle / Coupure réseau > 3s / Incident (SQ10)
    terminée --> [*] : Mission clôturée (Robot libéré)
    interrompue --> [*] : Résultat non confirmé (Robot libéré,\nreprise automatique interdite)
```

### 2.1. Règles d'Invariance des États
1. **État initial (`planifiée`)** : Attribué dès la création par le gestionnaire authentifié.
2. **Transition active (`en_cours`)** : Déclenchée automatiquement dès que le robot ESP32 effectue la requête de synchronisation `GET /api/robot/mission` ou émet son premier heartbeat de démarrage.
3. **État final nominal (`terminée`)** : Confirmé lorsque l'ESP32 a traversé l'ensemble des étapes planifiées avec succès.
4. **État d'interruption (`interrompue`)** : Déclenché immédiatement en cas de signalement d'incident (obstacle ou absence de connectivité prolongée).
5. **Règle SQ10 (Anti-Rejeu et Anti-Reprise non autorisée)** : Dès qu'une mission atteint l'état `terminée` ou `interrompue`, le backend rejette avec une erreur HTTP `409 Conflict` toute tentative ultérieure d'émission de heartbeat pour cette mission. Aucune modification non autorisée n'est tolérée sans création explicite d'une nouvelle mission par un gestionnaire.

---

## 3. Schéma Relationnel et Persistance SQLx

Le module intègre quatre tables relationnelles avec contraintes d'intégrité et clés étrangères actives :

```sql
-- Robots d'exploitation
CREATE TABLE IF NOT EXISTS robots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL UNIQUE,
    code_serie TEXT NOT NULL UNIQUE,
    actif BOOLEAN NOT NULL DEFAULT 1
);

-- Missions de surveillance
CREATE TABLE IF NOT EXISTS missions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    robot_id INTEGER NOT NULL REFERENCES robots(id),
    utilisateur_id INTEGER NOT NULL REFERENCES utilisateurs(id),
    etat TEXT NOT NULL CHECK(etat IN ('planifiée', 'en_cours', 'terminée', 'interrompue')),
    date_creation DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Étapes ordonnées composant chaque mission
CREATE TABLE IF NOT EXISTS etape_missions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mission_id INTEGER NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
    zone_id INTEGER NOT NULL REFERENCES zones(id) ON DELETE RESTRICT,
    ordre INTEGER NOT NULL CHECK(ordre >= 1),
    statut TEXT NOT NULL CHECK(statut IN ('en_attente', 'en_cours', 'validee', 'echouee', 'interrompue')),
    UNIQUE(mission_id, ordre)
);

-- Registre d'incidents opérationnels
CREATE TABLE IF NOT EXISTS incidents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mission_id INTEGER NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
    type_incident TEXT NOT NULL,
    description TEXT NOT NULL,
    horodatage DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);
```

---

## 4. Règles Métier et Contrôles de Sécurité

### 4.1. Vérification de la Disponibilité du Robot (Règle SQ05)
Un robot physique ne peut accomplir qu'une seule mission à la fois. Lors de la requête `POST /api/missions`, le backend exécute :
```sql
SELECT id, etat FROM missions 
WHERE robot_id = ? AND etat IN ('planifiée', 'en_cours');
```
Si un enregistrement actif existe, la requête est rejetée avec un code HTTP `409 Conflict` :
> *"Le robot RoboAgri-01 n'est pas disponible : il est déjà assigné à la mission #1 actuellement en état 'en_cours'."*

### 4.2. Condition de Parcours Minimal (Au moins 3 zones valides)
Conformément au cahier des charges :
- Si la liste de zones comporte moins de 3 éléments (`zones.len() < 3`), la requête est rejetée avec un code HTTP `400 Bad Request`.
- L'existence de chaque zone est validée dans la table `zones`.
- L'unicité de l'ordre de passage est validée (interdiction de deux étapes ayant le même numéro d'ordre au sein d'une même mission).

### 4.3. Protocole ESP32 / Backend (Séquences SQ07 & SQ10)
- **Récupération du plan (`GET /api/robot/mission?robot_id=X`)** : Le robot transmet son identifiant (via paramètre ou en-tête `X-Robot-Id`). Le backend extrait la mission active et renvoie les étapes avec le contexte enrichi (nom de la zone, de la parcelle, de la culture et localisation GPS/repères).
- **Heartbeat & Télémétrie (`POST /api/robot/heartbeat`)** : L'ESP32 signale sa progression ou ses difficultés. En cas de détection d'obstacle ou de coupure réseau, l'incident est consigné dans une transaction atomique, et la mission est verrouillée en `interrompue`.

---

## 5. Endpoints API Axum Développés

| Méthode | Route | Destinataire / Auth | Description |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/missions` | Gestionnaire (`AuthenticatedUser`) | Planifier une mission (vérif. dispo robot et >= 3 zones) |
| `GET` | `/api/missions` | Authentifié (`AuthenticatedUser`) | Lister les missions avec filtres (`?etat=`, `?robot_id=`) |
| `GET` | `/api/missions/:id` | Authentifié (`AuthenticatedUser`) | Consulter le détail d'une mission, ses étapes et ses incidents |
| `GET` | `/api/robot/mission` | Robot ESP32 | Permettre à l'ESP32 de récupérer sa mission active et ses étapes |
| `POST` | `/api/robot/heartbeat` | Robot ESP32 | Signaler l'état en temps réel, valider les étapes ou consigner un incident |

---

## 6. Validation et Tests d'Intégration

La suite de tests dans [`tests/mission_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/mission_tests.rs) valide 100% des critères :

1. **`test_regle_sq05_minimum_trois_zones`** : Rejet `400 Bad Request` sur tentative avec 2 zones.
2. **`test_disponibilite_du_robot_et_unicite_mission_active`** : Succès de la première mission (`planifiée`), rejet `409 Conflict` pour une deuxième mission concurrente sur le même robot, acceptation sur un robot disponible distinct.
3. **`test_recuperation_mission_robot_et_transition_en_cours`** : Extraction du plan par le robot ESP32 et passage automatique à l'état `en_cours`.
4. **`test_incident_de_parcours_obstacle_et_interruption`** : Signalement d'obstacle, insertion de l'incident, verrouillage en état `interrompue`, et validation du blocage strict des tentatives de rejeu (`409 Conflict`).
5. **`test_cycle_complet_mission_reussie`** : Progression complète étape par étape jusqu'à `terminée`, vérification du bilan final sans incident, et libération effective du robot pour de futures missions.

**Bilan d'exécution du projet :**
```text
tests/mission_tests.rs     : 5 passed, 0 failed
tests/agriculture_tests.rs : 5 passed, 0 failed
tests/auth_tests.rs        : 7 passed, 0 failed
Total                      : 17 passed, 0 failed (100% de réussite)
```

---

## 7. Conclusion
Le module de planification et suivi des missions est pleinement fonctionnel, conforme aux séquences SQ05, SQ07 et SQ10. Il établit la passerelle logicielle sécurisée nécessaire entre les opérateurs humains et les robots ESP32 sur le terrain avant la mise en œuvre de la collecte des mesures (Module 4).
