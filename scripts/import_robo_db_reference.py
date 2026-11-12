#!/usr/bin/env python3
"""Importe le jeu de données de référence `robo.db` (MCD du cahier des charges)
dans le schéma opérationnel du backend `kin_agri_tech` (tables créées par
`src/db.rs`), en traduisant les clés métier textuelles en identifiants entiers.

Usage :
    python3 scripts/import_robo_db_reference.py <chemin_robo.db> <chemin_backend.db>

Ce script est un outil ponctuel d'import de données, documenté dans
`rapport-conciliation-db-backend.md`. Il ne modifie ni ne remplace le schéma
du backend (déjà créé par `cargo run` / `init_db`) : il y insère uniquement des
lignes, en s'appuyant sur les tables déjà existantes.

Éléments de robo.db volontairement NON importés (voir le rapport pour le détail) :
  - UTILISATEUR : aucune colonne de mot de passe dans robo.db, donc aucun compte
    exploitable ; le compte administrateur déjà initialisé par le backend reste
    l'unique compte de connexion.
  - INTERVENTION d'origine "automatique" : le backend ne modélise que l'arrosage
    manuel (SQ13) ; les 2 interventions automatiques de robo.db sont ignorées
    pour ne pas introduire une fonctionnalité d'arrosage automatique absente du
    cahier des charges tel qu'implémenté côté backend.
  - RECOMMANDATION de résultat « suffisante » ou « invalide » : le moteur du backend ne crée que
    des recommandations d'arrosage (`arrosage_recommande`).
  - ETALONNAGE, PREDICTION : entités sans table de correspondance côté backend.

Fuseau horaire : les horodatages de robo.db n'ont pas de fuseau ; ce sont des relevés de
terrain à Kinshasa, lus comme heure locale WAT (UTC+1, sans heure d'été) et convertis en
UTC à l'import (le backend stocke en UTC). Le marqueur `correction_fuseau_import_robo` est
enregistré dans `migrations_appliquees` pour que `scripts/correction_fuseau_import_robo.py`
ne décale pas une seconde fois les lignes ainsi importées.
"""
import sqlite3
import sys
from datetime import datetime, timedelta

DECALAGE_WAT = timedelta(hours=1)
FORMAT_DATE = "%Y-%m-%d %H:%M:%S"


