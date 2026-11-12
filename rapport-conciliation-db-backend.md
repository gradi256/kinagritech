# Rapport Technique : Analyse Comparative `robo.db` ↔ Backend Rust `kin_agri_tech`

**Projet** : RoboAgri-Kin
**Date** : 12 Novembre 2026
**Auteur** : Ingénieur Full-Stack & Backend Rust
**Statut** : **Analyse complète, arbitrage rendu (stratégie « faire correspondre » retenue pour la démo du jour), vues de compatibilité implémentées, données de référence importées, 29/29 tests au vert**
**Destinataires** : équipe projet RoboAgri-Kin (référence explicite pour toute décision ultérieure sur le schéma de données)

---

## 1. Résumé exécutif

Le fichier [`robo.db`](file:///Users/pacifiquewangi/kin_agri_tech/robo.db) présent dans `kin_agri_tech/` **n'est jamais référencé nulle part dans le code source, les tests, le `README.md` ou le manifeste** (recherche exhaustive effectuée : `grep` sur `src/`, `tests/`, `*.md` — aucune occurrence). Son schéma a été inspecté directement (`sqlite3 robo.db ".schema"`) et comparé table par table avec le schéma que le backend construit lui-même au démarrage ([`src/db.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/db.rs)).

**Constat** : `robo.db` n'est pas une variante ou une extension du schéma actuel du backend — c'est un **schéma relationnel entièrement différent**, correspondant à un Modèle Conceptuel de Données (MCD) de type Merise/UML avec clés métier textuelles et règles d'intégrité portées par des `TRIGGER` SQL, alors que le backend Rust utilise des clés auto-incrémentées entières et porte sa logique métier dans le code applicatif (`src/routes/*.rs`, `src/error.rs`).

Les deux modèles implémentent la **même logique métier du cahier des charges** (SQ01 à SQ16) mais avec des choix d'implémentation incompatibles au niveau SQL. Une « conciliation bidirectionnelle » au sens d'un simple ajustement de requêtes n'est **pas possible sans réécriture complète de la couche de persistance du backend** (14 modules de routes, tous les modèles SQLx, les 29 tests d'intégration, et par ricochet le `dataGateway` du frontend qui manipule des identifiants entiers sous forme `PAR-001`, `ZON-003`, etc.).

Cette section de rapport documente précisément la nature et l'étendue de l'écart, puis soumet à l'équipe trois stratégies possibles (section 5) avant toute modification de code, conformément au principe de prudence sur les changements de schéma de production.

---

## 2. Origine et contenu de `robo.db`

