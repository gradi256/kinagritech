# Rapport Technique : Module de Gestion Agricole (Parcelles, Zones & Cultures - SQ06 / CO02)

**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception, l'architecture logicielle et les mécanismes d'intégrité relationnelle du **Module de Gestion Agricole** du projet **RoboAgri-Kin**, basé sur la séquence métier **SQ06** et le composant architectural **CO02**.

Ce module constitue le référentiel spatial et agronomique central de la plateforme. Il permet :
1. De modéliser la structure physique des terrains de culture expérimentaux (Parcelles).
2. De cataloguer les types de cultures végétales pratiquées (Cultures de référence pour les seuils hydriques).
3. De découper chaque parcelle en sections de surveillance (Zones), en garantissant un rattachement valide et un ordre de parcours rigoureux (`ordreParcours`) indispensable au guidage séquentiel du robot ESP32.
4. De sécuriser les opérations d'administration agricole en accordant l'accès aux utilisateurs authentifiés (Gestionnaires et Administrateurs).

---

## 2. Modèle Relationnel et Architecture des Données

### 2.1. Hiérarchie et Schéma Relationnel SQLite
La structure repose sur une relation hiérarchique stricte avec clés étrangères actives (`PRAGMA foreign_keys = ON;`) :

```mermaid
erDiagram
    PARCELLES ||--o{ ZONES : "contient (1:N)"
    CULTURES ||--o{ ZONES : "associee_a (1:N)"

    PARCELLES {
        int id PK
        string nom
        string localisation
        datetime cree_le
        datetime mis_a_jour_le
    }

    CULTURES {
        int id PK
        string nom UK
        datetime cree_le
    }

    ZONES {
        int id PK
        string nom
        string localisation
        int ordre_parcours
        int parcelle_id FK
        int culture_id FK
        datetime cree_le
        datetime mis_a_jour_le
    }
```

### 2.2. Définition SQL des Tables
```sql
-- Table Parcelles
CREATE TABLE IF NOT EXISTS parcelles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL,
    localisation TEXT NOT NULL,
    cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Table Cultures
CREATE TABLE IF NOT EXISTS cultures (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL UNIQUE,
    cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Table Zones avec contraintes d'intégrité et unicité de parcours par parcelle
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
```

---

## 3. Validateurs de Rattachement et Règles Métier

### 3.1. Contrôle Stricte de Rattachement (Prévention des Références Orphelines)
Conformément aux exigences de la séquence SQ06, toute création ou mise à jour de zone valide explicitement la présence des entités parentes :
1. **Vérification de la Parcelle parente** : Une requête asynchrone SQL vérifie l'existence effective de `parcelle_id`. En cas d'inexistence, le serveur renvoie immédiatement une erreur explicite `400 Bad Request` :
   > *"Rattachement impossible : La parcelle parente avec l'ID {id} n'existe pas."*
2. **Vérification de la Culture associée** : De la même manière, l'existence de `culture_id` est vérifiée. En cas d'absence, le serveur renvoie :
   > *"Rattachement impossible : La culture spécifiée avec l'ID {id} n'existe pas."*

### 3.2. Gestion et Intégrité de l'Ordre de Parcours (`ordreParcours`)
Le robot agricole autonome parcourt les zones d'une parcelle selon un circuit ordonné :
- **Borne inférieure** : L'ordre de parcours doit être un entier strictement positif (`ordre_parcours >= 1`).
- **Unicité au sein de la parcelle** : Deux zones d'une même parcelle ne peuvent pas partager le même `ordre_parcours`.
  - Lors de la création ou modification, une requête préventive vérifie les doublons pour la parcelle ciblée. En cas de conflit, un code HTTP `409 Conflict` est émis.
  - La contrainte SQL composite `UNIQUE(parcelle_id, ordre_parcours)` constitue le second filet de sécurité matériel au niveau de la base de données.
- **Indépendance inter-parcelles** : Deux parcelles distinctes peuvent légitimement comporter une zone avec `ordre_parcours = 1`.

---

## 4. Endpoints API Axum Développés

