# Contrats API — Phase 2 (RoboAgri-Kin)

Document destiné à la session frontend. Tous les exemples de requête/réponse ci-dessous sont **copiés
d'appels `curl` réels** (serveur lancé sur une copie de `kin_agri_tech.db` migrée, 2026-11-12).
Les valeurs de dates et d'identifiants sont celles de ces appels.

## Conventions générales

- Base URL : `http://127.0.0.1:8080`. Authentification : `Authorization: Bearer <token>` (token renvoyé par
  `POST /api/auth/login`). Rôles : `administrateur`, `gestionnaire` uniquement.
- Corps JSON, `Content-Type: application/json`.
- **Format d'erreur** (tous codes) : `{"succes": false, "statut": "erreur", "message": "<texte français>"}`.
- **Corps invalide sur les nouveaux PATCH** (champ manquant, mauvais type, valeur hors liste, texte vide) → **400**
  (jamais 422). JSON syntaxiquement cassé → 400 aussi (Axum).
- **Compte désactivé** : tout appel authentifié avec le jeton d'un compte devenu inactif → **401**
  (`"Compte désactivé ou introuvable : jeton refusé."`). Le frontend doit traiter ce 401 comme une déconnexion.
- **Dates** : les colonnes écrites par SQLite (`decideLe`, `resoluLe`, `derniereActivite`, dates importées) sont en
  **UTC**, format `"YYYY-MM-DD HH:MM:SS"` (sans `T` ni fuseau). `dateHeure` d'un arrosage créé via l'API est en
  RFC 3339 (`2026-11-12T08:23:25.464363+00:00`). Les deux formats coexistent : parser les deux.
- Aucun champ existant n'a été renommé ; seuls des champs ont été **ajoutés**.
- Jamais d'arrosage automatique : valider une recommandation n'a aucun effet physique et ne crée aucune intervention.

---

## 1. `GET /api/recommandations` (enrichi)

