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
