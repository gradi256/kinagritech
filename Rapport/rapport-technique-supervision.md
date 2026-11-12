# Rapport Technique : Module de Supervision, Tableaux de Bord et Rapports (SQ04, SQ08 & CO02)

**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception technique, l'architecture logicielle et les mécanismes d'agrégation de données du **Module de Supervision, Tableaux de Bord et Rapports** du projet **RoboAgri-Kin**, basé sur les diagrammes de séquence **SQ04** (Consulter l'état de l'humidité et les graphiques), **SQ08** (Consulter le journal des incidents et rapports) et l'architecture **CO02**.

Ce module constitue l'interface de restitution analytique du système. Il consolide les données disparates collectées par l'ensemble des modules opérationnels (Missions, Mesures, Irrigation, Seuils, Incidents), exécute des requêtes d'agrégation SQL optimisées et fournit au frontend (application web avec visualisations Chart.js) des structures de données directement exploitables ainsi qu'un moteur d'exportation multi-format (JSON et CSV).

---

## 2. Requêtes d'Agrégation SQL Multi-Tables Haute Performance

### 2.1. Synthèse Globale Consolidée en Requête Unique (`fetch_synthese`)
Afin de minimiser le nombre d'allers-retours vers la base SQLite et de garantir un temps de réponse instantané lors du chargement du tableau de bord principal, le backend agrège l'ensemble des indicateurs clés (KPI) en une **seule requête scalaire unifiée** :

```sql
SELECT 
    (SELECT COUNT(*) FROM missions) AS total_missions,
    (SELECT COUNT(*) FROM missions WHERE etat = 'terminée') AS missions_reussies,
    (SELECT COUNT(*) FROM mesures) AS total_mesures,
    (SELECT COUNT(*) FROM incidents) AS incidents_signales,
    (SELECT COUNT(*) FROM parcelles) AS total_parcelles,
    (SELECT COUNT(*) FROM zones) AS total_zones,
    (SELECT COUNT(*) FROM recommandations) AS total_recommandations,
    (SELECT COUNT(*) FROM arrosages_manuels) AS total_arrosages_manuels;
```

