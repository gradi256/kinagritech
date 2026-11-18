# Rapport d'Orchestration : Alignement Final Base de Données ↔ Backend ↔ Frontend (Phase 2)

**Projet** : RoboAgri-Kin — équipe Kin Agri Tech, L3 Sciences Informatiques, UCC
**Date** : 12 novembre 2026
**Rôle** : orchestrateur technique (audit, arbitrage, rédaction des prompts, contrôle et intégration)
**Statut** : **Phase 2 terminée et validée** — 42/42 tests, 0 avertissement clippy, frontend vérifié dans le navigateur, base restaurée à un état propre, travail commité dans les deux dépôts

---

## 1. Résumé exécutif

Les trois couches de RoboAgri-Kin correspondent désormais : chaque action de l'interface est persistée par une route du backend, chaque donnée affichée provient de l'API, et la base ne contient plus d'enregistrement que le moteur métier n'aurait pas produit.

Le travail s'est déroulé en deux phases :
1. **Audit en lecture seule** des trois couches, synthèse classée par priorité et plan soumis à arbitrage.
2. **Exécution déléguée** à deux sessions Claude Code (base + backend, puis frontend), pilotées par des prompts versionnés dans `orchestration/`. L'orchestrateur a relu chaque diff, rejoué les validations lui-même et tenu seul le manifeste et ce rapport.

Les invariants sont respectés : SQLite seul, backend en 6 modules, frontend sans framework, deux rôles (`administrateur`, `gestionnaire`), seuils 30/70 surchargeables par zone, mesure invalide sans recommandation, aucun arrosage automatique.

---

## 2. Audit initial (Phase 1)

### 2.1. État constaté

| Couche | État |
| :-- | :-- |
| Backend | 30/30 tests, `clippy` propre, 6 modules et 37 routes câblés, moteur de décision conforme |
| Base `kin_agri_tech.db` | 14 tables, 14 vues de compatibilité `robo.db`, intégrité propre, données de `robo.db` importées |
| Frontend | Mode API et JWT actifs, 2 rôles réels, syntaxe valide |
| Git | Aucun commit dans `kin_agri_tech` ; frontend hors dépôt |

### 2.2. Écarts relevés

| Priorité | Écart |
| :-- | :-- |
| Bloquant | Identifiants de zone de repli silencieux dans le frontend (mission et intervention enregistrées sur une mauvaise zone) |
| Bloquant | Décisions d'irrigation recalculées côté client avec 30/70 en dur : les seuils par zone étaient ignorés à l'affichage |
| Bloquant | Validation / rejet manuel des recommandations absent des trois couches |
| Bloquant | Aucune base Git pour contrôler les sessions |
| À corriger | Robot `RoboAgri-1` dupliqué par l'import (3 robots, 4 capteurs) ; missions importées sur le robot 3 alors que le frontend forçait le robot 1 |
| À corriger | 5 recommandations importées que le moteur ne produit pas, dont une liée à une mesure invalide ; vue `RECOMMANDATION` erronée |
| À corriger | Champs attendus par le frontend jamais renvoyés (noms de zone, parcelle, utilisateur) |
| À corriger | Actions fictives (désactivation locale de parcelle et de zone, « Marquer résolu » local), alias `robotId` ignoré, statut « Connecté » sans lien avec l'activité réelle |
| À corriger | Identifiants administrateur pré-remplis, données de démonstration, session expirée non signalée, jauge statique, page Assistant |
| Cosmétique | Mentions « ROBO-01 » et « démonstration » résiduelles, compteurs de tests obsolètes dans la documentation |

### 2.3. Arbitrages rendus
Plan recommandé validé : commits de référence ; inclusion de la décision sur recommandation, de la résolution d'incident, de la désactivation de compte et de l'annulation d'intervention ; maintien des vues de compatibilité pour `robo.db` (sans réécriture de la persistance) ; fusion du robot dupliqué après sauvegarde ; retrait de la page Assistant et de l'activation locale. L'entité Étalonnage reste hors périmètre.

---

## 3. Organisation de l'exécution

| Étape | Exécutant | Livrable | Contrôle |
| :-- | :-- | :-- | :-- |
| 0 | Orchestrateur | Sauvegarde de la base, commits `8caa52e` (backend) et `8262709` (frontend) | MD5 de la sauvegarde |
| 1 | Session « base + backend » | Commit `7e7f47e`, `orchestration/contrats-api-phase2.md` | Diff relu, clippy strict, 42 tests, contrôle SQL de la base |
| 2 | Session « frontend » | Commit frontend `92bec4c` | Diff relu, `node --check`, parcours navigateur |
| 3 | Orchestrateur | Restauration de la base, manifeste, ce rapport | — |

