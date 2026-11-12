# Schéma de la prise de mesure — révision Phase 5

Document écrit **avant** l'implémentation (session 5). Il décrit le modèle de données de la prise de mesure,
la révision appliquée et son impact. Le contrat ESP32 (`POST /api/robot/events`) n'est pas modifié.

## 1. Avant (phases 1 à 4)

```
robots 1 ──< capteurs            (capteurs.robot_id NOT NULL)
robots 1 ──< mesures             (mesures.robot_id)
missions 1 ──< etape_missions >── 1 zones
mesures >── missions, etape_missions (NULL possible), zones
mesures.capteur_id TEXT NOT NULL  ← texte libre envoyé par l'ESP32 (« CP01 », défaut « sonde_capacitive_1 »),
                                    sans aucun lien avec la table capteurs
```

Conséquences :

- impossible de savoir, en base, quel capteur de l'inventaire a produit une mesure (le texte peut correspondre à
  `capteurs.code` par convention, sans garantie) ;
- un capteur n'est rattaché qu'à un robot : aucune information sur l'endroit où il mesure ni sur ses
  caractéristiques (unité, plage, étalonnage).

## 2. Après (phase 5)

```mermaid
erDiagram
    ROBOTS ||--o{ CAPTEURS : "porte (robot_id)"
    ZONES |o--o{ CAPTEURS : "affectation facultative (zone_id)"
    ROBOTS ||--o{ MESURES : "émet (robot_id)"
    MISSIONS ||--o{ ETAPE_MISSIONS : "se décompose en"
    ZONES ||--o{ ETAPE_MISSIONS : "visitée par"
    ETAPE_MISSIONS |o--o{ MESURES : "produit (etape_id, NULL possible)"
    ZONES ||--o{ MESURES : "concerne (zone_id)"
    CAPTEURS |o--o{ MESURES : "rattachement résolu (capteur_ref, NULL possible)"
    MESURES ||--o{ RECOMMANDATIONS : "valide et sous le seuil bas"
    MISSIONS ||--o{ INCIDENTS : "mesure invalide"

    MESURES {
        int id PK
        text capteur_id "texte reçu de l'ESP32 (inchangé)"
        int capteur_ref FK "NOUVEAU : capteurs.id ou NULL"
        real valeur_brute
        real indice_relatif
        text statut "valide | invalide"
    }
    CAPTEURS {
        int id PK
        text code UK "comparé à mesures.capteur_id"
        text type_capteur
        int robot_id FK
        int zone_id FK "NOUVEAU, facultatif"
        text unite_mesure "NOUVEAU"
        real plage_min "NOUVEAU"
        real plage_max "NOUVEAU"
    }
```

### 2.1 Colonne `mesures.capteur_ref`

- `capteur_ref INTEGER NULL REFERENCES capteurs(id)`, ajoutée par `migrate_schema` (`ALTER TABLE ADD COLUMN`
  seulement si `pragma_table_info('mesures')` ne la contient pas), index `idx_mesures_capteur_ref`.
- **À l'insertion** (`POST /api/robot/events`) : `capteur_ref = (SELECT id FROM capteurs WHERE code = TRIM(?))`
  avec le texte reçu. Correspondance **exacte** (sensible à la casse, espaces de bord ignorés) : les codes sont
  uniques et sensibles à la casse en base, une comparaison insensible pourrait devenir ambiguë.
  Aucun capteur correspondant → la mesure est **acceptée** et `capteur_ref` reste `NULL` (aucun nouveau cas
  d'erreur pour l'ESP32).
- `capteur_id` (texte) est **toujours stocké tel que reçu** : la colonne reste la trace brute du message.
- **Rattrapage idempotent** à chaque démarrage (`init_db`) :
  `UPDATE mesures SET capteur_ref = (SELECT c.id FROM capteurs c WHERE c.code = TRIM(mesures.capteur_id))
   WHERE capteur_ref IS NULL AND EXISTS (…même condition…)`.
  Il ne touche que les lignes encore non rattachées : rejoué, il ne modifie rien. Effet voulu : une mesure reçue
  avant l'enregistrement de son capteur dans l'inventaire est rattachée dès le démarrage suivant.
- Le **code d'un capteur n'est pas modifiable** (`PUT /api/capteurs/{id}` refuse un changement de code) : le
  rattachement texte → capteur reste donc stable.

### 2.2 Capteurs détaillés

Colonnes ajoutées à `capteurs` (toutes nullables, sans valeur par défaut, donc compatibles avec
`ALTER TABLE ADD COLUMN`) : `libelle`, `modele`, `fabricant`, `numero_serie`, `unite_mesure`, `plage_min`,
`plage_max`, `precision_mesure`, `date_installation`, `date_dernier_etalonnage`,
`zone_id REFERENCES zones(id)`, `remarques`, `mis_a_jour_le`.

Justification : ce sont les informations nécessaires pour interpréter une valeur brute (unité, plage, précision),
pour savoir si le capteur est encore fiable (date du dernier étalonnage, en lien avec la page Étalonnage et les
statuts de sonde `perimee` / `sans_etalonnage` déjà reconnus par le backend), pour l'identifier physiquement lors
d'une maintenance (fabricant, modèle, numéro de série, date d'installation) et pour savoir où il mesure (zone
d'affectation facultative : un capteur embarqué sur le robot n'a pas de zone fixe).

## 3. Chaîne de traitement d'une mesure (exacte par rapport au code)

1. Le robot (ESP32) exécute la mission reçue par `GET /api/robot/mission` et s'arrête à chaque étape (zone).
2. Il envoie `POST /api/robot/events` : robot, mission, étape, zone, texte `capteurId`, `valeurBrute`,
   `indiceRelatif`, `statut`, `statutSonde` facultatif.
3. Anti-doublon sur (robot, boot, séquence) : message identique → acquittement sans réécriture ; différent → 409.
4. Contrôle de validité (`MesurePayload::evaluer_qualite`) — la mesure est **invalide** si :
   indice relatif < 0 ou > 100, ou valeur brute < 0 ; ou `statutSonde` ∈ {`defectueuse`, `hors_domaine`,
   `perimee`, `sans_etalonnage`} ; ou `statut` envoyé = `invalide`.
5. Enregistrement de la mesure (avec `capteur_ref` résolu) dans une transaction.
6. Mesure valide : seuils de la zone (table `seuils`, sinon 30 / 70) ; indice < seuil bas → recommandation
   `arrosage_recommande` en attente ; entre les seuils ou au-dessus du seuil haut → aucune action.
   Mesure invalide → **incident seul** (`mesure_hors_domaine` ou `capteur_defectueux`), jamais de recommandation.
7. Décision humaine : un utilisateur valide ou rejette la recommandation ; **aucun arrosage automatique** ;
   l'intervention réelle est saisie à part (Irrigation et interventions).

## 4. Impact sur les vues de compatibilité `robo.db`

- Aucune vue n'est modifiée. Elles nomment explicitement leurs colonnes : l'ajout de colonnes à `capteurs` et
  `mesures` ne les invalide pas.
- `MESURE.codeCapteur` reste `mesures.capteur_id` (texte reçu), ce qui correspond déjà à `capteurs.code` quand le
  rattachement existe ; `CAPTEUR` reste inchangée (les détails ajoutés n'existent pas dans le MCD de référence).
- Vérification : `SELECT COUNT(*)` sur chacune des 14 vues après migration (voir rapport de session 5).