| Méthode | Route | Rôle Requis | Description |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/parcelles` | Authentifié (Admin / Gest.) | Créer une parcelle expérimentale |
| `GET` | `/api/parcelles` | Authentifié (Admin / Gest.) | Lister toutes les parcelles |
| `GET` | `/api/parcelles/:id` | Authentifié (Admin / Gest.) | Consulter le détail d'une parcelle |
| `PUT` | `/api/parcelles/:id` | Authentifié (Admin / Gest.) | Modifier le nom ou la localisation d'une parcelle |
| `POST` | `/api/cultures` | Authentifié (Admin / Gest.) | Créer un type de culture |
| `GET` | `/api/cultures` | Authentifié (Admin / Gest.) | Lister les types de cultures |
| `GET` | `/api/cultures/:id` | Authentifié (Admin / Gest.) | Consulter une culture |
| `PUT` | `/api/cultures/:id` | Authentifié (Admin / Gest.) | Modifier une culture |
| `POST` | `/api/zones` | Authentifié (Admin / Gest.) | Créer une zone avec validateurs de rattachement |
| `GET` | `/api/zones` | Authentifié (Admin / Gest.) | Lister les zones triées (avec filtre `?parcelle_id=`) |
| `GET` | `/api/zones/:id` | Authentifié (Admin / Gest.) | Consulter une zone détaillée (avec noms de parcelle et culture) |
| `PUT` | `/api/zones/:id` | Authentifié (Admin / Gest.) | Modifier une zone avec revérification des contraintes |

### 4.1. Restitution Enrichie (`ZoneDetailDto`)
Lors des requêtes `GET /api/zones` et `GET /api/zones/:id`, les jointures SQL (`JOIN parcelles`, `JOIN cultures`) enrichissent l'objet JSON avec les libellés `parcelleNom` et `cultureNom`, simplifiant l'affichage dans les dashboards web et la configuration des missions du robot.

---

## 5. Sécurité et Contrôle d'Accès

- **Extracteur `AuthenticatedUser`** : Toutes les routes de gestion agricole sont protégées par l'extracteur `AuthenticatedUser`, qui décode et valide le jeton JWT.
- **Autorisation multi-rôles** : Contrairement au Module 1 (réservé aux seuls administrateurs), les **Gestionnaires** et les **Administrateurs** disposent des droits pour gérer les parcelles, cultures et zones sur le terrain.
- **Rejet systématique des requêtes anonymes** : Tout appel dépourvu d'un jeton Bearer valide est rejeté immédiatement avec un code HTTP `401 Unauthorized`.

---

## 6. Validation et Tests d'Intégration

Une suite complète de tests d'intégration automatisés a été implémentée dans [`tests/agriculture_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/agriculture_tests.rs) :

1. **`test_acces_non_authentifie_rejete`** : Validation du blocage `401 Unauthorized` pour toute requête sans token.
2. **`test_gestionnaire_et_admin_ont_acces_aux_parcelles`** : Validation que les deux rôles autorisés (Admin et Gestionnaire) peuvent administrer les parcelles.
3. **`test_crud_cultures_et_unicite`** : Validation de la création de cultures et du rejet `409 Conflict` en cas de doublon insensible à la casse.
4. **`test_validateurs_rattachement_parcelle_et_culture`** :
   - Rejet `400 Bad Request` si la parcelle parente n'existe pas.
   - Rejet `400 Bad Request` si la culture parente n'existe pas.
   - Création réussie `201 Created` lorsque les deux entités parentes existent.
5. **`test_gestion_et_unicite_ordre_de_parcours`** :
   - Rejet `400 Bad Request` si `ordreParcours <= 0`.
   - Rejet `409 Conflict` si deux zones d'une même parcelle reçoivent le même ordre de parcours.
   - Acceptation du même ordre sur deux parcelles distinctes.
   - Validation du tri naturel par ordre de parcours croissant (`ORDER BY ordre_parcours ASC`).

**Bilan d'exécution :**
```text
running 5 tests
test test_gestionnaire_et_admin_ont_acces_aux_parcelles ... ok
test test_gestion_et_unicite_ordre_de_parcours ... ok
test test_crud_cultures_et_unicite ... ok
test test_acces_non_authentifie_rejete ... ok
test test_validateurs_rattachement_parcelle_et_culture ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.71s
```

---

## 7. Conclusion
Le module de gestion agricole (Parcelles, Zones, Cultures) est pleinement opérationnel. Il garantit la cohérence spatiale et relationnelle requise pour les modules ultérieurs de planification de missions (Module 3) et de collecte des mesures (Module 4).