Les prompts sont conservés : `orchestration/prompt-session-1-base-backend.md` et `orchestration/prompt-session-2-frontend.md`. La session 2 a été lancée pendant la session 1, avec une consigne d'ordonnancement : elle traite d'abord les points indépendants, puis attend le document de contrats et l'arrêt du backend avant tout `cargo run` (les deux sessions partagent `target/` et la base).

---

## 4. Corrections appliquées

### 4.1. Base de données
- **Migrations idempotentes** (`migrate_schema` dans `src/db.rs`) : les colonnes sont ajoutées par `ALTER TABLE` si `PRAGMA table_info` ne les montre pas. Cela fonctionne sur une base neuve comme sur la base existante.

| Table | Colonnes ajoutées |
| :-- | :-- |
| `recommandations` | `decision` (`en_attente` / `validee` / `rejetee`), `decide_par`, `decide_le`, `commentaire` |
| `incidents` | `statut` (`ouvert` / `resolu`), `resolution`, `resolu_par`, `resolu_le` |
| `utilisateurs` | `actif` |
| `arrosages_manuels` | `statut` (`enregistree` / `annulee`), `motif_annulation`, `annule_par`, `annule_le` |

- **Vues** `RECOMMANDATION` (résultat `invalide` correct), `INCIDENT` (résolution réelle) et `INTERVENTION` (annulées exclues) recréées par `DROP VIEW` puis `CREATE VIEW`.
- **Données** (`scripts/migration_phase2_alignement.py`, transaction unique, idempotent) :
  - robot 3 fusionné dans le robot 1 (3 missions, 7 mesures, 2 capteurs, aucune collision d'unicité) ;
  - capteurs d'amorçage `CAP-001` et `CAP-002`, non référencés, supprimés ;
  - 5 recommandations importées supprimées ; il reste les 2 recommandations `arrosage_recommande` (mesures 2 et 5).
- **Script d'import** `import_robo_db_reference.py` corrigé : rapprochement avec le robot 1, import des seules recommandations `insuffisante`.

### 4.2. Backend

| Endpoint | Rôle | Effet |
| :-- | :-- | :-- |
| `PATCH /api/recommandations/{id}` | Les deux rôles | Valide ou rejette une recommandation d'arrosage. **Aucun arrosage, aucune intervention créée.** 409 si déjà décidée, 400 si la ligne n'est pas une recommandation d'arrosage |
| `PATCH /api/incidents/{id}/resolution` | Les deux rôles | Résout un incident avec un texte obligatoire ; 409 si déjà résolu |
| `PATCH /api/utilisateurs/{id}/statut` | Administrateur | Active ou désactive un compte ; auto-désactivation et dernier administrateur refusés (409) |
| `PATCH /api/arrosages-manuels/{id}/annulation` | Auteur ou administrateur | Annule une intervention avec motif ; 403 pour un autre gestionnaire, 409 si déjà annulée |

- **Sécurité** : un compte désactivé ne peut plus se connecter (même 401 neutre qu'un mauvais mot de passe), et un jeton déjà émis est refusé dès la désactivation.
- **Contrats enrichis, sans aucun renommage** :
  - mesures : `zoneNom`, `parcelleNom` ;
  - missions : `parcelleNom`, `zones[]` ordonnées ;
  - incidents : `statut`, `resolution` ;
  - interventions : `statut`, `motifAnnulation` ;
  - utilisateurs : `actif` ;
  - robots : `connecte` et `statutConnexion` (« Connecté » si activité depuis moins de 5 minutes, sinon « Hors ligne » ou « Inactif ») ;
  - capteurs : alias `robotId` et contrôle d'existence du robot.
- **Synthèse** : les interventions annulées ne sont plus comptées.
- Toutes les définitions et exemples (issus de vrais appels `curl`) sont dans `orchestration/contrats-api-phase2.md`.

### 4.3. Frontend
- **Identifiants réels** de zone, parcelle et robot dans tous les formulaires ; une zone introuvable bloque l'action au lieu d'envoyer un identifiant inventé.
- **Décisions issues du serveur** : tableau des mesures, donut et jauge suivent les seuils de chaque zone ; une mesure invalide affiche « aucune recommandation » et n'est pas comptée.
- **File de décision humaine** : recommandations en attente avec Valider / Rejeter, commentaire facultatif, mention explicite qu'aucun arrosage n'est déclenché, historique des décisions (auteur, date, commentaire).
- **Actions réelles** : résolution d'incident, annulation d'intervention, désactivation de compte, suppression de parcelle ; actions fictives retirées.
- **Données réelles** : noms de zones, parcelles, opérateurs et robots ; choix du robot pour les capteurs et les missions ; saisie de la localisation et de la culture.
- **Hygiène** : aucune donnée de démonstration ; `localStorage` limité au jeton, à l'utilisateur, aux préférences et à la page active ; session expirée signalée ; identifiants pré-remplis retirés ; page Assistant retirée ; dates serveur interprétées en UTC puis affichées en heure locale.

---

## 5. Résultats des validations (rejouées par l'orchestrateur)

```text
cargo clippy --all-targets -- -D warnings  → 0 avertissement
cargo test                                  → 42 passed; 0 failed
  agriculture 5 · auth 7 · irrigation 4 · mesure 4 · mission 7 · rapport 3 · phase2 12
  (tests existants strictement inchangés : git diff vide sur tests/ hors phase2_tests.rs)
node --check script.js                      → OK
PRAGMA integrity_check                      → ok
PRAGMA foreign_key_check                    → aucune violation
Recommandations liées à une mesure invalide → 0
```

**Vérification dans le navigateur** (backend et frontend relancés, connexion administrateur) :
- 13 pages affichées, console vide ;
- champs de connexion vides, page Assistant absente ;
- décisions conformes aux seuils de zone, mesure invalide sans recommandation ;
- file de validation et historique corrects ;
- robot « Hors ligne » cohérent avec l'absence de heartbeat récent ;
- heures converties en heure locale (UTC+1).

**Scénarios exécutés par la session frontend** : validation d'une recommandation, résolution d'incident, saisie puis annulation d'une intervention, création puis désactivation d'un gestionnaire (connexion refusée, session ouverte expirée), mission sur RoboAgri-02, modification d'un seuil avec mise à jour de la jauge et du donut, déconnexion.

---

## 6. Incidents de parcours et décisions

| Incident | Traitement |
| :-- | :-- |
| La session 1 a reformaté avec `cargo fmt` 13 fichiers hors de son périmètre, dont les tests existants | Fichiers remis à l'identique avant commit. `cargo fmt --check` échoue donc sur du code hérité jamais formaté (non-régression). Le compte rendu de la session annonçait à tort un `fmt` vert |
| Rapports et manifeste déplacés dans `Rapport/` en cours de session | Contenu vérifié identique ; déplacement commité seul (`2337e57`, renommages purs) |
| Premier commit de la phase 2 regroupé par erreur avec le déplacement (motif zsh rejeté) | Redécoupé immédiatement, avant tout push |
| Données de test des scénarios dans la base réelle | Base restaurée à l'état post-migration sur décision du porteur ; état avec données de test conservé |

### Sauvegardes (dossier `backups/`, non versionné)

| Fichier | Contenu | MD5 |
| :-- | :-- | :-- |
| `kin_agri_tech-avant-phase2-20261112.db` | État hérité avant la phase 2 | `2a298bad77db32b6cdb0199ff181846f` |
| `kin_agri_tech-apres-phase2-backend-20261112.db` | État après migration, **base actuelle** | `16507f62806498a367f9d25d34033150` |
| `kin_agri_tech-donnees-test-session2-20261112.db` | État avec les données de test des scénarios | — |

---

## 7. État final du système

| Élément | État |
| :-- | :-- |
| Dépôt backend (`master`) | `8caa52e` → `2337e57` → `7e7f47e` ; manifeste et ce rapport non encore commités |
| Dépôt frontend (`main`) | `8262709` → `92bec4c` |
| Base | 1 parcelle, 3 zones, 2 robots, 2 capteurs, 3 missions, 7 mesures, 2 recommandations en attente, 2 incidents ouverts, 1 intervention, 1 administrateur |
| Serveurs | Arrêtés |
| Push | Aucun (pas de dépôt distant configuré) |

---

## 8. Points ouverts (non bloquants)

1. Commit « formatage seul » (`cargo fmt`) sur le code hérité.
2. `incidentsSignales` compte aussi les incidents résolus : ajouter un compteur des incidents ouverts.
3. `activites-recentes` affiche les interventions annulées.
4. Le rôle administrateur est lu dans le jeton et non en base.
5. Le graphique « Missions réalisées — terminées par mois » compte toutes les missions.
6. Les dates importées de `robo.db` sont probablement en heure locale mais lues comme UTC (une heure de décalage à l'affichage).
7. Bouton « Désactiver » visible sur la ligne de l'administrateur connecté (refus 409 côté serveur).
8. Entités `ETALONNAGE` et `PREDICTION` non portées ; `robo.db` non versionnée ; copie miroir `~/Downloads/RoboAgri-KIN` obsolète.
