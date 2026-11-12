# Session 3 — Points ouverts de la Phase 2, page d'accueil et demande de compte (RoboAgri-Kin)

Tu es une session d'exécution pilotée par un orchestrateur. Tu travailles dans
`/Users/pacifiquewangi/kin_agri_tech/` (base + backend) **puis** dans `/Users/pacifiquewangi/frontend/`,
dans cet ordre : Base de données → Backend → Frontend. L'orchestrateur relira ton diff ligne par ligne :
chaque changement doit correspondre à un point de ce prompt.

## 0. Contexte à lire avant d'écrire du code
- `Rapport/manifeste-implementation.md` (dernière entrée, « Orchestration de la Phase 2 ») et
  `Rapport/rapport-orchestration-alignement-final.md` (section 8, points ouverts).
- `orchestration/contrats-api-phase2.md` : contrats existants, à **compléter** (pas à réécrire).
- Backend : `src/db.rs`, `src/security/extractor.rs`, `src/routes/{auth,users,rapports}.rs`, `src/models/user.rs`,
  `scripts/import_robo_db_reference.py`. Frontend : `index.html`, `script.js`, `style.css`.
- Bases Git : backend `master` (dernier commit `ab17e4d`, formatage global déjà appliqué), frontend `main` (`92bec4c`).
- Base de travail : `kin_agri_tech.db` = `backups/kin_agri_tech-apres-phase2-backend-20261112.db`
  (MD5 `16507f62806498a367f9d25d34033150`). Ne modifie aucun fichier de `backups/`.

