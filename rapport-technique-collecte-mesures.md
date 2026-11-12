# Rapport Technique : Module de Collecte des Mesures et Contrat ESP32 (SQ12, SQ14, SQ16 & CO02)

**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception technique, l'implémentation et les mécanismes de résilience du **Module de Collecte des Mesures et Contrat ESP32** du projet **RoboAgri-Kin**, basé sur les diagrammes de séquence **SQ12** (Transmission des mesures), **SQ14** (Gestion des doublons et conflits) et **SQ16** (Gestion des mesures invalides et défaillances de capteurs), en alignement avec le composant **CO02**.

Ce module constitue le point d'ingestion critique de la télémétrie agronomique. Il reçoit les mesures d'humidité du sol relevées sur le terrain par le microcontrôleur ESP32, garantit leur intégrité face aux aléas du réseau sans fil (Wi-Fi agricole à portée variable), filtre les retransmissions intempestives et consigne les anomalies techniques au sein d'une transaction atomique.

---

## 2. Contrat d'Interface et Protocole de Communication (SQ12)

### 2.1. Sécurité au Niveau Transport et Authentification par Clé Secrète
Le robot autonome initie des requêtes `POST /api/robot/events` sur le réseau local de l'exploitation.
- **Authentification d'équipement** : Chaque requête doit présenter la clé secrète partagée via l'en-tête HTTP dédié `X-Robot-Key` (ou `Authorization: Bearer <clé>`).
- **Extracteur Axum `RobotToken`** : La validation s'opère au niveau de l'extracteur. Toute requête non autorisée est immédiatement refoulée avec le code HTTP `401 Unauthorized`.

### 2.2. Format du Payload de Télémétrie (`MesurePayload`)
Conformément à la spécification (Section 4.C), le payload JSON inclut :
```json
{
  "versionSchema": "1.0",
  "typeEvenement": "mesure_humidite",
  "robotId": 1,
  "bootId": "esp32-boot-7a8f9c",
  "missionId": 10,
  "etapeId": 2,
  "zoneId": 4,
  "capteurId": "sonde_capacitive_1",
  "numeroSequence": 42,
  "valeurBrute": 612.4,
  "indiceRelatif": 54.8,
  "statut": "valide",
  "statutSonde": "ok",
  "horodatage": "2026-11-01T20:25:00Z"
}
```

---

## 3. Robustesse Face aux Coupures Réseau et Filtrage des Doublons (SQ14)

En environnement agricole extérieur, les déconnexions transitoires et les pertes de paquets sont fréquentes. Le problème classique survient lorsque :
1. L'ESP32 envoie la mesure au backend.
2. Le backend traite et enregistre la mesure.
3. Le paquet réseau d'acquittement (`ACK 201 Created`) est perdu ou corrompu sur le lien Wi-Fi.
4. L'ESP32 déclenche un mécanisme de réémission (*retry*).

### 3.1. Le Triptyque d'Unicité : `(robot_id, boot_id, sequence_number)`
Pour garantir l'idempotence stricte, chaque mesure est identifiée de façon unique par :
- `robot_id` : L'identifiant immuable du robot.
- `boot_id` : Un identifiant de session généré à chaque démarrage de l'ESP32 (évite les collisions de numéros de séquence après redémarrage matériel).
- `numero_sequence` : Un compteur incrémental géré en mémoire par le microcontrôleur.

```sql
UNIQUE(robot_id, boot_id, numero_sequence)
```

### 3.2. Traitement Différencié : Doublon Idempotent vs Conflit Contradictoire

```mermaid
flowchart TD
    Req["POST /api/robot/events"] --> CheckAuth{"Clé secrète X-Robot-Key valide ?"}
    CheckAuth -- Non --> R401["401 Unauthorized"]
    CheckAuth -- Oui --> SearchTrip{"Triptyque (robot, boot, seq)\ndéjà en base ?"}
    
    SearchTrip -- Oui --> CompData{"Données strictement\nidentiques ?"}
    CompData -- Oui (Doublon Wi-Fi) --> R200["200 OK\n(Acquittement renvoyé sans réécriture)"]
    CompData -- Non (Données divergentes) --> R409["409 Conflict\n(Conflit anti-doublon)"]
    
    SearchTrip -- Non --> EvalQual{"Évaluation Qualité\n(0 <= Indice <= 100% et Sonde OK)"}
    EvalQual -- Valide --> TxValid["Transaction SQLx :\n1. Insert mesure (statut='valide')"]
    EvalQual -- Invalide --> TxInval["Transaction SQLx :\n1. Insert mesure (statut='invalide')\n2. Insert incident technique"]
    
    TxValid --> R201["201 Created (Acquittement)"]
    TxInval --> R201
```