Cette requête est mappée directement vers la structure Rust [`RapportSyntheseDto`](file:///Users/pacifiquewangi/kin_agri_tech/src/models/rapport.rs#L5) :
- `totalMissions` : Nombre cumulé de missions programmées.
- `missionsReussies` : Missions parvenues à leur terme sans interruption.
- `totalMesures` : Volume global de points d'humidité collectés par l'ESP32.
- `incidentsSignales` : Alertes techniques recensées (obstacles, déconnexions, capteurs défectueux).
- `totalParcelles` & `totalZones` : Échelle spatiale de l'exploitation.
- `totalRecommandations` & `totalArrosagesManuels` : Indicateurs de gestion hydrique.

---

## 3. Restitution Structurée pour l'Interface Graphique (Chart.js)

Le frontend nécessite des séries temporelles régulières et ordonnées pour tracer l'évolution de l'humidité du sol.

### 3.1. Ordonnancement Chronologique Ascendant
L'endpoint `GET /api/rapports/historique-mesures` joint les tables `mesures` et `zones` :
```sql
SELECT 
    z.nom AS zone_nom,
    m.indice_relatif,
    m.horodatage AS date_heure,
    m.statut
FROM mesures m
JOIN zones z ON m.zone_id = z.id
WHERE (? IS NULL OR m.zone_id = ?)
ORDER BY m.id ASC
LIMIT ?;
```
- **Tri chronologique (`ORDER BY m.id ASC`)** : Les points sont délivrés dans l'ordre séquentiel exact de leur capture par le robot, alimentant directement l'axe des abscisses des graphiques linéaires Chart.js.
- **Filtrage par zone (`?zone_id=X`)** : Permet de comparer dynamiquement l'humidité entre plusieurs parcelles ou de zoomer sur une culture précise.
- **Plafonnement de sécurité** : Paramètre `limite` borné par défaut à 100 mesures (extensible jusqu'à 1000) pour préserver la bande passante mobile sur le terrain.

---

## 4. Journaux d'Audit et de Traçabilité Opérationnelle

Le module assure la transparence totale des actions de la plateforme à travers trois journaux dédiés :

```mermaid
flowchart LR
    subgraph MODULES OPERATIONNELS
        M3["Module 3\nMissions & Incidents"]
        M4["Module 4\nMesures ESP32"]
        M5["Module 5\nIrrigation & Seuils"]
    end

    subgraph MODULE 6 : SUPERVISION & RAPPORTS
        Synthese["GET /api/rapports/synthese\n(KPIs globaux consolidés)"]
        ChartJS["GET /api/rapports/historique-mesures\n(Séries chronologiques Chart.js)"]
        Incidents["GET /api/rapports/incidents\n(Journal des alertes de terrain)"]
        Export["GET /api/rapports/export\n(Export universel JSON & CSV)"]
    end

    M3 --> Synthese
    M4 --> ChartJS
    M3 --> Incidents
    M5 --> Synthese
    Synthese --> Export
```

1. **Journal des Incidents (`GET /api/rapports/incidents`)** : Liste l'ensemble des anomalies survenues (obstacles physiques, coupures Wi-Fi > 3s, défaillances de sondes) avec le nom du robot et l'identifiant de la mission.
2. **Journal des Modifications de Seuils (`GET /api/journal/seuils`)** : Historise chaque altération de seuils d'arrosage avec le nom de l'administrateur responsable et les anciennes/nouvelles valeurs.
3. **Journal des Arrosages Physiques (`GET /api/arrosages-manuels`)** : Reconsidère les arrosages d'appoint consignés manuellement par les gestionnaires.

---

## 5. Moteur d'Exportation Multi-Format (JSON & CSV)

L'endpoint `GET /api/rapports/export` prépare les données pour la publication agronomique :
- **Format JSON (par défaut)** : Restitue un document structuré complet regroupant la synthèse, l'historique complet des mesures et le journal des incidents avec horodatage de génération ISO 8601.
- **Format CSV (`?format=csv`)** : Génère à la volée un flux texte délimité par des virgules avec les en-têtes HTTP appropriés (`Content-Type: text/csv; charset=utf-8` et `Content-Disposition: attachment; filename="rapport_synthese_roboagri.csv"`), immédiatement importable dans des tableurs (Excel, LibreOffice Calc) par les agronomes de la ferme.

---

## 6. Endpoints API Axum Développés

| Méthode | Route | Accès / Rôle | Description |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/rapports/synthese` | Authentifié (`AuthenticatedUser`) | Récupérer les indicateurs clés consolidés du dashboard |
| `GET` | `/api/rapports/historique-mesures` | Authentifié (`AuthenticatedUser`) | Historique chronologique des mesures pour graphiques (avec filtre `?zone_id=`) |
| `GET` | `/api/rapports/incidents` | Authentifié (`AuthenticatedUser`) | Consulter le journal exhaustif des incidents opérationnels |
| `GET` | `/api/rapports/export` | Authentifié (`AuthenticatedUser`) | Exporter les données consolidées en JSON ou en CSV (`?format=csv`) |

---

## 7. Validation et Tests d'Intégration

Les tests automatisés dans [`tests/rapport_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/rapport_tests.rs) valident l'ensemble des exigences analytiques :

1. **`test_rapport_synthese_indicateurs_cles`** : Valide l'exactitude des calculs d'agrégation, l'accessibilité pour les deux rôles autorisés (Admin et Gestionnaire), et le rejet `401 Unauthorized` pour les requêtes sans jeton.
2. **`test_historique_mesures_pour_graphiques`** : Vérifie l'extraction séquentielle ordonnée dans le temps, l'exactitude des jointures sur les zones et la compatibilité avec Chart.js.
3. **`test_journal_incidents_et_export_csv_json`** : Vérifie l'extraction des incidents avec identification du robot, la génération du document JSON consolidé et la conformité du flux d'exportation CSV.

**Bilan d'exécution du projet :**
```text
tests/rapport_tests.rs     : 3 passed, 0 failed
tests/irrigation_tests.rs  : 4 passed, 0 failed
tests/mesure_tests.rs      : 4 passed, 0 failed
tests/mission_tests.rs     : 5 passed, 0 failed
tests/agriculture_tests.rs : 5 passed, 0 failed
tests/auth_tests.rs        : 7 passed, 0 failed
Total                      : 28 passed, 0 failed (100% de réussite)
```

---

## 8. Conclusion
Le module de supervision et rapports parachève l'architecture backend de RoboAgri-Kin. Il confère aux exploitants une visibilité complète sur la santé hydrique des parcelles, la performance opérationnelle des robots et la traçabilité des interventions.