- Rôle : `administrateur` ou `gestionnaire`.
- Query optionnelle : `zone_id=<int>`, **`decision=en_attente|validee|rejetee`** (autre valeur → 400).
- Champs ajoutés : `decision`, `decidePar` (nom de l'utilisateur, `null` si en attente), `decideLe`, `commentaire`.

Requête : `GET /api/recommandations`

```json
[{"id":5,"mesureId":5,"zoneId":2,"zoneNom":"Zone B","parcelleNom":"Parcelle expérimentale","indiceRelatif":16.67,"seuilBas":30.0,"dateHeure":"2026-11-01 11:09:05","statutAction":"arrosage_recommande","decision":"en_attente","decidePar":null,"decideLe":null,"commentaire":null},
 {"id":2,"mesureId":2,"zoneId":2,"zoneNom":"Zone B","parcelleNom":"Parcelle expérimentale","indiceRelatif":11.11,"seuilBas":30.0,"dateHeure":"2026-11-02 08:12:05","statutAction":"arrosage_recommande","decision":"en_attente","decidePar":null,"decideLe":null,"commentaire":null}]
```

Requête : `GET /api/recommandations?decision=validee`

```json
[{"id":2,"mesureId":2,"zoneId":2,"zoneNom":"Zone B","parcelleNom":"Parcelle expérimentale","indiceRelatif":11.11,"seuilBas":30.0,"dateHeure":"2026-11-02 08:12:05","statutAction":"arrosage_recommande","decision":"validee","decidePar":"Administrateur Système","decideLe":"2026-11-12 08:23:24","commentaire":"Sol sec confirmé sur place"}]
```

Note : seules des lignes `statutAction = "arrosage_recommande"` existent en base (le moteur n'en crée pas d'autres).

## 2. `PATCH /api/recommandations/{id}` (nouveau)

- Rôle : `administrateur` ou `gestionnaire`.
- Corps : `{"decision": "validee" | "rejetee", "commentaire": "…"?}` (commentaire optionnel ; vide = `null`).
- Réponse 200 : la recommandation à jour (même forme que l'élément de la liste ci-dessus).
- Erreurs : **400** décision absente/invalide, ou ligne dont `statutAction != "arrosage_recommande"` ;
  **401** sans jeton ; **404** id inconnu ; **409** une décision a déjà été prise.

Requête : `PATCH /api/recommandations/2` — `{"decision":"validee","commentaire":"Sol sec confirmé sur place"}`

```json
HTTP 200
{"id":2,"mesureId":2,"zoneId":2,"zoneNom":"Zone B","parcelleNom":"Parcelle expérimentale","indiceRelatif":11.11,"seuilBas":30.0,"dateHeure":"2026-11-02 08:12:05","statutAction":"arrosage_recommande","decision":"validee","decidePar":"Administrateur Système","decideLe":"2026-11-12 08:23:24","commentaire":"Sol sec confirmé sur place"}
```

Erreurs réelles :

```json
PATCH /api/recommandations/2 {"decision":"rejetee"}        → HTTP 409
{"message":"La recommandation #2 a déjà fait l'objet d'une décision ('validee').","statut":"erreur","succes":false}
PATCH /api/recommandations/5 {"decision":"peut-etre"}      → HTTP 400
{"message":"Le champ 'decision' doit valoir 'validee' ou 'rejetee'.","statut":"erreur","succes":false}
PATCH /api/recommandations/999 {"decision":"validee"}      → HTTP 404
{"message":"Recommandation avec l'ID 999 introuvable.","statut":"erreur","succes":false}
```

## 3. `PATCH /api/incidents/{id}/resolution` (nouveau)

- Rôle : `administrateur` ou `gestionnaire`.
- Corps : `{"resolution": "texte non vide"}` (espaces seuls → 400).
- Réponse 200 : l'incident au format `JournalIncidentDto` (identique à un élément de `GET /api/rapports/incidents`).
- Erreurs : **400** texte absent/vide ; **404** id inconnu ; **409** incident déjà `resolu`.

Requête : `PATCH /api/incidents/1/resolution` — `{"resolution":"Obstacle retiré, parcours dégagé"}`

```json
HTTP 200
{"id":1,"missionId":1,"robotNom":"RoboAgri-01","typeIncident":"capteur_defaillant","description":"Valeur brute hors plage en zone C","horodatage":"2026-11-02 08:16:02","statut":"resolu","resolution":"Obstacle retiré, parcours dégagé","resoluLe":"2026-11-12 08:23:24"}
```

```json
2e appel identique → HTTP 409
{"message":"L'incident #1 est déjà résolu.","statut":"erreur","succes":false}
{"resolution":""} → HTTP 400
{"message":"Le texte de résolution ne peut pas être vide.","statut":"erreur","succes":false}
```

### 3 bis. `GET /api/rapports/incidents` (enrichi) — champs ajoutés `statut` (`"ouvert"`|`"resolu"`), `resolution`, `resoluLe`

```json
[{"id":2,"missionId":3,"robotNom":"RoboAgri-01","typeIncident":"communication_perdue","description":"Wi-Fi perdu : mission interrompue, zone B non visitée","horodatage":"2026-11-01 14:08:00","statut":"ouvert","resolution":null,"resoluLe":null}, …]
```

(L'export `GET /api/rapports/export` embarque les mêmes objets dans `incidents`. La partie CSV de l'export n'a pas changé.)

### 3 ter. `GET /api/missions/{id}` — `incidents[]` enrichi

⚠ Ce sous-objet **reste en snake_case** : champs existants inchangés (`mission_id`, `type_incident`…), champs ajoutés
**`statut`, `resolution`, `resolu_le`** (et non `resoluLe`, contrairement au journal ci-dessus).

```json
"incidents":[{"id":1,"mission_id":1,"type_incident":"capteur_defaillant","description":"Valeur brute hors plage en zone C","horodatage":"2026-11-02 08:16:02","statut":"resolu","resolution":"Obstacle retiré, parcours dégagé","resolu_le":"2026-11-12 08:23:24"}]
```

## 4. `PATCH /api/utilisateurs/{id}/statut` (nouveau)

- Rôle : **`administrateur` uniquement** (gestionnaire → 403).
- Corps : `{"actif": true | false}`.
- Réponse 200 : l'utilisateur à jour.
- Erreurs : **400** corps invalide (ex. `{"actif":"oui"}`) ; **403** non administrateur ; **404** id inconnu ;
  **409** auto-désactivation, ou désactivation du dernier administrateur actif.
- Effets : `POST /api/auth/login` d'un compte inactif → 401 avec **le même message** qu'un mauvais mot de passe
  (`"Identifiant de connexion ou mot de passe incorrect."`) ; le jeton d'un compte inactif → 401 (voir conventions).
  Réactiver (`actif:true`) rétablit login et jetons existants non expirés.

Requête : `PATCH /api/utilisateurs/2/statut` — `{"actif":false}`

```json
HTTP 200
{"id":2,"nom":"Gestionnaire Test","identifiantConnexion":"gest_test","role":"gestionnaire","actif":false}
```

```json
Avec un jeton gestionnaire → HTTP 403
{"message":"Accès refusé : Cette action est strictement réservée aux administrateurs.","statut":"erreur","succes":false}
PATCH /api/utilisateurs/1/statut {"actif":false} par l'admin 1 → HTTP 409
{"message":"Vous ne pouvez pas désactiver votre propre compte.","statut":"erreur","succes":false}
Login du compte inactif → HTTP 401
{"message":"Identifiant de connexion ou mot de passe incorrect.","statut":"erreur","succes":false}
GET /api/zones avec l'ancien jeton du compte inactif → HTTP 401
{"message":"Compte désactivé ou introuvable : jeton refusé.","statut":"erreur","succes":false}
```

### 4 bis. `GET /api/utilisateurs` — champ ajouté `actif` (booléen)

```json
[{"id":1,"nom":"Administrateur Système","identifiantConnexion":"admin","role":"administrateur","actif":true},{"id":2,"nom":"Gestionnaire Test","identifiantConnexion":"gest_test","role":"gestionnaire","actif":true}]
```

`PUT /api/utilisateurs/{id}` renvoie aussi `actif`. La réponse de `POST /api/utilisateurs` (création) est inchangée.

## 5. `PATCH /api/arrosages-manuels/{id}/annulation` (nouveau)

- Rôle : `administrateur` ou `gestionnaire` **auteur de l'intervention** ; tout autre gestionnaire → 403.
- Corps : `{"motif": "texte non vide"}`.
- Réponse 200 : l'intervention à jour (forme de `GET /api/arrosages-manuels`).
- Erreurs : **400** motif absent/vide ; **403** ni auteur ni admin ; **404** id inconnu ; **409** déjà annulée.
- Suppression logique : la ligne reste listée avec `statut = "annulee"`.

Requête : `PATCH /api/arrosages-manuels/2/annulation` (par son auteur) — `{"motif":"Erreur de saisie"}`

```json
HTTP 200
{"id":2,"zoneId":1,"zoneNom":"Zone A","parcelleNom":"Parcelle expérimentale","utilisateurId":2,"utilisateurNom":"Gestionnaire Test","dureeMinutes":10,"dateHeure":"2026-11-12T08:23:25.464363+00:00","statut":"annulee","motifAnnulation":"Erreur de saisie"}
```

```json
Un autre gestionnaire sur l'intervention 1 → HTTP 403
{"message":"Seuls l'auteur de l'intervention ou un administrateur peuvent l'annuler.","statut":"erreur","succes":false}
Rejeu → HTTP 409
{"message":"L'intervention #2 est déjà annulée.","statut":"erreur","succes":false}
```

### 5 bis. `GET /api/arrosages-manuels` (enrichi)

Champs `zoneNom`, `parcelleNom`, `utilisateurNom` **existaient déjà** ; ajoutés : `statut`
(`"enregistree"`|`"annulee"`) et `motifAnnulation` (`null` si non annulée). Les annulées restent dans la liste :
filtrer côté client si besoin.

```json
[{"id":1,"zoneId":3,"zoneNom":"Zone C","parcelleNom":"Parcelle expérimentale","utilisateurId":1,"utilisateurNom":"Administrateur Système","dureeMinutes":8,"dateHeure":"2026-11-01 15:00:00","statut":"enregistree","motifAnnulation":null}]
```

`POST /api/arrosages-manuels` est **inchangé** : sa réponse 201 ne contient toujours que
`{"id","zoneId","utilisateurId","dureeMinutes","dateHeure"}` (pas de `statut` — il vaut `enregistree`).

### 5 ter. `GET /api/rapports/synthese` — `totalArrosagesManuels` ne compte plus les annulées

Après annulation des 2 interventions du test :

```json
{"totalMissions":3,"missionsReussies":2,"totalMesures":7,"incidentsSignales":2,"totalParcelles":1,"totalZones":3,"totalRecommandations":2,"totalArrosagesManuels":0}
```

`incidentsSignales` compte tous les incidents (ouverts et résolus) ; `GET /api/rapports/export` (JSON) applique la même règle.

## 6. `GET /api/mesures` (enrichi)

Champs ajoutés `zoneNom`, `parcelleNom` ; **champs existants inchangés, en snake_case** (`indice_relatif`, `zone_id`…).
Filtres inchangés (`mission_id`, `zone_id`, `statut`). `GET /api/mesures/{id}` n'est **pas** enrichi.

Requête : `GET /api/mesures?zone_id=1` (extrait)

```json
[{"id":7,"version_schema":"1.0","type_evenement":"mesure_humidite","robot_id":1,"boot_id":"B3","numero_sequence":1,"mission_id":3,"etape_id":7,"zone_id":1,"capteur_id":"CP01","valeur_brute":2500.0,"indice_relatif":38.89,"statut":"valide","horodatage":"2026-11-01 14:04:00","zoneNom":"Zone A","parcelleNom":"Parcelle expérimentale"}, …]
```

## 7. `GET /api/missions` (enrichi)

Ajouts : `parcelleNom` (parcelle de la 1re étape, `null` si la mission n'a aucune étape) et `zones`
(tableau ordonné par étape de `{"zoneId","zoneNom"}`). `totalEtapes` conservé.

```json
[{"id":3,"robotId":1,"robotNom":"RoboAgri-01","utilisateurId":1,"utilisateurNom":"Administrateur Système","etat":"interrompue","dateCreation":"2026-11-01 13:50:00","totalEtapes":2,"parcelleNom":"Parcelle expérimentale","zones":[{"zoneId":1,"zoneNom":"Zone A"},{"zoneId":2,"zoneNom":"Zone B"}]}, …]
```

## 8. `POST /api/capteurs` (corrigé)

- Accepte désormais l'alias **`robotId`** (en plus de `robot`). Absent → robot 1 par défaut.
- Robot inexistant → **400** (au lieu d'une erreur de clé étrangère / repli silencieux).
- Les autres alias (`hardwareId`→`code`, `type`→`typeCapteur`) sont inchangés.

Requête : `{"code":"CAP-SMOKE","type":"Humidité du sol","robotId":2}`

```json
HTTP 201
{"id":5,"code":"CAP-SMOKE","typeCapteur":"Humidité du sol","robotId":2,"statut":"Connecté","dernierSignal":"Actif","creeLe":"2026-11-12T08:23:25.564459+00:00"}
```

```json
{"robotId":999} → HTTP 400
{"message":"Le robot avec l'ID 999 n'existe pas.","statut":"erreur","succes":false}
```

## 9. Statut de connexion robot — `GET /api/robot/status?robot_id=` et `GET /api/robots`

- Champ ajouté **`connecte`** (booléen) = `actif` ET `derniereActivite` à moins de **5 minutes** (UTC).
- `statutConnexion` vaut maintenant `"Connecté"`, `"Hors ligne"` (actif mais silencieux depuis ≥ 5 min) ou
  `"Inactif"` (`actif = false`). L'ancienne valeur `"Connecté (Nominal)"` n'existe plus.
- `actif` inchangé. `derniereActivite` est mise à jour à chaque `POST /api/robot/heartbeat`
  (y compris quand le heartbeat est refusé par un 409 sur mission déjà clôturée).
- `GET /api/robot/status` reste **sans authentification** (comme avant) ; `GET /api/robots` exige un jeton.

Avant heartbeat :

```json
GET /api/robot/status?robot_id=1
{"id":1,"nom":"RoboAgri-01","codeSerie":"ROBO-ESP32-K1N-001","actif":true,"connecte":false,"niveauBatterie":92,"dernierePosition":"Base d'amarrage","forceSignal":-68,"derniereActivite":"2026-11-12 05:44:24","statutConnexion":"Hors ligne"}
```

Après un heartbeat (`POST /api/robot/heartbeat {"robotId":1,"missionId":3,"etat":"en_cours"}` — a répondu 409 car la
mission 3 est déjà interrompue, mais la télémétrie a bien été rafraîchie) :

```json
{"id":1,"nom":"RoboAgri-01","codeSerie":"ROBO-ESP32-K1N-001","actif":true,"connecte":true,"niveauBatterie":92,"dernierePosition":"Base d'amarrage","forceSignal":-68,"derniereActivite":"2026-11-12 08:23:25","statutConnexion":"Connecté"}
```

## 10. Données de la base réelle après la phase 2

- Un seul robot « RoboAgri-01 » (id 1) porte les 3 missions et les 7 mesures ; le robot « RoboAgri-02 » (id 2) existe.
- Capteurs : `CP01`, `CP02` (robot 1). `CAP-001`/`CAP-002` supprimés.
- Recommandations : 2 lignes (ids 5 et 2), toutes `arrosage_recommande` / `en_attente`.
- Incidents 1 et 2 : `ouvert`. Intervention manuelle 1 : `enregistree`. Un seul utilisateur : `admin` (actif).

---

# Phase 3 — Points ouverts, page d'accueil et demandes de compte

Exemples issus de vrais appels `curl` (backend lancé sur une **copie** de `kin_agri_tech.db`,
`scratchpad/scenarios-phase3.db`, le 12/11/2026). Les jetons sont remplacés par `<jeton>`.
Toutes les dates restent en UTC (`YYYY-MM-DD HH:MM:SS`). Ajouts uniquement : aucun champ existant renommé.

## 11. `POST /api/auth/demandes-compte` (nouveau, **public**)

Corps `{nom, identifiantConnexion, motDePasse, motif?}`. Mêmes validations que `POST /api/utilisateurs`
(nom 2-100, identifiant 3-50 caractères `[A-Za-z0-9_.-]`, mot de passe ≥ 8) ; motif facultatif ≤ 500 caractères.
**Aucun champ de rôle n'est lu** : un `role` envoyé est ignoré, le compte approuvé est toujours `gestionnaire`.
Mot de passe haché en Argon2id dès la demande. Aucun compte n'est créé (SQ01).

```
POST /api/auth/demandes-compte
{"nom":"Curl Demandeur","identifiantConnexion":"curl_demo2","motDePasse":"…","motif":"Exemple de contrat","role":"administrateur"}
201 {"id":3,"message":"Votre demande a été transmise. Un administrateur doit l'approuver avant que vous puissiez vous connecter.","statut":"en_attente"}
```

| Cas | Statut | Message |
| :-- | :-- | :-- |
| Identifiant d'un utilisateur existant ou d'une demande `en_attente` | 409 | `Cet identifiant est déjà utilisé par un compte ou par une demande en attente.` |
| Identifiant d'une demande déjà **rejetée** (contrainte `UNIQUE` de la table) | 409 | `L'identifiant de connexion est déjà utilisé par un autre compte.` |
| Validation (ex. identifiant `"x"`) | 400 | `L'identifiant de connexion doit contenir entre 3 et 50 caractères.` |
| 50 demandes ou plus déjà `en_attente` | 429 | `Trop de demandes de compte sont en attente de traitement. Réessayez plus tard ou contactez un administrateur.` |

Connexion avec l'identifiant d'une demande non approuvée (en attente ou rejetée) : **401 neutre**, identique à un
mauvais mot de passe :

```
POST /api/auth/login {"identifiantConnexion":"curl_demo2","motDePasse":"…"}
401 {"message":"Identifiant de connexion ou mot de passe incorrect.","statut":"erreur","succes":false}
```

## 12. `GET /api/demandes-compte?statut=` (nouveau, administrateur)

`statut` facultatif : `en_attente` | `approuvee` | `rejetee` (autre valeur → 400). Tri : `id` décroissant.
Jamais de `mot_de_passe_hash`. `traitePar` = **nom** de l'administrateur ; `utilisateurId` = compte créé (ajout).
Gestionnaire → 403 ; sans jeton → 401.

```json
GET /api/demandes-compte?statut=en_attente
[{"id":3,"nom":"Curl Demandeur","identifiantConnexion":"curl_demo2","motif":"Exemple de contrat","statut":"en_attente","motifRejet":null,"traitePar":null,"traiteLe":null,"utilisateurId":null,"creeLe":"2026-11-12 09:05:12"}]
```

## 13. `PATCH /api/demandes-compte/{id}` (nouveau, administrateur)

Corps `{decision: "approuvee" | "rejetee", motifRejet?}`. Réponse : la demande mise à jour (même forme que §12).

- **Approbation**, dans une seule transaction : création d'un utilisateur `gestionnaire` actif avec le hash de la
  demande, puis `statut = 'approuvee'`, `traite_par`, `traite_le`, `utilisateur_id`.
- **Rejet** : `motifRejet` obligatoire (absent ou vide → 400), ≤ 500 caractères.
- 404 si la demande n'existe pas ; 400 si `decision` invalide ; 409 si déjà traitée ; 409 si l'identifiant a été
  attribué à un autre compte entre-temps (la transaction est annulée, la demande reste `en_attente`).

```
PATCH /api/demandes-compte/3 {"decision":"rejetee"}
400 {"message":"Le motif du rejet est obligatoire.", …}

PATCH /api/demandes-compte/3 {"decision":"approuvee"}
200 {"id":3,"nom":"Curl Demandeur","identifiantConnexion":"curl_demo2","motif":"Exemple de contrat","statut":"approuvee","motifRejet":null,"traitePar":"Administrateur Système","traiteLe":"2026-11-12 09:05:12","utilisateurId":3,"creeLe":"2026-11-12 09:05:12"}

PATCH /api/demandes-compte/3 {"decision":"approuvee"}
409 {"message":"Cette demande a déjà été traitée (statut : approuvee).", …}

POST /api/auth/login {"identifiantConnexion":"curl_demo2", …}
200 {…,"role":"gestionnaire","nom":"Curl Demandeur","identifiantConnexion":"curl_demo2","expiresEn":86400}

PATCH /api/demandes-compte/4 {"decision":"rejetee","motifRejet":"Demande de test curl"}
200 {"id":4,"nom":"Curl Rejet","identifiantConnexion":"curl_rejet2","motif":null,"statut":"rejetee","motifRejet":"Demande de test curl","traitePar":"Administrateur Système","traiteLe":"2026-11-12 09:05:13","utilisateurId":null,"creeLe":"2026-11-12 09:05:13"}
```

### 13 bis. `POST /api/utilisateurs` — nouveau cas 409

Identifiant réservé par une demande `en_attente` :
`409 {"message":"Une demande de compte en attente utilise déjà cet identifiant : approuvez-la ou rejetez-la.", …}`

## 14. Rôle lu en base (P4) — toutes les routes authentifiées

`AuthenticatedUser` lit `actif, role` dans `utilisateurs` à chaque appel et **remplace le rôle du jeton par celui de la
base**. Un administrateur rétrogradé en gestionnaire (`PUT /api/utilisateurs/{id} {"role":"gestionnaire"}`) reçoit
403 sur les routes administrateur avec son ancien jeton (test `admin_retrograde_perd_ses_droits_avec_son_ancien_jeton`).
Aucun changement de contrat JSON.

## 15. Rapports

### 15.1 `GET /api/rapports/synthese` — champ ajouté `incidentsOuverts` (P2)
Incidents `statut = 'ouvert'` ; `incidentsSignales` inchangé (tous les incidents).
```json
{"totalMissions":3,"missionsReussies":2,"totalMesures":7,"incidentsSignales":2,"incidentsOuverts":2,"totalParcelles":1,"totalZones":3,"totalRecommandations":2,"totalArrosagesManuels":1}
```

### 15.2 `GET /api/rapports/missions-mensuelles` — champ ajouté `terminees` (P5)
Missions `terminée` du mois ; `total` et `pourcentage` inchangés (pourcentage toujours calculé sur `total`).
Base vide : la valeur illustrative existante est reprise pour `total` **et** `terminees`.
```json
[…,{"mois":"2026-10","moisLabel":"Oct.","total":0,"terminees":0,"pourcentage":0},{"mois":"2026-11","moisLabel":"Nov.","total":3,"terminees":2,"pourcentage":15}]
```

### 15.3 `GET /api/rapports/activites-recentes` — interventions annulées exclues (P3)
La rubrique `arrosage` ne reprend que les interventions `statut != 'annulee'`. Forme inchangée.

## 16. Fuseau horaire des données importées de `robo.db` (P6)

- Hypothèse : horodatages `robo.db` = heure locale de Kinshasa (WAT, UTC+1, sans heure d'été). Aucune donnée de
  `robo.db` n'indique un autre fuseau (aucun suffixe `Z`/`+hh:mm`, aucune mention UTC).
- `scripts/correction_fuseau_import_robo.py` appliqué **une fois** à `kin_agri_tech.db` : 24 valeurs reculées d'une heure
  (missions 6, mesures 7, recommandations 2, incidents 2, arrosages_manuels 1, seuils 3, historique_seuils 3).
  Marqueur `correction_fuseau_import_robo` dans `migrations_appliquees(nom, applique_le)` ; seconde exécution : aucune
  modification.
- `scripts/import_robo_db_reference.py` convertit désormais en UTC à l'import et pose le même marqueur.
- Exemple : mesure 1 `horodatage` `2026-11-02 08:08:00` → `2026-11-02 07:08:00` (affichée 02/11/2026 08:08 à Kinshasa).

## 17. Données de la base réelle après la phase 3

`kin_agri_tech.db` : seule la correction de fuseau (§16) a été appliquée. La table `demandes_compte` sera créée au
prochain démarrage du backend (`init_db`). Les demandes et comptes de test (`curl_demo`, `curl_demo2`, `curl_rejet`,
`curl_rejet2`, scénarios navigateur) n'existent que dans la copie `scenarios-phase3.db`.

---

# Phase 5 — Référentiel, capteurs détaillés et prise de mesure

Exemples issus de vrais appels `curl` (backend lancé sur une **copie** de `kin_agri_tech.db`,
`scratchpad/base-session5.db`, port 8095, le 12/11/2026 vers 23 h UTC). Jetons remplacés par `<jeton>`. Ajouts
uniquement : aucun champ existant renommé ni retiré. Modèle de données : `orchestration/schema-prise-de-mesure.md`.
Corps invalide (mauvais type, champ manquant) sur les routes ci-dessous → **400** (jamais 422).

| Route | Droits | Statut |
| :-- | :-- | :-- |
| `PUT /api/parcelles/{id}` | **administrateur** (gestionnaire → 403) | modifié (droits, 400 au lieu de 422) |
| `PUT /api/zones/{id}` | **administrateur** (gestionnaire → 403) | modifié (droits, 400 au lieu de 422) |
| `DELETE /api/zones/{id}` | administrateur | **nouveau** |
| `GET /api/capteurs` | authentifié | enrichi (champs détaillés) |
| `GET /api/capteurs/{id}` | authentifié (les deux rôles) | **nouveau** (fiche) |
| `POST /api/capteurs` | **administrateur** (gestionnaire → 403) | modifié (droits, champs détaillés, 400) |
| `PUT /api/capteurs/{id}` | administrateur | **nouveau** |
| `GET /api/mesures` | authentifié | enrichi (`capteurRef`, `capteurCode`, `capteurLibelle`) |
| `POST /api/robot/events` | clé robot | **contrat inchangé** ; `capteur_ref` résolu en base |

## 18. `PUT /api/parcelles/{id}` — administrateur

Corps `{nom?, localisation?}` (inchangé). 404 parcelle absente ; 400 nom hors 2-100 caractères ou localisation vide.

```
PUT /api/parcelles/1 {"nom":"Parcelle expérimentale","localisation":"Kinshasa"}
200 {"id":1,"nom":"Parcelle expérimentale","localisation":"Kinshasa"}
```

Gestionnaire : `403 {"message":"Accès refusé : Cette action est strictement réservée aux administrateurs.", …}`.

## 19. `PUT /api/zones/{id}` — administrateur

Corps `{nom?, localisation?, ordreParcours?, parcelleId?, cultureId?}` (inchangé ; réponse `Zone` en snake_case
comme avant). 404 zone absente ; 400 validation ou parcelle/culture inexistante ; **409** ordre déjà pris dans la
parcelle (`UNIQUE(parcelle_id, ordre_parcours)`).

```
PUT /api/zones/2 {"ordreParcours":1,"parcelleId":1}
409 {"message":"L'ordre de parcours 1 est déjà assigné à une autre zone dans la parcelle 1.","statut":"erreur","succes":false}

PUT /api/zones/2 {"nom":"Zone B","localisation":"Bordure ouest","ordreParcours":2,"parcelleId":1,"cultureId":2}
200 {"id":2,"nom":"Zone B","ordre_parcours":2,"parcelle_id":1,"culture_id":2,"localisation":"Bordure ouest"}
```

## 20. `DELETE /api/zones/{id}` (nouveau, administrateur)

Supprime **uniquement une zone vierge** : 204 sans corps. Sa ligne de `seuils` (configuration) est supprimée avec
elle, dans la même transaction. **409** dès que la zone a au moins une ligne dans : `mesures`, `etape_missions`,
`recommandations`, incidents liés (mission passant par la zone, ou incident de mesure `[… - Zone #id]`),
`arrosages_manuels` (y compris annulés), `historique_seuils`, ou des **capteurs affectés** (`capteurs.zone_id`).
Le message énumère les compteurs. 404 zone absente ; 403 gestionnaire.

```
DELETE /api/zones/1
409 {"message":"Suppression refusée : la zone « Zone A » possède un historique (3 mesure(s), 3 étape(s) de mission, 2 incident(s), 1 modification(s) de seuils journalisée(s)). L'historique n'est jamais effacé ; seule une zone vierge peut être supprimée.","statut":"erreur","succes":false}
```

## 21. Capteurs détaillés

Champs ajoutés à la représentation d'un capteur (tous `null` tant qu'ils ne sont pas renseignés) :
`libelle`, `modele`, `fabricant`, `numeroSerie`, `uniteMesure`, `plageMin`, `plageMax`, `precisionMesure`,
`dateInstallation`, `dateDernierEtalonnage` (`AAAA-MM-JJ`), `zoneId`, `zoneNom` (lecture seule), `remarques`,
`misAJourLe` (UTC, lecture seule).

### 21.1 `POST /api/capteurs` — administrateur

Corps : `code` (alias `hardwareId`, obligatoire, ≤ 40), `typeCapteur` (alias `type`, obligatoire, ≤ 60),
`robotId` (alias `robot`, défaut 1), `statut?` (défaut `Connecté`), puis les champs détaillés ci-dessus (facultatifs).
Validation → 400 : robot ou zone inexistant, `uniteMesure` transmise mais vide, `plageMin >= plageMax`, précision
négative, date invalide, `dateDernierEtalonnage` antérieure à `dateInstallation`, textes trop longs (libellé, modèle,
fabricant, n° de série ≤ 100 ; unité ≤ 20 ; remarques ≤ 500). Code déjà utilisé → **409**. Les mesures déjà reçues
sous ce code sont rattachées au nouveau capteur.

```
POST /api/capteurs {"code":"CAP-S5-02","typeCapteur":"Distance / obstacle","robotId":1,"libelle":"Ultrason avant","uniteMesure":"cm","plageMin":2,"plageMax":400,"precisionMesure":0.3,"dateInstallation":"2026-10-01"}
201 {"id":6,"code":"CAP-S5-02","typeCapteur":"Distance / obstacle","robotId":1,"statut":"Connecté","dernierSignal":"Actif","creeLe":"2026-11-12 22:59:28","libelle":"Ultrason avant","modele":null,"fabricant":null,"numeroSerie":null,"uniteMesure":"cm","plageMin":2.0,"plageMax":400.0,"precisionMesure":0.3,"dateInstallation":"2026-10-01","dateDernierEtalonnage":null,"zoneId":null,"zoneNom":null,"remarques":null,"misAJourLe":null}

POST /api/capteurs {"code":"CAP-S5-02","typeCapteur":"Distance / obstacle"}
409 {"message":"Un capteur avec l'identifiant 'CAP-S5-02' existe déjà.", …}

POST /api/capteurs {"code":"CAP-S5-03","typeCapteur":"Distance / obstacle","plageMin":10,"plageMax":5}
400 {"message":"La plage de mesure est invalide : le minimum doit être strictement inférieur au maximum.", …}

POST /api/capteurs {"code":"CAP-S5-03","typeCapteur":"Distance / obstacle","uniteMesure":" "}
400 {"message":"L'unité de mesure ne peut pas être vide lorsqu'elle est indiquée.", …}
```

Note : `creeLe` d'un capteur créé est désormais relu en base (UTC `YYYY-MM-DD HH:MM:SS`) au lieu d'un RFC 3339
calculé côté serveur ; les deux formats sont déjà gérés par `parseServerDate`.

### 21.2 `GET /api/capteurs/{id}` (nouveau, fiche)

Capteur + `robotNom`, `nombreMesures` (mesures rattachées par `capteur_ref`), `derniereMesure` (horodatage max).
404 si absent.

```
GET /api/capteurs/3
200 {"id":3,"code":"CP01","typeCapteur":"Humidité du sol","robotId":1,"statut":"Connecté","dernierSignal":"Actif","creeLe":"2026-11-12 05:45:24","libelle":null,"modele":null,"fabricant":null,"numeroSerie":null,"uniteMesure":null,"plageMin":null,"plageMax":null,"precisionMesure":null,"dateInstallation":null,"dateDernierEtalonnage":null,"zoneId":null,"zoneNom":null,"remarques":null,"misAJourLe":null,"robotNom":"RoboAgri-01","nombreMesures":7,"derniereMesure":"2026-11-02 07:16:00"}

GET /api/capteurs/999
404 {"message":"Capteur avec l'ID 999 introuvable.", …}
```

### 21.3 `PUT /api/capteurs/{id}` (nouveau, administrateur)

**Remplacement complet** des champs modifiables : `typeCapteur` et `robotId` obligatoires ; `statut` absent →
inchangé ; chaque champ détaillé absent → remis à `null`. Le **code n'est pas modifiable** : `code` facultatif,
mais s'il est transmis il doit être identique (sinon 400). Mêmes validations que la création ; 404 si absent.

```
PUT /api/capteurs/3 {"code":"CP01","typeCapteur":"Humidité du sol","robotId":1,"libelle":"Sonde capacitive principale","uniteMesure":"ADC (0-4095)","plageMin":0,"plageMax":4095,"dateDernierEtalonnage":"2026-11-01"}
200 {"id":3,"code":"CP01",…,"libelle":"Sonde capacitive principale",…,"uniteMesure":"ADC (0-4095)","plageMin":0.0,"plageMax":4095.0,…,"dateDernierEtalonnage":"2026-11-01",…,"misAJourLe":"2026-11-12 22:59:28"}

PUT /api/capteurs/3 {"code":"CP09","typeCapteur":"Humidité du sol","robotId":1}
400 {"message":"Le code d'un capteur n'est pas modifiable : il relie les mesures reçues au capteur.", …}
```

## 22. Rattachement mesure → capteur

- `POST /api/robot/events` : **charge utile et réponses inchangées**. Le texte `capteurId`/`capteur_id` reste stocké
  tel quel ; `capteur_ref` = id du capteur dont `code` est exactement ce texte (espaces de bord ignorés), sinon
  `NULL` (mesure acceptée).
- `GET /api/mesures` : champs ajoutés `capteurRef`, `capteurCode`, `capteurLibelle` (`null` sans rattachement).
  `GET /api/mesures/{id}` n'est pas enrichi (comme en phase 2).

```
POST /api/robot/events {…,"robotId":2,"missionId":3,"zoneId":2,"capteurId":"CAP-S5-01","numeroSequence":901,…}
201 {"succes":true,"acquittement":true,"message":"Mesure valide enregistrée avec succès.","statut":"enregistre","mesureId":8,"doublon":false,"qualite":"valide"}
POST /api/robot/events {…,"capteurId":"SONDE-X","numeroSequence":902,…}
201 {…,"mesureId":9,…}

GET /api/mesures?zone_id=2 (extrait)
{"id":9,…,"capteur_id":"SONDE-X",…,"zoneNom":"Zone B","parcelleNom":"Parcelle expérimentale","capteurRef":null,"capteurCode":null,"capteurLibelle":null}
{"id":8,…,"capteur_id":"CAP-S5-01",…,"capteurRef":5,"capteurCode":"CAP-S5-01","capteurLibelle":"Sonde capacitive Zone B"}
```

## 23. Migration et données réelles

- `migrate_schema` ajoute, si absentes (`pragma_table_info`), 13 colonnes à `capteurs` et `capteur_ref` à `mesures`,
  crée `idx_mesures_capteur_ref`, puis rattache les mesures non rattachées (idempotent, rejoué à chaque démarrage).
- Copie de `kin_agri_tech.db` migrée : les 7 mesures `CP01` sont rattachées au capteur id 3 ; `integrity_check` ok,
  `foreign_key_check` vide, les 14 vues de compatibilité interrogeables ; seconde exécution sans aucune modification.
- `kin_agri_tech.db` elle-même n'a pas été modifiée : la migration s'appliquera au prochain démarrage du backend.
