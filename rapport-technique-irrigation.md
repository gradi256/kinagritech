# Rapport Technique : Module d'Irrigation et de Décision (SQ02, SQ03, SQ09, SQ13 & CO02)

**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception technique, l'implémentation et les garanties de sécurité du **Module d'Irrigation et de Décision** du projet **RoboAgri-Kin**, basé sur les diagrammes de séquence **SQ02** (Décision d'irrigation), **SQ03** (Cas d'humidité suffisante ou optimale), **SQ09** (Gestion et historique des seuils) et **SQ13** (Consignation des arrosages manuels), en conformité avec le composant **CO02**.

Ce module constitue le moteur d'aide à la décision agronomique. Il évalue en temps réel chaque mesure d'humidité valide reçue du robot ESP32, applique une règle de décision à trois cas nominaux, garantit une sécurité absolue en interdisant toute recommandation en cas de données invalides, et assure la traçabilité des seuils et des arrosages manuels.

---

## 2. Algorithme de Décision Métier et Sécurité

### 2.1. Les Trois Cas Obligatoires
Dès qu'une mesure valide est collectée pour une zone, le backend compare l'indice relatif d'humidité ($H_{rel}$) aux seuils paramétrés pour cette zone (ou aux seuils standard $S_{bas} = 30.0\%$, $S_{haut} = 70.0\%$ par défaut) :

$$\begin{cases}
H_{rel} < S_{bas} & \implies \text{\textbf{Cas 1 : Humidité insuffisante}} \longrightarrow \text{Enregistrement d'une recommandation d'arrosage} \\
S_{bas} \le H_{rel} \le S_{haut} & \implies \text{\textbf{Cas 2 : Humidité optimale}} \longrightarrow \text{Aucune intervention requise} \\
H_{rel} > S_{haut} & \implies \text{\textbf{Cas 3 : Humidité suffisante}} \longrightarrow \text{Arrosage non nécessaire}
\end{cases}$$

```mermaid
flowchart TD
    Mesure["Mesure reçue de l'ESP32"] --> ValCheck{"Mesure valide &\ncapteur fonctionnel ?"}
    
    ValCheck -- Non (Défaillant / Hors Domaine) --> SecRule["SÉCURITÉ MÉTIER :\n1. Interdiction ABSOLUE de recommander l'arrosage\n2. Création immédiate d'un incident technique"]
    
    ValCheck -- Oui --> FetchSeuil["Lecture des seuils de la zone\n(ou défaut : 30% / 70%)"]
    FetchSeuil --> Eval{"Comparaison\nIndice vs Seuils"}
    
    Eval -- "Indice < Seuil Bas (< 30%)" --> Cas1["Cas 1 : Humidité insuffisante\n-> Insertion Recommandation d'Arrosage"]
    Eval -- "30% <= Indice <= 70%" --> Cas2["Cas 2 : Humidité optimale\n-> Aucune intervention requise"]
    Eval -- "Indice > Seuil Haut (> 70%)" --> Cas3["Cas 3 : Humidité suffisante\n-> Arrosage non nécessaire"]
```