## 1. Interdits absolus
- Aucun `git commit`, aucun changement de branche, aucun `git checkout`/`restore`.
- Ne touche ni à `Rapport/` (manifeste et rapports : réservés à l'orchestrateur), ni à `~/Downloads/RoboAgri-KIN`,
  ni au code ESP32. Pas de PostgreSQL, pas de framework frontend, pas de nouvelle crate sans justification.
- **`cargo fmt` est interdit sur les fichiers que tu ne modifies pas.** L'orchestrateur aura appliqué un
  formatage global commité avant ton lancement : `cargo fmt --check` doit être vert au départ et le rester.
  Formate uniquement tes propres changements (`rustfmt` sur les fichiers que tu modifies).
- Les 42 tests existants ne doivent être ni modifiés ni supprimés ; tu ajoutes des tests.
- Aucun renommage de champ JSON existant : ajouts uniquement.
- Rôles : uniquement `administrateur` et `gestionnaire`. Jamais d'arrosage automatique.
- Les nouvelles routes vont dans les fichiers de module existants (pas de 7e module).

## 2. Points ouverts de la Phase 2

### P2 — Incidents ouverts dans la synthèse
`GET /api/rapports/synthese` : ajouter `incidentsOuverts` (incidents `statut = 'ouvert'`), sans modifier
`incidentsSignales`. Le compteur « Incidents ouverts » du tableau de bord utilise ce champ.

### P3 — Activités récentes
`GET /api/rapports/activites-recentes` : exclure les interventions `annulee`.

### P4 — Rôle lu en base
`AuthenticatedUser` fait déjà `SELECT actif` à chaque appel : le remplacer par `SELECT actif, role` et
**substituer le rôle de la base** à celui du jeton dans les claims renvoyés. `AdminUser` décide donc sur le rôle
réel. Test : un administrateur rétrogradé en gestionnaire (`PUT /api/utilisateurs/{id}`) reçoit 403 sur une route
admin avec son ancien jeton.

### P5 — Missions par mois
`GET /api/rapports/missions-mensuelles` : ajouter `terminees` (missions `terminée` du mois) à chaque élément,
sans retirer `total`. Le graphique « Missions réalisées » affiche `terminees` et sa légende le dit ; `total`
peut apparaître en information secondaire.

### P6 — Fuseau des dates importées de `robo.db`
Les horodatages de `robo.db` n'ont pas de fuseau (ex. `2026-11-02 08:08:00`, `qualiteHorloge = 'fiable'`). Ce sont
des relevés de terrain à Kinshasa : **hypothèse retenue, heure locale WAT (UTC+1)**. Le backend stocke en UTC.
1. Vérifie d'abord dans `robo.db` qu'aucune donnée n'indique un autre fuseau. Si c'est le cas, **arrête-toi sur ce
   point et signale-le** au lieu d'appliquer la conversion.
2. `scripts/correction_fuseau_import_robo.py` (Python standard, idempotent, transaction unique, refuse de tourner
   sans la sauvegarde ci-dessus) : retire 1 heure aux horodatages des lignes **issues de l'import**, identifiées
   par correspondance exacte avec les valeurs de `robo.db` (missions, étapes, mesures `horodatage`, recommandations,
   incidents, arrosage importé, seuils et historique importés). Marqueur d'idempotence : une table
   `migrations_appliquees(nom TEXT PRIMARY KEY, applique_le DATETIME)`. Journal ligne par ligne.
3. Corrige `scripts/import_robo_db_reference.py` pour convertir en UTC à l'import.

### P7 — Bouton « Désactiver » sur son propre compte
Page Utilisateurs : pas de bouton Désactiver sur la ligne de l'utilisateur connecté (la protection serveur reste).

## 3. Page d'accueil, connexion et demande de compte

### 3.1. Constat actuel
Il n'existe **ni page d'accueil, ni création de compte publique**. La connexion est une fenêtre modale bloquante
posée sur l'application (tableau de bord vide visible derrière). À la déconnexion, la même modale se rouvre.
Le cahier des charges (SQ01, `Rapport/rapport-technique-auth.md`) réserve **strictement aux administrateurs** la
création des comptes.

### 3.2. Règle retenue (respect de SQ01)
Un nouvel utilisateur ne crée pas directement un compte actif : il **dépose une demande de compte**. Le compte
n'existe qu'après **approbation par un administrateur**, qui reste seul à créer les comptes. Le rôle attribué est
toujours `gestionnaire` ; aucun champ de rôle n'est accepté dans une demande publique.

### 3.3. Base de données
Table `demandes_compte` (dans `init_db`, `CREATE TABLE IF NOT EXISTS`) :
`id INTEGER PRIMARY KEY AUTOINCREMENT`, `nom TEXT NOT NULL`, `identifiant_connexion TEXT NOT NULL UNIQUE`,
`mot_de_passe_hash TEXT NOT NULL`, `motif TEXT`, `statut TEXT NOT NULL DEFAULT 'en_attente'
CHECK(statut IN ('en_attente','approuvee','rejetee'))`, `motif_rejet TEXT`,
`traite_par INTEGER REFERENCES utilisateurs(id)`, `traite_le DATETIME`, `utilisateur_id INTEGER REFERENCES
utilisateurs(id)`, `cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP`.
Aucune vue `robo.db` à créer pour cette table.

### 3.4. Backend (module 1 : `src/routes/auth.rs` et `src/routes/users.rs`)
| Endpoint | Accès | Contrat |
| :-- | :-- | :-- |
| `POST /api/auth/demandes-compte` | **Public** | Corps `{nom, identifiantConnexion, motDePasse, motif?}`. Mêmes validations que la création admin (identifiant 3-50 caractères autorisés, mot de passe ≥ 8). Un champ `role` éventuel est ignoré. Mot de passe haché en Argon2id. 201 `{id, statut: "en_attente", message}`. 409 si l'identifiant existe déjà dans `utilisateurs` **ou** dans une demande `en_attente`. 429 si 50 demandes ou plus sont déjà `en_attente` (protection contre le remplissage). |
| `GET /api/demandes-compte?statut=` | Administrateur | Liste sans `mot_de_passe_hash` : `id, nom, identifiantConnexion, motif, statut, motifRejet, traitePar (nom), traiteLe, creeLe`. |
| `PATCH /api/demandes-compte/{id}` | Administrateur | Corps `{decision: "approuvee" \| "rejetee", motifRejet?}` (motif obligatoire si rejet). Approbation : **dans une seule transaction**, création de l'utilisateur `gestionnaire` actif avec le hash de la demande, puis `statut`, `traite_par`, `traite_le`, `utilisateur_id`. 409 si déjà traitée ou si l'identifiant a été pris entre-temps. |

- `POST /api/utilisateurs` (création directe par un admin) refuse aussi un identifiant présent dans une demande `en_attente` (409).
- Connexion avec l'identifiant d'une demande non approuvée : **même 401 neutre** qu'un mauvais mot de passe
  (pas de distinction, pour ne pas révéler l'état d'une demande).
- Tests : demande publique 201 sans jeton ; `role: "administrateur"` dans le corps ignoré (le compte approuvé est
  gestionnaire) ; doublons 409 (utilisateur existant, demande en attente) ; 429 au-delà du plafond ; gestionnaire
  403 sur liste et décision ; approbation puis connexion réussie ; rejet sans motif 400 ; double décision 409 ;
  connexion refusée (401) tant que la demande est en attente.

### 3.5. Frontend
1. **Page d'accueil publique** : vue `#accueil` affichée sans session, l'application étant **masquée** (pas
   seulement recouverte). Contenu honnête et sans donnée API protégée : identité RoboAgri-Kin / UCC (logo
   `agri-kin.jpeg`), présentation courte du système (supervision des missions du robot, mesures d'humidité,
   recommandations validées par un gestionnaire, jamais d'arrosage automatique), deux actions :
   **« Se connecter »** et **« Demander un compte »**. Optionnel : état du service via `GET /api/health`.
2. **Connexion** : formulaire dans la page d'accueil (plus de modale bloquante sur l'application). Après succès :
   affichage de l'application sur le tableau de bord.
3. **Demande de compte** : formulaire (nom, identifiant, mot de passe, confirmation du mot de passe, motif
   facultatif) appelant `POST /api/auth/demandes-compte`. Message de succès explicite : « Votre demande a été
   transmise. Un administrateur doit l'approuver avant que vous puissiez vous connecter. » Erreurs 400/409/429
   affichées depuis le message serveur. Aucun choix de rôle.
4. **Déconnexion** : purge de l'état et du jeton, puis **retour à la page d'accueil** (et non à une modale).
5. **Session expirée** (401 hors connexion) : retour à la page d'accueil, formulaire de connexion ouvert, message
   « Session expirée, veuillez vous reconnecter ».
6. **Démarrage** : sans jeton → page d'accueil ; avec jeton → application (le jeton est validé par le premier
   appel API ; un 401 renvoie à l'accueil).
7. **Administration** : sur la page Utilisateurs, panneau « Demandes de compte en attente » (nom, identifiant,
   motif, date) avec « Approuver » et « Rejeter » (motif obligatoire), historique des demandes traitées, et
   rafraîchissement de la liste des utilisateurs après approbation. Pastille du nombre de demandes en attente sur
   l'entrée de menu Utilisateurs (administrateur seulement).
8. Navigation : aucun lien de l'application n'est accessible depuis l'accueil sans session ; le lien de la
   marque (`href="#dashboard"`) ne doit pas contourner l'accueil.
9. Contraintes inchangées : `textContent`/`createElement` (pas d'`innerHTML` avec des données serveur), dates via
   `parseServerDate`, `localStorage` limité au jeton, à l'utilisateur, aux préférences et à la page active.
   Mettre à jour le cache-busting `?v=`.

## 4. Validation obligatoire avant de rendre la main
```
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test                (42 existants + nouveaux, 100 % verts)
node --check script.js
```
Puis, sur une **copie** de `kin_agri_tech.db` (variable `DATABASE_URL`, jamais sur la base réelle pour les
scénarios d'écriture) : exécute d'abord `scripts/correction_fuseau_import_robo.py` sur la base réelle (une fois,
puis une seconde fois pour prouver l'idempotence), puis démarre le backend sur la copie et le frontend
(`python3 -m http.server 8787`) et vérifie dans le navigateur intégré :
- ouverture sans session → page d'accueil, application invisible ;
- demande de compte → message de succès ; connexion avec ce compte refusée ;
- connexion admin → pastille de demande, approbation → le nouveau gestionnaire se connecte ;
- rejet d'une seconde demande avec motif ;
- déconnexion → retour à l'accueil ; jeton expiré/invalide → accueil avec message ;
- tableau de bord : incidents ouverts, graphique des missions terminées, activités sans intervention annulée ;
- heures des données importées décalées d'une heure par rapport à avant la correction ;
- console sans erreur. **Arrête tous les serveurs** à la fin.

## 5. Livrables
1. `orchestration/contrats-api-phase2.md` complété par une section « Phase 3 » (exemples issus de vrais appels `curl`).
2. Dernier message : fichiers modifiés par dépôt ; point par point (P2 à P7, 3.3 à 3.5) fait ou non et pourquoi ;
   sortie résumée des commandes de validation (nombre exact de tests) ; journal du script de fuseau (deux
   exécutions) ; résultats des scénarios ; emplacement de la copie de base utilisée ; tout écart par rapport à ce
   prompt. Si une consigne est impossible ou contradictoire, arrête-toi sur ce point et dis-le au lieu d'improviser.