def vers_utc(valeur):
    """'2026-11-02 08:08:00' (heure de Kinshasa, WAT) -> '2026-11-02 07:08:00' (UTC)."""
    if valeur is None:
        return None
    return (datetime.strptime(valeur, FORMAT_DATE) - DECALAGE_WAT).strftime(FORMAT_DATE)


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(1)

    robo_path, backend_path = sys.argv[1], sys.argv[2]

    robo = sqlite3.connect(robo_path)
    robo.row_factory = sqlite3.Row
    backend = sqlite3.connect(backend_path)
    backend.execute("PRAGMA foreign_keys = ON;")

    rapport = []

    def log(msg):
        rapport.append(msg)
        print(msg)

    # 1. Cultures (évite les doublons avec les cultures déjà présentes)
    culture_map = {}
    for row in robo.execute("SELECT * FROM CULTURE"):
        existing = backend.execute(
            "SELECT id FROM cultures WHERE nom = ?", (row["libelleCulture"],)
        ).fetchone()
        if existing:
            culture_map[row["codeCulture"]] = existing[0]
        else:
            cur = backend.execute(
                "INSERT INTO cultures (nom) VALUES (?)", (row["libelleCulture"],)
            )
            culture_map[row["codeCulture"]] = cur.lastrowid
    log(f"Cultures : {len(culture_map)} importées/réutilisées.")

    # 2. Parcelles
    parcelle_map = {}
    for row in robo.execute("SELECT * FROM PARCELLE"):
        cur = backend.execute(
            "INSERT INTO parcelles (nom, localisation) VALUES (?, ?)",
            (row["nomParcelle"], row["localisation"] or "Non renseignée"),
        )
        parcelle_map[row["codeParcelle"]] = cur.lastrowid
    log(f"Parcelles : {len(parcelle_map)} importées.")

    # 3. Zones (la culture retenue est celle du CULTIVER actif, dateFin IS NULL,
    #    sinon la plus récente — le backend ne modélise qu'une culture par zone)
    zone_map = {}
    for row in robo.execute("SELECT * FROM ZONE"):
        cultiver = robo.execute(
            """SELECT codeCulture FROM CULTIVER WHERE codeZone = ?
               ORDER BY (dateFin IS NULL) DESC, dateDebut DESC LIMIT 1""",
            (row["codeZone"],),
        ).fetchone()
        culture_id = culture_map.get(cultiver["codeCulture"]) if cultiver else None
        if culture_id is None:
            log(f"  ! Zone {row['codeZone']} ignorée : aucune culture rattachée (CULTIVER).")
            continue
        ordre = backend.execute(
            "SELECT COALESCE(MAX(ordre_parcours), 0) + 1 FROM zones WHERE parcelle_id = ?",
            (parcelle_map[row["codeParcelle"]],),
        ).fetchone()[0]
        cur = backend.execute(
            """INSERT INTO zones (nom, localisation, ordre_parcours, parcelle_id, culture_id)
               VALUES (?, ?, ?, ?, ?)""",
            (row["nomZone"], row["emplacement"], ordre, parcelle_map[row["codeParcelle"]], culture_id),
        )
        zone_map[row["codeZone"]] = cur.lastrowid
    log(f"Zones : {len(zone_map)} importées.")

    # 4. Robot : le robot de référence (RoboAgri-1) est le même matériel que le robot #1
    #    amorcé par le backend (RoboAgri-01). On le rapproche donc de celui-ci au lieu de
    #    créer un doublon ; seuls les robots de référence sans équivalent sont créés.
    ROBOTS_EQUIVALENTS = {"RoboAgri-1": "RoboAgri-01"}
    robot_map = {}
    for row in robo.execute("SELECT * FROM ROBOT"):
        nom_backend = ROBOTS_EQUIVALENTS.get(row["nomRobot"], row["nomRobot"])
        existing = backend.execute(
            "SELECT id FROM robots WHERE nom = ?", (nom_backend,)
        ).fetchone()
        if existing:
            robot_map[row["codeRobot"]] = existing[0]
        else:
            cur = backend.execute(
                "INSERT INTO robots (nom, code_serie, actif) VALUES (?, ?, 1)",
                (row["nomRobot"], row["codeRobot"]),
            )
            robot_map[row["codeRobot"]] = cur.lastrowid
    log(f"Robots : {len(robot_map)} rapprochés/importés.")

    # 5. Capteurs (rapproche par code s'il existe déjà, sinon importe)
    capteur_code_map = {}
    for row in robo.execute("SELECT * FROM CAPTEUR"):
        label = "Humidité du sol" if row["typeCapteur"] == "humidite" else "Distance / obstacle"
        existing = backend.execute(
            "SELECT code FROM capteurs WHERE type_capteur = ? AND robot_id = ?",
            (label, robot_map[row["codeRobot"]]),
        ).fetchone()
        if existing:
            capteur_code_map[row["codeCapteur"]] = existing[0]
        else:
            backend.execute(
                """INSERT INTO capteurs (code, type_capteur, robot_id, statut, dernier_signal)
                   VALUES (?, ?, ?, 'Connecté', 'Actif')""",
                (row["codeCapteur"], label, robot_map[row["codeRobot"]]),
            )
            capteur_code_map[row["codeCapteur"]] = row["codeCapteur"]
    log(f"Capteurs : {len(capteur_code_map)} rapprochés/importés.")

    # 6. Utilisateur par défaut pour les FK (le compte admin déjà amorcé par le backend)
    admin_id = backend.execute(
        "SELECT id FROM utilisateurs ORDER BY id ASC LIMIT 1"
    ).fetchone()[0]

    # 7. Missions
    etat_map = {"Planifiee": "planifiée", "En cours": "en_cours", "Terminee": "terminée", "Interrompue": "interrompue"}
    mission_map = {}
    for row in robo.execute("SELECT * FROM MISSION"):
        cur = backend.execute(
            """INSERT INTO missions (robot_id, utilisateur_id, etat, date_creation, mis_a_jour_le)
               VALUES (?, ?, ?, ?, ?)""",
            (
                robot_map[row["codeRobot"]],
                admin_id,
                etat_map.get(row["statutMission"], "planifiée"),
                vers_utc(row["dateCreation"]),
                vers_utc(row["dateFin"] or row["dateDebut"] or row["dateCreation"]),
            ),
        )
        mission_map[row["codeMission"]] = cur.lastrowid
    log(f"Missions : {len(mission_map)} importées.")

    # 8. Étapes de mission
    statut_map = {"Effectuee": "validee", "Ignoree": "interrompue", "Prevue": "en_attente"}
    etape_map = {}
    for row in robo.execute("SELECT * FROM ETAPE"):
        if row["codeZone"] not in zone_map:
            log(f"  ! Étape {row['codeEtape']} ignorée : zone {row['codeZone']} non importée.")
            continue
        cur = backend.execute(
            """INSERT INTO etape_missions (mission_id, zone_id, ordre, statut)
               VALUES (?, ?, ?, ?)""",
            (
                mission_map[row["codeMission"]],
                zone_map[row["codeZone"]],
                row["ordreEtape"],
                statut_map.get(row["statutEtape"], "en_attente"),
            ),
        )
        etape_map[row["codeEtape"]] = cur.lastrowid
    log(f"Étapes de mission : {len(etape_map)} importées.")

    # 9. Seuils : chaque ligne SEUIL de robo.db devient une entrée d'historique ;
    #    la plus récente par zone devient aussi le seuil actif (table `seuils`)
    seuils_par_zone = {}
    for row in robo.execute("SELECT * FROM SEUIL ORDER BY dateEffet ASC"):
        if row["codeZone"] not in zone_map:
            continue
        seuils_par_zone.setdefault(row["codeZone"], []).append(row)

    n_seuils = 0
    n_hist = 0
    for code_zone, rows in seuils_par_zone.items():
        zone_id = zone_map[code_zone]
        precedent = (30.0, 70.0)
        for row in rows:
            backend.execute(
                """INSERT INTO historique_seuils
                   (zone_id, utilisateur_id, ancienne_valeur_basse, ancienne_valeur_haute,
                    nouvelle_valeur_basse, nouvelle_valeur_haute, date_modification)
                   VALUES (?, ?, ?, ?, ?, ?, ?)""",
                (zone_id, admin_id, *precedent, row["seuilMin"], row["seuilMax"],
                 vers_utc(row["dateEffet"])),
            )
            precedent = (row["seuilMin"], row["seuilMax"])
            n_hist += 1
        dernier = rows[-1]
        backend.execute(
            """INSERT INTO seuils (zone_id, valeur_basse, valeur_haute, mis_a_jour_le)
               VALUES (?, ?, ?, ?)""",
            (zone_id, dernier["seuilMin"], dernier["seuilMax"], vers_utc(dernier["dateEffet"])),
        )
        n_seuils += 1
    log(f"Seuils : {n_seuils} seuils actifs, {n_hist} lignes d'historique importées.")

    # 10. Mesures
    mesure_map = {}
    for row in robo.execute("SELECT * FROM MESURE"):
        if row["codeEtape"] not in etape_map:
            continue
        etape_id = etape_map[row["codeEtape"]]
        zone_id = backend.execute(
            "SELECT zone_id FROM etape_missions WHERE id = ?", (etape_id,)
        ).fetchone()[0]
        mission_id = backend.execute(
            "SELECT mission_id FROM etape_missions WHERE id = ?", (etape_id,)
        ).fetchone()[0]
        robot_id = backend.execute(
            "SELECT robot_id FROM missions WHERE id = ?", (mission_id,)
        ).fetchone()[0]
        statut = "valide" if row["qualite"] == "valide" else "invalide"
        indice = row["indiceHumidite"] if row["indiceHumidite"] is not None else 0.0
        cur = backend.execute(
            """INSERT INTO mesures
               (version_schema, type_evenement, robot_id, boot_id, numero_sequence,
                mission_id, etape_id, zone_id, capteur_id, valeur_brute, indice_relatif,
                statut, horodatage)
               VALUES ('1.0', 'mesure_humidite', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                robot_id, row["bootId"] or row["codeMesure"], row["sequence"] or 1,
                mission_id, etape_id, zone_id, capteur_code_map.get(row["codeCapteur"], row["codeCapteur"]),
                row["valeurBrute"], indice, statut, vers_utc(row["dateCollecte"]),
            ),
        )
        mesure_map[row["codeMesure"]] = cur.lastrowid
    log(f"Mesures : {len(mesure_map)} importées.")

    # 11. Recommandations : le moteur du backend ne crée que des lignes `arrosage_recommande`
    #     (une mesure invalide ou suffisante n'a jamais de recommandation). On n'importe donc
    #     que les recommandations de résultat `insuffisante`.
    n_reco = 0
    n_reco_ignorees = 0
    for row in robo.execute("SELECT * FROM RECOMMANDATION"):
        if row["resultat"] != "insuffisante" or row["codeMesure"] not in mesure_map:
            n_reco_ignorees += 1
            continue
        mesure_id = mesure_map[row["codeMesure"]]
        zone_id = backend.execute(
            "SELECT zone_id FROM mesures WHERE id = ?", (mesure_id,)
        ).fetchone()[0]
        backend.execute(
            """INSERT INTO recommandations (mesure_id, zone_id, statut_action, date_heure)
               VALUES (?, ?, 'arrosage_recommande', ?)""",
            (mesure_id, zone_id, vers_utc(row["dateReco"])),
        )
        n_reco += 1
    log(f"Recommandations : {n_reco} importées (insuffisantes), {n_reco_ignorees} ignorées (suffisantes/invalides).")

    # 12. Interventions manuelles uniquement (voir docstring)
    n_interv = 0
    n_interv_auto_ignorees = 0
    for row in robo.execute("SELECT * FROM INTERVENTION"):
        if row["origine"] != "manuelle":
            n_interv_auto_ignorees += 1
            continue
        if row["codeZone"] not in zone_map:
            continue
        backend.execute(
            """INSERT INTO arrosages_manuels (zone_id, utilisateur_id, duree_minutes, date_heure)
               VALUES (?, ?, ?, ?)""",
            (zone_map[row["codeZone"]], admin_id, row["dureeReelle"], vers_utc(row["dateIntervention"])),
        )
        n_interv += 1
    log(f"Interventions manuelles : {n_interv} importées, {n_interv_auto_ignorees} automatiques ignorées (règle métier : pas d'arrosage automatique).")

    # 13. Incidents (le backend exige une mission ; les incidents sans codeMission sont ignorés)
    n_inc = 0
    n_inc_ignores = 0
    for row in robo.execute("SELECT * FROM INCIDENT"):
        if not row["codeMission"] or row["codeMission"] not in mission_map:
            n_inc_ignores += 1
            continue
        backend.execute(
            """INSERT INTO incidents (mission_id, type_incident, description, horodatage)
               VALUES (?, ?, ?, ?)""",
            (mission_map[row["codeMission"]], row["typeIncident"], row["description"] or "", vers_utc(row["dateIncident"])),
        )
        n_inc += 1
    log(f"Incidents : {n_inc} importés, {n_inc_ignores} ignorés (sans mission rattachée).")

    log("Non importés (entités sans correspondance backend) : ETALONNAGE (1 ligne), PREDICTION (1 ligne).")
    log("Non importé : UTILISATEUR (0 colonne de mot de passe dans robo.db) — compte admin du backend conservé.")

    # Horodatages déjà convertis en UTC : la correction de fuseau ne doit pas s'y appliquer.
    backend.execute(
        "CREATE TABLE IF NOT EXISTS migrations_appliquees "
        "(nom TEXT PRIMARY KEY, applique_le DATETIME)"
    )
    backend.execute(
        "INSERT OR IGNORE INTO migrations_appliquees (nom, applique_le) "
        "VALUES ('correction_fuseau_import_robo', CURRENT_TIMESTAMP)"
    )
    log("Horodatages convertis de l'heure de Kinshasa (WAT, UTC+1) vers UTC.")

    backend.commit()
    backend.close()
    robo.close()

    print("\n--- Import terminé avec succès ---")


if __name__ == "__main__":
    main()