### 2.2. Sécurité Métier : Interdiction d'Arrosage sur Données Corrompues (SQ16 / SQ13)
Dans un système d'irrigation agricole de précision :
> **Un faux positif (recommander un arrosage basé sur une sonde défectueuse qui renvoie 0% par erreur) entraînerait une sur-irrigation destructrice (asphyxie racinaire, pourrissement des cultures et gaspillage massif d'eau).**

Par conséquent, une règle d'intégrité stricte est implémentée dans [`src/routes/mesures.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/routes/mesures.rs) :
- Si la mesure est marquée `invalide` (capteur défectueux, hors domaine physique ou non étalonné), **le moteur de recommandation est totalement contourné**.
- Seul un incident technique est consigné pour alerte immédiate du gestionnaire.

---

## 3. Gestion et Historique des Seuils Agronomiques (SQ09)

Les besoins en eau diffèrent selon la culture de référence et le stade végétatif.

### 3.1. Personnalisation par Zone
Chaque zone expérimentale peut se voir attribuer des seuils spécifiques via `POST /api/seuils` ou `PUT /api/seuils/:zone_id` :
- Validation stricte : $0.0 \le S_{bas} < S_{haut} \le 100.0$.
- **Restriction d'accès (RBAC)** : La modification des seuils est strictement réservée aux utilisateurs disposant du rôle `administrateur` (`AdminUser`). Les gestionnaires se voient refuser l'accès avec un code `403 Forbidden`.

### 3.2. Traçabilité et Audit (`historique_seuils`)
Chaque altération de seuil est automatiquement archivée avec :
- L'ancienne et la nouvelle valeur basse et haute.
- L'identifiant et le nom de l'administrateur responsable.
- L'horodatage précis de la modification.
- Consultation disponible via `GET /api/journal/seuils`.

---

## 4. Consignation des Arrosages Manuels (SQ13)

Pour ajuster les bilans hydriques et les rapports de supervision, les gestionnaires de terrain consignent les arrosages physiques réellement effectués via `POST /api/arrosages-manuels` :
- Association immédiate de la zone ciblée, de la durée de l'intervention (en minutes, validée entre 1 et 1440 min) et de l'utilisateur authentifié.
- Consultation et filtrage par zone via `GET /api/arrosages-manuels?zone_id=X`.

---

## 5. Endpoints API Axum Développés

| Méthode | Route | Accès / Rôle | Description |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/seuils` | `administrateur` | Configurer les seuils d'humidité pour une zone |
| `PUT` | `/api/seuils/:zone_id` | `administrateur` | Modifier les seuils d'une zone et archiver l'historique |
| `GET` | `/api/seuils/:zone_id` | Authentifié | Consulter le seuil actif de la zone (ou défaut 30%/70%) |
| `GET` | `/api/journal/seuils` | Authentifié | Consulter le journal d'audit de modification des seuils |
| `GET` | `/api/recommandations` | Authentifié | Consulter l'historique des recommandations générées |
| `POST` | `/api/arrosages-manuels` | Authentifié | Enregistrer une intervention d'arrosage physique réalisée |
| `GET` | `/api/arrosages-manuels` | Authentifié | Lister les arrosages manuels avec détails zone et auteur |

---

## 6. Validation et Tests d'Intégration

Les tests automatisés dans [`tests/irrigation_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/irrigation_tests.rs) valident l'ensemble des scénarios critiques :

1. **`test_regles_decision_trois_cas_automatiques`** :
   - Cas 1 (< 30%) : Génération effective de la recommandation d'arrosage.
   - Cas 2 (30% - 70%) : Humidité optimale, aucune recommandation superflue.
   - Cas 3 (> 70%) : Humidité suffisante, aucun arrosage requis.
2. **`test_interdiction_absolue_recommandation_sur_mesure_invalide`** :
   - Vérification qu'une mesure à 15% issue d'une sonde défectueuse ne génère **aucune recommandation**, mais crée bien l'incident technique associé.
3. **`test_gestion_des_seuils_par_zone_et_historique`** :
   - Rejet 403 Forbidden sur tentative de modification par un gestionnaire.
   - Acceptation pour l'administrateur, inscription dans l'historique, et vérification que le nouveau seuil (40%) pilote immédiatement les futures décisions.
4. **`test_enregistrement_arrosages_manuels`** :
   - Consignation d'un arrosage de 35 minutes par un gestionnaire, persistance et consultation enrichie.

**Bilan d'exécution du projet :**
```text
tests/irrigation_tests.rs  : 4 passed, 0 failed
tests/mesure_tests.rs      : 4 passed, 0 failed
tests/mission_tests.rs     : 5 passed, 0 failed
tests/agriculture_tests.rs : 5 passed, 0 failed
tests/auth_tests.rs        : 7 passed, 0 failed
Total                      : 25 passed, 0 failed (100% de réussite)
```

---

## 7. Conclusion
Le module d'irrigation et de décision est pleinement opérationnel. Il allie finesse agronomique (seuils ajustables avec historique) et robustesse industrielle (sécurité préventive contre les recommandations fantômes sur matériel défectueux), préparant l'intégration du dernier composant : le module de supervision et rapports (Module 6).