- **Doublon Réseau Idempotent** : Si la mesure reçue possède exactement les mêmes valeurs que la mesure déjà enregistrée, le serveur répond immédiatement `200 OK` avec le même acquittement (`"statut": "deja_traite", "doublon": true`) **sans réécrire la base ni relancer les règles métiers**.
- **Message Contradictoire** : Si le triptyque existe déjà mais que les données (valeur, zone ou mission) diffèrent, le backend rejette formellement la requête avec un code HTTP `409 Conflict`, protégeant la base contre les corruptions de mémoire de l'ESP32.

---

## 4. Métrologie, Validation et Qualité des Données (SQ16)

Le backend valide la conformité métrologique avant d'autoriser l'utilisation de la mesure :
1. **Contrôle du Domaine Physique** : L'indice relatif d'humidité doit obligatoirement être borné entre `0.0` et `100.0 %`. Une valeur hors plage entraîne un marquage immédiat `statut = "invalide"`.
2. **Diagnostic Matériel de la Sonde** : Si l'en-tête ou le champ `statutSonde` indique un état dégradé (`defectueuse`, `hors_domaine`, `perimee`, `sans_etalonnage`), la mesure est disqualifiée.

---

## 5. Atomicité des Transactions SQLx

Conformément à la règle SQ16, chaque mesure et ses effets de bord doivent être scellés dans une seule et même transaction avant d'émettre l'acquittement au robot :

```rust
let mut tx = state.pool.begin().await?;

// 1. Enregistrement de la mesure
sqlx::query("INSERT INTO mesures (...) VALUES (...)")
    .execute(&mut *tx)
    .await?;

// 2. Si invalide : création de l'incident technique dans la même transaction
if !est_valide {
    sqlx::query("INSERT INTO incidents (mission_id, type_incident, description) VALUES (...)")
        .execute(&mut *tx)
        .await?;
}

// 3. Validation atomique
tx.commit().await?;
```

Cette atomicité garantit qu'il est impossible d'avoir une mesure invalide sans incident associé en base, même en cas de crash serveur soudain au moment de l'ingestion.

---

## 6. Validation et Tests d'Intégration

Les tests automatisés dans [`tests/mesure_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/mesure_tests.rs) couvrent l'intégralité des exigences :

1. **`test_authentification_robot_par_cle_secrete`** : Vérifie le rejet 401 sans clé ou avec mauvaise clé, et l'acceptation avec la clé partagée.
2. **`test_collecte_nominale_et_anti_doublon_idempotent`** : Vérifie l'enregistrement initial (201 Created), la gestion du doublon retransmis (200 OK, même acquittement sans duplication), et l'unicité effective en base.
3. **`test_conflit_sur_message_contradictoire`** : Vérifie le rejet 409 Conflict en cas de valeurs divergentes sur un triptyque existant.
4. **`test_mesure_invalide_creation_immediate_incident_atomique`** : Vérifie la conversion en `invalide` d'une mesure hors domaine et l'insertion conjointe de l'incident technique sous transaction atomique.

**Bilan d'exécution du projet :**
```text
tests/mesure_tests.rs      : 4 passed, 0 failed
tests/mission_tests.rs     : 5 passed, 0 failed
tests/agriculture_tests.rs : 5 passed, 0 failed
tests/auth_tests.rs        : 7 passed, 0 failed
Total                      : 21 passed, 0 failed (100% de réussite)
```

---

## 7. Conclusion
Le module d'ingestion et de collecte des mesures est opérationnel et hautement résilient. Il respecte fidèlement les séquences SQ12, SQ14 et SQ16, fournissant une base de données nettoyée, certifiée et dédupliquée pour le futur module d'irrigation et de décision (Module 5).