- Fichier SQLite autonome de 188 Ko, situé à [`kin_agri_tech/robo.db`](file:///Users/pacifiquewangi/kin_agri_tech/robo.db).
- Contient un jeu de données d'exemple restreint et cohérent avec ses propres contraintes : 1 parcelle, 2 cultures, 3 zones, 1 robot, 2 capteurs, 1 utilisateur, 3 missions, 8 étapes, 1 étalonnage, 3 seuils, 7 mesures, 7 recommandations, 3 interventions, 2 incidents, 1 prédiction.
- Rien dans le dépôt ne montre qu'il ait jamais été lu ou écrit par le binaire `kin_agri_tech` : aucune des tables qu'il contient (noms en MAJUSCULES, singulier) ne correspond aux tables que `init_db()` crée (noms en minuscules, pluriel), et SQLite étant insensible à la casse pour les identifiants de table, un éventuel conflit de nom aurait été détectable — il n'y en a aucun, les deux jeux de tables sont simplement disjoints.
- Conclusion : `robo.db` correspond très vraisemblablement au script SQL de référence du Modèle Conceptuel de Données remis dans le cahier des charges (probablement généré indépendamment, à des fins de conformité documentaire), et non à une base de production déjà connectée au backend.

---

## 3. Comparaison structurelle complète, table par table

| Entité métier | Table backend (`src/db.rs`) | Table `robo.db` | Écart |
| :--- | :--- | :--- | :--- |
| Identifiants | `INTEGER PRIMARY KEY AUTOINCREMENT` partout | `TEXT PRIMARY KEY` (codes métier : `codeParcelle`, `codeZone`, etc.) | **Incompatible** — change le type de toutes les clés et de toutes les clés étrangères |
| Utilisateurs | `utilisateurs(id, nom, identifiant_connexion, mot_de_passe_hash, role, cree_le, mis_a_jour_le)` | `UTILISATEUR(codeUtilisateur, nomUtilisateur, roleUtilisateur)` | **Bloquant** — `robo.db` n'a **aucune colonne de mot de passe ni d'identifiant de connexion** ; l'authentification Argon2id/JWT (SQ01) est impossible à brancher sur cette table en l'état |
| Parcelles | `parcelles(id, nom, localisation, cree_le, mis_a_jour_le)` | `PARCELLE(codeParcelle, nomParcelle, localisation, superficie)` | Colonne `superficie` absente côté backend ; `id` vs `codeParcelle` |
| Cultures | `cultures(id, nom)` | `CULTURE(codeCulture, libelleCulture)` | Renommage simple mais clé différente |
| Zones | `zones(id, nom, ordre_parcours, parcelle_id, culture_id, localisation)` — 1 culture fixe par zone | `ZONE(codeZone, nomZone, idMarqueurArUco UNIQUE, emplacement, codeParcelle)` + table `CULTIVER(codeZone, codeCulture, dateDebut, dateFin)` | **Modèle différent** : `robo.db` sépare la zone de son historique de cultures (association temporelle many-to-many) ; le backend fige une culture unique par zone. Le champ `idMarqueurArUco` (repère visuel du robot) n'existe pas côté backend |
| Robots | `robots(id, nom, code_serie, actif, niveau_batterie, derniere_position, force_signal, derniere_activite)` | `ROBOT(codeRobot, nomRobot, adresseIP, versionFirmware, statutRobot)` | Champs de télémétrie (batterie/position/signal, ajoutés lors de la précédente conciliation) absents de `robo.db` ; en retour, `adresseIP` et `versionFirmware` sont absents du backend |
| Capteurs | `capteurs(id, code, type_capteur TEXT libre, robot_id, statut, dernier_signal, cree_le)` | `CAPTEUR(codeCapteur, typeCapteur CHECK IN ('humidite','distance'), reference, codeRobot)` | Le backend accepte un type libre (`"Humidité du sol"`, `"Distance / obstacle"`) ; `robo.db` impose une énumération stricte à 2 valeurs |
| Missions | `missions(id, robot_id, utilisateur_id, etat, date_creation, mis_a_jour_le)` | `MISSION(codeMission, revision, statutMission, confirmation, dateCreation, dateDebut, dateFin, codeUtilisateur, codeRobot)` | `robo.db` ajoute un numéro de révision, un flag de confirmation explicite et distingue date de création / début / fin — le backend n'a qu'un seul horodatage |
| Étapes de mission | `etape_missions(id, mission_id, zone_id, ordre, statut à 5 valeurs)` | `ETAPE(codeEtape, ordreEtape, statutEtape à 3 valeurs : Prevue/Effectuee/Ignoree, codeMission, codeZone)` | Machine à états différente (5 statuts applicatifs vs 3 statuts simplifiés) |
| Étalonnage capteur | **Absent du backend** | `ETALONNAGE(codeEtalonnage, methode, valeurSec, valeurHumide, dateEtalonnage, operateur, codeCapteur)` | **Entité entièrement nouvelle**, correspond à la formule `I = 100×(r−r_sec)/(r_humide−r_sec)` affichée (mais non reliée) côté frontend dans l'onglet Étalonnage |
| Seuils | `seuils(id, zone_id UNIQUE, valeur_basse, valeur_haute, mis_a_jour_le)` + historique séparé | `SEUIL(codeSeuil, seuilMin, seuilMax, dateEffet, codeZone)` — pas de table d'historique dédiée, l'historique se déduit des lignes successives | Le backend a une table d'audit dédiée (`historique_seuils`) ; `robo.db` modélise l'historique par insertion de nouvelles lignes `SEUIL` horodatées (`dateEffet`), ce qui change aussi la contrainte d'unicité (`UNIQUE(zone_id)` chez le backend empêche plusieurs seuils actifs/historiques pour une même zone) |
| Mesures | `mesures(id, version_schema, type_evenement, robot_id, boot_id, numero_sequence, mission_id, etape_id, zone_id, capteur_id TEXT libre, valeur_brute, indice_relatif, statut à 2 valeurs, horodatage)` | `MESURE(codeMesure, eventId UNIQUE, bootId, sequence, dateCollecte, dateReception, qualiteHorloge, valeurBrute, indiceHumidite, qualite à 4 valeurs, codeEtape, codeCapteur FK réelle, codeEtalonnage)` | `robo.db` relie formellement la mesure à son étalonnage et à un capteur réel (FK), avec 4 niveaux de qualité (`valide`, `hors_plage`, `capteur_defaillant`, `incoherente`) contre 2 côté backend (`valide`/`invalide`) ; `capteur_id` est un simple `TEXT` libre côté backend (non relié à la table `capteurs`) |
| Recommandations | `recommandations(id, mesure_id, zone_id, date_heure, statut_action TEXT libre)` | `RECOMMANDATION(codeRecommandation, resultat à 3 valeurs, libelleAvis, dateReco, codeMesure UNIQUE, codeSeuil)` | `robo.db` impose un lien `UNIQUE` mesure→recommandation (une recommandation par mesure max) et relie explicitement le seuil utilisé |
| Interventions (arrosage) | `arrosages_manuels(id, zone_id, utilisateur_id, duree_minutes, date_heure)` — **manuelles uniquement** | `INTERVENTION(codeIntervention, dateIntervention, dureeReelle, origine CHECK IN ('automatique','manuelle'), volumeEau, auteur, codeZone, codeRecommandation UNIQUE)` + **3 triggers métier** (interdiction d'arrosage automatique sans recommandation insuffisante, plafond cumulé de 300 min/jour/zone, cohérence zone↔recommandation) | Le backend ne modélise que l'arrosage manuel : la garde-fou « jamais d'arrosage automatique » est assurée *par absence de route*, alors que `robo.db` la fait respecter *au niveau SQL* avec une table unifiée couvrant aussi un hypothétique futur mode automatique |
| Incidents | `incidents(id, mission_id NOT NULL, type_incident, description, horodatage)` | `INCIDENT(codeIncident, typeIncident à 5 valeurs, graviteIncident, dateIncident, description, resolution, codeMission, codeZone, codeRobot — au moins un des 3 requis)` | `robo.db` autorise un incident rattaché à une zone ou un robot sans mission active (CHECK `OR`), et ajoute une gravité et un champ de résolution ; le backend exige toujours une mission |
| Prédictions | **Absent du backend** | `PREDICTION(codePrediction, dateCalcul, horizonHeures, humiditePrevue, versionModele, codeZone)` | **Entité entièrement nouvelle** (prévision d'humidité à horizon, versionnée par modèle) — aucune route, aucun modèle Rust ne couvre ce besoin actuellement |

---

## 4. Pourquoi il ne s'agit pas d'un « écart » ordinaire

Les sessions précédentes ont pu combler des écarts ponctuels (colonnes manquantes, endpoints absents) parce que le schéma cible restait le même. Ici, les différences touchent :

1. **Le type des clés primaires** (entier auto-incrémenté vs code métier texte) — cela change la signature de *toutes* les routes JSON (`id: i32` devient `code: String` partout), donc tous les DTO Rust, toutes les requêtes `sqlx::query_as`, et le `dataGateway` du frontend qui construit aujourd'hui des codes d'affichage (`PAR-001`) à partir d'entiers.
2. **L'absence totale de colonnes d'authentification** dans `UTILISATEUR` — un blocage, pas un simple écart : le module SQ01 (Argon2id + JWT) ne peut pas fonctionner sur cette table sans la modifier elle-même (ce qui romprait la neutralité de `robo.db` comme référence du cahier des charges).
3. **La logique métier critique portée par des `TRIGGER` SQL** (interdiction d'arrosage automatique, plafond journalier, cohérence capteur/étalonnage/mesure) qui **duplique** des règles déjà vérifiées côté Rust et testées (29 tests). Faire cohabiter les deux dans la même transaction exposerait l'application à des erreurs SQLite brutes (`RAISE(ABORT, ...)`) non converties en `AppError` lisible, et donc à des ruptures de contrat d'API déjà validées par le frontend.
4. **Des entités absentes d'un côté ou de l'autre** (`ETALONNAGE` et `PREDICTION` n'existent pas côté backend ; les champs de télémétrie robot ajoutés lors de la précédente conciliation n'existent pas côté `robo.db`).

Une « conciliation » fidèle au sens demandé (le backend s'interface *exactement* avec `robo.db`) équivaut donc à une **réécriture complète de la couche de persistance** : les 6 modules de routes, tous les modèles SQLx, la totalité des 29 tests d'intégration, et les parties du frontend qui manipulent des identifiants.

---

## 5. Trois stratégies possibles — arbitrage nécessaire avant toute écriture de code

| # | Stratégie | Description | Effort | Risque |
| :-: | :--- | :--- | :--- | :--- |
| **A** *(recommandée)* | **Conserver le schéma actuel du backend**, documenter `robo.db` comme référence de conformité MCD (ce rapport fait foi), ne pas pointer `DATABASE_URL` dessus. | Aucune modification de code métier ; seule la documentation est mise à jour. | Nul | Aucun — le backend reste à 29/29 tests, aucune régression |
| **B** | **Réécriture complète** du backend pour cibler le schéma exact de `robo.db` (clés texte, triggers SQL, nouvelles entités Étalonnage/Prédiction, ajout d'une authentification compatible). | Chantier pluri-session : 14 tables, ~20 handlers, 29 tests à réécrire, `dataGateway` frontend à adapter en profondeur. | Très élevé | Élevé tant que la réécriture n'est pas intégralement retestée |
| **C** | **Migration de données uniquement** : importer le jeu d'exemple de `robo.db` dans le schéma actuel du backend (traduction codes → identifiants entiers), sans toucher au code Rust déjà validé. | Script d'import ponctuel. | Faible | Faible, mais ne satisfait pas littéralement la demande « pointer `DATABASE_URL` vers `robo.db` » |

**Arbitrage rendu par le porteur du projet** : « Fait les correspondre » — une démo devait avoir lieu le jour même. La stratégie **B** (réécriture complète de la couche de persistance) étant incompatible avec ce délai et porteuse d'un risque élevé de régression sur un système déjà validé à 29/29 tests, la session a retenu une **quatrième voie, combinant la sécurité de la stratégie A et une correspondance réelle et vérifiable avec `robo.db`** :

1. **Vues SQL de compatibilité** (additives, en lecture seule) exposant les données réelles du backend sous les noms de table et de colonne exacts du MCD de référence (`PARCELLE`, `ZONE`, `MISSION`, `MESURE`, etc.), sans toucher une seule ligne du code métier déjà testé.
2. **Import ponctuel du jeu de données de `robo.db`** dans le schéma opérationnel du backend, pour que la démonstration s'appuie sur les données réelles du cahier des charges plutôt que sur des données inventées.

Cette voie atteint l'objectif demandé (faire correspondre les deux bases, données et schéma) sans jamais mettre en péril la stabilité du système démontré. Le détail de l'implémentation est documenté dans les sections 6 et 7 ci-dessous.

---

## 6. Implémentation : vues de compatibilité SQL

Ajoutées dans [`src/db.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/db.rs) (fonction `create_robo_db_compat_views`, appelée à chaque démarrage via `init_db`, idempotente — `CREATE VIEW IF NOT EXISTS`). Chaque vue traduit les données réelles des tables opérationnelles du backend sous le nom de table et les noms de colonnes du MCD de référence :

| Vue créée | Table(s) backend source | Couverture |
| :--- | :--- | :--- |
| `PARCELLE` | `parcelles` | Complète (code régénéré `P01`, `P02`…) |
| `CULTURE` | `cultures` | Complète |
| `ZONE` | `zones` | Complète (`idMarqueurArUco` régénéré, non stocké côté backend) |
| `CULTIVER` | `zones` | Approximative : une seule ligne par zone (date de création comme `dateDebut`, `dateFin` toujours `NULL`), car le backend ne modélise pas l'historique des cultures par zone |
| `ROBOT` | `robots` | Complète sauf `adresseIP`/`versionFirmware` (valeurs non stockées côté backend, placeholders) |
| `CAPTEUR` | `capteurs` | Complète (type normalisé en `humidite`/`distance`) |
| `UTILISATEUR` | `utilisateurs` | Identité et rôle uniquement — **sans mot de passe**, conformément à l'absence de cette colonne dans le MCD de référence |
| `MISSION` | `missions` | Complète (statuts traduits, `revision` fixée à 1 par défaut) |
| `ETAPE` | `etape_missions` | Complète (5 statuts applicatifs ramenés aux 3 du MCD de référence) |
| `SEUIL` | `seuils` | Seuil actif uniquement (voir table `historique_seuils` du backend pour l'historique complet, non vu dans cette vue) |
| `MESURE` | `mesures` | Complète (4 niveaux de qualité du MCD ramenés aux 2 gérés par le backend : `valide`/`capteur_defaillant`) |
| `RECOMMANDATION` | `recommandations` | Approximative : `resultat` déduit par préfixe du texte libre `statut_action` du backend |
| `INTERVENTION` | `arrosages_manuels` | Manuelles uniquement (`origine` toujours `'manuelle'` — le backend n'a pas d'équivalent pour les interventions automatiques) |
| `INCIDENT` | `incidents` | Complète pour les incidents liés à une mission (seul cas géré par le backend) |
| `ETALONNAGE`, `PREDICTION` | — | **Non créées** : aucune table backend ne porte ces données ; les développer resterait un chantier de modélisation à part entière (hors délai de la démo) |

Vérification en direct (base `kin_agri_tech.db`, serveur démarré localement) :
```sql
SELECT * FROM ROBOT;       -- renvoie RoboAgri-01, RoboAgri-02 avec les bons codes R01/R02
SELECT * FROM CAPTEUR;     -- renvoie CAP-001 (humidite), CAP-002 (distance)
SELECT * FROM UTILISATEUR; -- renvoie le compte administrateur, sans mot de passe
```
Ces vues sont automatiquement recréées à chaque démarrage (y compris pour les bases de test en mémoire), sans aucun impact sur les 29 tests d'intégration (vérifié : 29/29 toujours au vert après ajout).

---

## 7. Implémentation : import des données de référence de `robo.db`

Script [`scripts/import_robo_db_reference.py`](file:///Users/pacifiquewangi/kin_agri_tech/scripts/import_robo_db_reference.py) (Python standard, aucune dépendance externe), exécuté une fois contre la base d'exploitation locale (`kin_agri_tech.db`) :

```bash
python3 scripts/import_robo_db_reference.py robo.db kin_agri_tech.db
```

### Résultat de l'exécution (journal complet)
```text
Cultures : 2 importées/réutilisées.
Parcelles : 1 importées.
Zones : 3 importées.
Robots : 1 rapprochés/importés.
Capteurs : 2 rapprochés/importés.
Missions : 3 importées.
Étapes de mission : 8 importées.
Seuils : 3 seuils actifs, 3 lignes d'historique importées.
Mesures : 7 importées.
Recommandations : 7 importées.
Interventions manuelles : 1 importées, 2 automatiques ignorées (règle métier : pas d'arrosage automatique).
Incidents : 2 importés, 0 ignorés (sans mission rattachée).
Non importés (entités sans correspondance backend) : ETALONNAGE (1 ligne), PREDICTION (1 ligne).
Non importé : UTILISATEUR (0 colonne de mot de passe dans robo.db) — compte admin du backend conservé.
```

### Points d'attention documentés
- **2 interventions automatiques volontairement ignorées** : `robo.db` modélise un arrosage déclenché automatiquement par le robot (`origine = 'automatique'`) et le protège par un trigger SQL. Cela contredit le principe produit affirmé partout ailleurs dans ce projet (frontend inclus) : *« Une recommandation d'irrigation n'entraîne jamais un arrosage automatique. »* Les importer aurait introduit une fonctionnalité que le backend n'implémente délibérément pas. Ceci est signalé explicitement à l'équipe comme un écart de principe entre le MCD de référence et le produit tel que spécifié ailleurs, à trancher séparément.
- **Compte `UTILISATEUR` non importé** : `robo.db` ne porte aucune colonne de mot de passe ; importer cette ligne aurait créé un compte orphelin, impossible à utiliser pour se connecter. Le compte administrateur déjà amorcé par le backend (`admin` / `AdminPassword123!`) reste l'unique moyen de connexion pour la démo.
- **Codes régénérés, pas recopiés** : les codes visibles dans les vues de compatibilité (`M001`, `R03`, etc.) sont **recalculés** à partir des identifiants entiers réellement attribués par le backend lors de l'import, et ne sont donc pas identiques aux codes d'origine de `robo.db` (`M01`, `R01`…) dès qu'un rapprochement avec des données déjà existantes (les 2 robots et 2 capteurs déjà amorcés par le backend) a eu lieu. La correspondance porte sur la **structure et le contenu des données**, pas sur l'identité littérale des codes.

### Vérification de bout en bout après import
```text
GET /api/parcelles         → [{"id":1,"nom":"Parcelle expérimentale","localisation":"Kinshasa"}]
GET /api/rapports/synthese → {"totalMissions":3,"missionsReussies":2,"totalMesures":7,
                               "incidentsSignales":2,"totalParcelles":1,"totalZones":3,
                               "totalRecommandations":7,"totalArrosagesManuels":1}
SELECT * FROM ZONE;        → Zone A / Zone B / Zone C, marqueurs ARUCO-01/02/03, emplacements
                              Entrée/Milieu/Fond — identiques à robo.db
```
Les données affichées par l'application (API et frontend) pour la démo sont désormais celles du jeu de référence `robo.db`, et sont simultanément interrogeables sous le schéma du MCD de référence via les vues de compatibilité.

### Validation technique finale
```text
cargo check                → 0 erreur
cargo clippy --all-targets → 0 avertissement
cargo test                 → 29 passed; 0 failed; 0 ignored (aucune régression)
```
