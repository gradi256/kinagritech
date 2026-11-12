# Rapport Technique : Module d'Authentification et de Gestion des Comptes (SQ01)
**Projet** : RoboAgri-Kin Backend (`kin_agri_tech`)  
**Auteur** : Ingénieur Backend Rust  
**Date** : 1er Novembre 2026  
**Statut** : Validé et Testé  

---

## 1. Introduction et Objectif
Le présent rapport documente la conception, l'architecture logicielle et les mécanismes de sécurité du **Module d’Authentification et de Gestion des Comptes** du système **RoboAgri-Kin**, basé sur la séquence métier **SQ01** du cahier des charges.

Le module a pour rôle de :
1. Authentifier de manière sécurisée les acteurs de la plateforme (Administrateurs et Gestionnaires).
2. Fournir des jetons d'accès JWT infalsifiables contenant l'identité et le rôle de l'utilisateur.
3. Restreindre strictement aux administrateurs la consultation, la création et la mise à jour des comptes utilisateurs.
4. Garantir l'intégrité et l'unicité stricte des identifiants de connexion (`identifiantConnexion`).
5. Protéger les mots de passe contre toute compromission par un hachage cryptographique de pointe (Argon2id).

---

## 2. Choix d'Architecture Logicielle et Pile Technologique

### 2.1. Framework Web : Axum (v0.8) & Tokio (v1.43)
- **Modèle asynchrone performant** : Axum repose sur `tokio` et `hyper`, offrant un débit élevé et une faible consommation mémoire, particulièrement adapté aux environnements contraints ou aux microservices IoT.
- **Sécurité au niveau des types (Type-Safe Extractors)** : Axum permet d'exprimer les préconditions d'authentification et d'autorisation sous forme d'extracteurs Rust (`FromRequestParts`). Si un token est manquant, corrompu, ou si le rôle requis n'est pas satisfait, la requête est rejetée avant même l'exécution du corps de la fonction du handler.

### 2.2. Couche de Persistance : SQLx (v0.8) avec SQLite
- **Intégrité transactionnelle et portabilité** : SQLx offre une interface asynchrone non-bloquante avec gestion native d'un pool de connexions (`SqlitePool`).
- **Autonomie de déploiement** : SQLite en mode WAL (Write-Ahead Logging) assure une persistance ACID locale robuste sans nécessiter de serveur externe lourd pour la phase de prototypage et de déploiement terrain sur passerelle IoT ou serveur local de la ferme.

---

## 3. Modélisation des Données et Schéma de Base

Conformément à la spécification du cahier des charges (Section 1.C), la table `utilisateurs` est définie ainsi :

```sql
CREATE TABLE IF NOT EXISTS utilisateurs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL,
    identifiant_connexion TEXT NOT NULL UNIQUE,
    mot_de_passe_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('administrateur', 'gestionnaire')),
    cree_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    mis_a_jour_le DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_utilisateurs_identifiant 
ON utilisateurs(identifiant_connexion);
```

### 3.1. Structures Rust
- **`Utilisateur`** : Entité interne de base de données contenant le hash du mot de passe.
- **`CreateUtilisateurDto`** : DTO de réception validé lors de l'enregistrement.
- **`UpdateUtilisateurDto`** : DTO de mise à jour permettant la modification sélective des champs.
- **`LoginDto`** : DTO d'authentification.
- **`UtilisateurResponseDto`** : DTO exposé aux clients de l'API. **Le champ `mot_de_passe_hash` en est rigoureusement absent**, empêchant toute fuite de hash.

---

## 4. Endpoints de l'API RESTful

