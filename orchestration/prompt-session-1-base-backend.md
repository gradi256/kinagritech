# Session 1 — Alignement Base de données + Backend Rust (RoboAgri-Kin, Phase 2)

Tu es une session d'exécution pilotée par un orchestrateur. Tu travailles **uniquement** dans
`/Users/pacifiquewangi/kin_agri_tech/`. L'orchestrateur relira ton diff ligne par ligne :
chaque changement doit être justifié par un point de ce prompt.

## 0. Contexte à lire avant d'écrire du code
- `manifeste-implementation.md` (lire les entrées du 2026-11-12) et `rapport-conciliation-db-backend.md`.
- `src/db.rs`, `src/routes/mod.rs`, `src/routes/{irrigation,missions,robot,users,capteurs,rapports,mesures}.rs`,
  `src/models/*.rs`, `src/security/extractor.rs`, `scripts/import_robo_db_reference.py`.
- Base de référence Git : commit `8caa52e`. Sauvegarde de la base : `backups/kin_agri_tech-avant-phase2-20261112.db`
  (MD5 `2a298bad77db32b6cdb0199ff181846f`). Ne la modifie jamais.

## 1. Interdits absolus
- Ne touche **pas** à `/Users/pacifiquewangi/frontend/`, ni à `manifeste-implementation.md`, ni aux `rapport-*.md`
  (l'orchestrateur les tient). Aucun `git commit`, aucun changement de branche.
- Pas de PostgreSQL, pas de nouvelle crate sauf nécessité absolue (à justifier). Pas de code ESP32.
- Les 30 tests existants ne doivent être **ni modifiés ni supprimés** ; tu ajoutes des tests.
- Aucun **renommage** de champ JSON existant : tu peux seulement **ajouter** des champs (le frontend en dépend).
- Rôles : uniquement `administrateur` et `gestionnaire`. Jamais d'arrosage automatique : valider une
  recommandation n'a **aucun** effet physique, cela ne crée pas d'intervention.
- Structure : les nouvelles routes vont dans les fichiers de module existants (pas de 7e module).

## 2. Migrations de schéma (dans `src/db.rs`, idempotentes)
`CREATE TABLE IF NOT EXISTS` n'ajoute pas de colonne à une base existante. Écris une fonction
`migrate_schema` appelée par `init_db` qui, pour chaque colonne, vérifie `PRAGMA table_info(<table>)`
puis fait `ALTER TABLE ... ADD COLUMN` si absente. Mets aussi ces colonnes dans les `CREATE TABLE`
pour les bases neuves. Elle doit fonctionner sur `sqlite::memory:` et sur `kin_agri_tech.db`.

| Table | Colonnes ajoutées |
| :-- | :-- |
| `recommandations` | `decision TEXT NOT NULL DEFAULT 'en_attente' CHECK(decision IN ('en_attente','validee','rejetee'))`, `decide_par INTEGER REFERENCES utilisateurs(id)`, `decide_le DATETIME`, `commentaire TEXT` |
| `incidents` | `statut TEXT NOT NULL DEFAULT 'ouvert' CHECK(statut IN ('ouvert','resolu'))`, `resolution TEXT`, `resolu_par INTEGER REFERENCES utilisateurs(id)`, `resolu_le DATETIME` |
| `utilisateurs` | `actif INTEGER NOT NULL DEFAULT 1` |
| `arrosages_manuels` | `statut TEXT NOT NULL DEFAULT 'enregistree' CHECK(statut IN ('enregistree','annulee'))`, `motif_annulation TEXT`, `annule_par INTEGER REFERENCES utilisateurs(id)`, `annule_le DATETIME` |

Note SQLite : `ALTER TABLE ADD COLUMN` accepte un `CHECK` et un `DEFAULT` constant ; vérifie-le par test.

Vues de compatibilité (`create_robo_db_compat_views`) : elles sont en `CREATE VIEW IF NOT EXISTS`, donc
une vue modifiée ne serait jamais recréée sur la base existante. Passe à `DROP VIEW IF EXISTS` + `CREATE VIEW`
pour les vues que tu modifies :
- `RECOMMANDATION.resultat` : `'invalide'` si `statut_action = 'mesure_invalide'`, `'insuffisante'` si
  `statut_action LIKE 'arrosage%'`, sinon `'suffisante'`.
- `INCIDENT.resolution` : la colonne réelle `resolution`.
- `INTERVENTION` : exclure les lignes `statut = 'annulee'`.

## 3. Nouveaux endpoints (contrats exacts, JSON en camelCase)

Pour chaque endpoint : 404 si l'id n'existe pas, 409 si la transition est déjà faite, 400 si le corps est invalide,
réponse 200 avec l'objet à jour.

1. **`PATCH /api/recommandations/{id}`** (`AuthenticatedUser`, les deux rôles) — corps
   `{"decision": "validee" | "rejetee", "commentaire": "…"?}`. Refuse si `decision != 'en_attente'` (409).
   Refuse si `statut_action != 'arrosage_recommande'` (400 : seules les recommandations d'arrosage se décident).
   Renseigne `decide_par` (utilisateur du jeton) et `decide_le`.
2. **`GET /api/recommandations`** : ajouter `decision`, `decidePar` (nom), `decideLe`, `commentaire` aux objets
   renvoyés (sans toucher aux champs existants). Ajouter le filtre optionnel `?decision=`.
3. **`PATCH /api/incidents/{id}/resolution`** (`AuthenticatedUser`, les deux rôles) — corps
   `{"resolution": "texte non vide"}`. 409 si déjà `resolu`. Handler dans `src/routes/missions.rs` (module 3).
   Ajouter `statut`, `resolution`, `resoluLe` à `JournalIncidentDto` (`/api/rapports/incidents`) et au
   `Incident` renvoyé dans `GET /api/missions/{id}` (attention : ce struct sérialise en snake_case, ajoute les
   champs sans renommer les existants).
4. **`PATCH /api/utilisateurs/{id}/statut`** (`AdminUser`) — corps `{"actif": true|false}`. Interdits (409) :
   se désactiver soi-même, désactiver le dernier administrateur actif. Ajouter `actif` à `UtilisateurResponseDto`.
   **Effets** : `POST /api/auth/login` refuse un compte inactif avec le même 401 neutre que pour un mauvais mot
   de passe ; `AuthenticatedUser`/`AdminUser` refusent (401) le jeton d'un compte devenu inactif
   (une requête `SELECT actif` par appel, acceptable ici).
5. **`PATCH /api/arrosages-manuels/{id}/annulation`** (`AuthenticatedUser`) — corps `{"motif": "texte non vide"}`.
   Autorisé à l'auteur de l'intervention ou à un administrateur, sinon 403. 409 si déjà annulée.
   `GET /api/arrosages-manuels` renvoie désormais en plus `zoneNom`, `parcelleNom`, `utilisateurNom`, `statut`,
   `motifAnnulation`. `totalArrosagesManuels` (synthèse) et l'export ne comptent plus les annulées.

## 4. Enrichissements et corrections de contrat
- **`GET /api/mesures`** : ajouter `zoneNom` et `parcelleNom` (jointure), sans renommer les champs snake_case existants.
- **`GET /api/missions`** : ajouter `parcelleNom` (parcelle de la 1re étape) et `zones` (tableau ordonné de
  `{ "zoneId", "zoneNom" }`). Garder `totalEtapes`.
- **`CreateCapteurDto`** : accepter aussi l'alias `robotId`. Vérifier que le robot existe (400 sinon) au lieu
  de prendre 1 par défaut silencieusement — si `robotId` est absent, garder 1 par défaut.
- **Statut de connexion robot** (`RobotTelemetrieDto`, `/api/robot/status` et `/api/robots`) : ajouter
  `connecte: bool` = `actif` ET `derniere_activite` à moins de 5 minutes (comparaison en UTC, `derniere_activite`
  est stockée par SQLite en UTC). `statutConnexion` devient `"Connecté"`, `"Hors ligne"` ou `"Inactif"`.
  Ne pas renommer `actif`.

## 5. Correction des données existantes (`kin_agri_tech.db`)
Écris `scripts/migration_phase2_alignement.py` (Python standard), **idempotent**, qui refuse de s'exécuter si
la sauvegarde `backups/kin_agri_tech-avant-phase2-20261112.db` est absente, travaille dans une transaction
unique, et affiche un journal ligne par ligne. Lance-le une fois, **après** un `cargo run` (pour que les
migrations de schéma soient appliquées), puis arrête le serveur.
1. **Fusion du robot dupliqué** : le robot `RoboAgri-1` (id 3, importé de `robo.db`) est le même que
   `RoboAgri-01` (id 1). Réaffecter à 1 : `missions.robot_id`, `mesures.robot_id` (vérifier d'abord qu'aucune
   collision `UNIQUE(robot_id, boot_id, numero_sequence)` n'apparaît — si oui, arrêter et le signaler),
   `capteurs.robot_id`. Supprimer le robot 3.
2. **Capteurs** : garder `CP01`/`CP02` (référencés par `mesures.capteur_id`) ; supprimer `CAP-001`/`CAP-002`
   uniquement s'ils ne sont référencés par aucune mesure.
3. **Recommandations** : le moteur ne crée que des lignes `arrosage_recommande`. Supprimer les lignes
   importées `aucune_action` et `mesure_invalide` (une mesure invalide ne doit jamais avoir de recommandation).
   Attendu : 2 recommandations restantes (mesures 2 et 5), `decision = 'en_attente'`.
4. Contrôles finaux affichés : `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, comptes par table.

Corrige aussi `scripts/import_robo_db_reference.py` pour qu'une ré-exécution future ne recrée pas ces écarts :
rapprochement du robot de référence avec le robot 1, import des seules recommandations `insuffisante`.

## 6. Tests à ajouter (nouveau fichier par module concerné ou fichiers existants, sans toucher aux tests existants)
Au minimum : décision de recommandation (validée, rejetée, double décision 409, décision sur ligne non
`arrosage_recommande` 400, aucune intervention créée) ; résolution d'incident (+ 409) ; désactivation
(login refusé, jeton refusé, auto-désactivation 409, dernier admin 409, gestionnaire 403) ; annulation
d'intervention (auteur OK, autre gestionnaire 403, admin OK, 409, exclue de la synthèse) ; alias `robotId`
capteur ; `connecte` faux pour un robot sans heartbeat récent et vrai juste après un heartbeat ;
migration idempotente (appeler `init_db` deux fois sur la même base fichier temporaire).

## 7. Validation obligatoire avant de rendre la main
```
cargo fmt --check        (ou cargo fmt si non formaté, en le signalant)
cargo check
cargo clippy --all-targets -- -D warnings
cargo test               (30 tests existants + nouveaux, 100 % verts)
```
Puis test de fumée réel : `cargo run`, connexion admin, appel de chaque nouvel endpoint avec `curl` sur
`kin_agri_tech.db`, puis **arrêt du serveur**. Ne laisse aucun processus en arrière-plan.

## 8. Livrables
1. `orchestration/contrats-api-phase2.md` : pour chaque endpoint nouveau ou enrichi, méthode, chemin, rôle,
   exemple de requête et de réponse **copiés d'un vrai appel curl**, codes d'erreur. La session frontend
   travaillera exclusivement à partir de ce document.
2. Dernier message : liste des fichiers modifiés, sortie résumée des 4 commandes de validation (nombre exact
   de tests), journal du script de migration, tout écart par rapport à ce prompt et sa raison, toute question
   ouverte. Si une consigne est impossible ou contradictoire, arrête-toi sur ce point et dis-le au lieu
   d'improviser.