| Méthode | Route | Rôle Requis | Description |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/auth/login` | Public | Authentifie un utilisateur et renvoie un jeton JWT avec son rôle |
| `POST` | `/api/utilisateurs` | `administrateur` | Crée un nouveau compte utilisateur |
| `GET` | `/api/utilisateurs` | `administrateur` | Liste l'ensemble des comptes autorisés de la plateforme |
| `PUT` | `/api/utilisateurs/:id` | `administrateur` | Modifie le profil ou les accès d'un compte existant |
| `GET` | `/api/health` | Public | Sondage de santé de l'API |

### 4.1. Compatibilité JSON
Pour respecter scrupuleusement la documentation tout en restant flexible pour les clients web frontend, les DTOs acceptent aussi bien la convention `camelCase` que `snake_case` (ex: `identifiantConnexion` et `identifiant_connexion`, `motDePasse` et `mot_de_passe`) grâce aux attributs Serde `alias` et `rename`.

---

## 5. Mesures de Sécurité et Vérifications Effectuées

### 5.1. Hachage des Mots de Passe : Argon2id
- **Algorithme retenu** : Argon2id (recommandé par l'OWASP et standard du Password Hashing Competition).
- **Protection contre les attaques GPU/ASIC** : Utilise à la fois un coût mémoire élevé et un coût CPU paramétré pour résister aux attaques par force brute distribuée.
- **Salage cryptographique individuel** : Chaque hash possède un sel unique généré par le générateur de nombres aléatoires sécurisé du système d'exploitation (`rand_core::OsRng`). Le format produit suit la spécification PHC standard (`$argon2id$v=19$m=...`).

### 5.2. Gestion des Sessions et Jetons : JWT (RFC 7519)
- **Signature cryptographique** : Signé en HMAC-SHA256 (HS256) avec une clé secrète robuste issue des variables d'environnement (`JWT_SECRET`).
- **Durée de validité bornée** : Chaque jeton comporte une date d'émission (`iat`) et une date d'expiration (`exp`, 24h par défaut).
- **Stateless & Scalable** : La vérification du jeton s'effectue sans consultation de base de données à chaque requête, améliorant les temps de réponse tout en garantissant l'intégrité des informations d'identité.

### 5.3. Contrôle d'Accès Basé sur les Rôles (RBAC)
Le filtrage d'accès est réalisé via deux extracteurs Axum dédiés :
1. `AuthenticatedUser` : Extrait et valide le jeton de l'en-tête `Authorization: Bearer <token>`. Renvoie un code `401 Unauthorized` si le jeton est manquant, corrompu ou expiré.
2. `AdminUser` : Hérite de `AuthenticatedUser` et vérifie formellement que `claims.role == "administrateur"`. Si un utilisateur ayant le rôle `gestionnaire` tente d'invoquer une route protégée, la requête est immédiatement avortée avec un code `403 Forbidden` (`"Accès refusé : Cette action est strictement réservée aux administrateurs."`).

### 5.4. Prévention de l'Énumération de Comptes et Attaques par Timing
Lors de l'authentification (`/api/auth/login`), qu'un utilisateur n'existe pas ou que le mot de passe soit faux, le serveur renvoie exactement la même réponse générique :
```json
{
  "succes": false,
  "statut": "erreur",
  "message": "Identifiant de connexion ou mot de passe incorrect."
}
```
Cette uniformité empêche un pirate d'identifier les identifiants valides existant sur la plateforme.

### 5.5. Intégrité et Unicité des Identifiants
L'unicité de `identifiantConnexion` est garantie par un double verrou :
1. **Contrôle applicatif** : Vérification par requête `SELECT` en amont. En cas de détection d'un doublon, le serveur renvoie un code `409 Conflict`.
2. **Contrôle relationnel** : Contrainte `UNIQUE` et index unique au niveau du schéma SQL. Toute violation déclenche une capture par le gestionnaire d'erreurs `AppError` convertie en réponse `409 Conflict`.

---

## 6. Validation et Tests d'Intégration

Le module a été soumis à une suite de tests d'intégration automatisés (`tests/auth_tests.rs`) utilisant une base de données SQLite en mémoire dédiée, garantissant l'absence d'effets de bord :

1. **`test_health_check`** : Vérifie la réactivité du service.
2. **`test_login_admin_par_defaut`** : Vérifie l'initialisation du compte administrateur initial (`admin` / `AdminPassword123!`), la connexion et la présence du JWT.
3. **`test_login_echec_mauvais_mot_de_passe`** : Vérifie le rejet avec code HTTP 401 sur mot de passe erroné.
4. **`test_restriction_role_gestionnaire_sur_routes_admin`** : Vérifie que le gestionnaire créé peut se connecter, mais se voit refuser l'accès (403 Forbidden) sur `GET /api/utilisateurs` et `POST /api/utilisateurs`.
5. **`test_unicite_identifiant_connexion`** : Vérifie le rejet avec code HTTP 409 Conflict lors d'une tentative de création d'un identifiant déjà réservé.
6. **`test_validation_mdp_et_role`** : Vérifie le rejet avec code HTTP 400 Bad Request lors de l'envoi d'un mot de passe trop court ou d'un rôle invalide.
7. **`test_crud_modification_utilisateur`** : Vérifie le cycle complet de modification (PUT) et consultation (GET).

**Bilan d'exécution :**
```text
running 7 tests
test test_health_check ... ok
test test_login_echec_mauvais_mot_de_passe ... ok
test test_validation_mdp_et_role ... ok
test test_unicite_identifiant_connexion ... ok
test test_login_admin_par_defaut ... ok
test test_crud_modification_utilisateur ... ok
test test_restriction_role_gestionnaire_sur_routes_admin ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.27s
```

---

## 7. Conclusion
Le module d'authentification et de gestion des comptes est entièrement opérationnel, conforme aux directives de la séquence **SQ01** du cahier des charges RoboAgri-Kin, et répond aux standards de sécurité les plus rigoureux de l'industrie (OWASP, Argon2id, JWT, RBAC fort).
