#!/usr/bin/env python3
"""Corrige le fuseau horaire des lignes importées de `robo.db` dans la base du backend.

Contexte (point ouvert P6 de la phase 2) : les horodatages de `robo.db` n'ont pas de
fuseau (ex. `2026-11-02 08:08:00`, `qualiteHorloge = 'fiable'`). Ce sont des relevés de
terrain à Kinshasa : l'hypothèse retenue est l'heure locale WAT (UTC+1, sans heure d'été).
Le backend stocke en UTC ; `scripts/import_robo_db_reference.py` (version d'origine) les a
pourtant recopiés tels quels. Ce script retire donc 1 heure aux horodatages des lignes
**issues de l'import**, identifiées par correspondance exacte avec les valeurs de `robo.db`.

Usage :
    python3 scripts/correction_fuseau_import_robo.py [chemin_robo.db] [chemin_backend.db]
    (par défaut : robo.db et kin_agri_tech.db à la racine du dépôt)

Garanties :
  - refuse de tourner si la sauvegarde de référence
    `backups/kin_agri_tech-apres-phase2-backend-20261112.db` est absente ;
  - transaction unique (tout ou rien) ;
  - idempotent : marqueur `correction_fuseau_import_robo` dans la table
    `migrations_appliquees(nom TEXT PRIMARY KEY, applique_le DATETIME)` ;
  - journal ligne par ligne (table, id, colonne, ancienne valeur -> nouvelle valeur).

Tables concernées : missions (date_creation, mis_a_jour_le), mesures (horodatage),
recommandations (date_heure), incidents (horodatage), arrosages_manuels (date_heure),
seuils (mis_a_jour_le), historique_seuils (date_modification). Les étapes de mission
(`etape_missions`) n'ont aucune colonne d'horodatage : rien à corriger.
Les colonnes remplies par le backend lui-même (`cree_le`, `decide_le`, `resolu_le`,
`annule_le`) sont déjà en UTC et ne sont pas touchées.
"""
import os
import sqlite3
import sys
from datetime import datetime, timedelta

NOM_MIGRATION = "correction_fuseau_import_robo"
DECALAGE_WAT = timedelta(hours=1)
FORMAT = "%Y-%m-%d %H:%M:%S"

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SAUVEGARDE = os.path.join(RACINE, "backups", "kin_agri_tech-apres-phase2-backend-20261112.db")


def vers_utc(valeur):
    """'2026-11-02 08:08:00' (heure de Kinshasa, WAT) -> '2026-11-02 07:08:00' (UTC)."""
    return (datetime.strptime(valeur, FORMAT) - DECALAGE_WAT).strftime(FORMAT)


def main():
    if len(sys.argv) not in (1, 3):
        print(__doc__)
        sys.exit(1)
    robo_path = sys.argv[1] if len(sys.argv) == 3 else os.path.join(RACINE, "robo.db")
    backend_path = sys.argv[2] if len(sys.argv) == 3 else os.path.join(RACINE, "kin_agri_tech.db")

    if not os.path.isfile(SAUVEGARDE):
        print(f"REFUS : sauvegarde de référence introuvable ({SAUVEGARDE}).")
        print("Créez-la avant toute correction : aucune modification effectuée.")
        sys.exit(2)
    for chemin in (robo_path, backend_path):
        if not os.path.isfile(chemin):
            print(f"REFUS : fichier introuvable ({chemin}).")
            sys.exit(2)

    robo = sqlite3.connect(f"file:{robo_path}?mode=ro", uri=True)
    robo.row_factory = sqlite3.Row
    # isolation_level=None : la transaction est pilotée explicitement (BEGIN ... COMMIT).
    backend = sqlite3.connect(backend_path, isolation_level=None)
    backend.row_factory = sqlite3.Row

    print(f"Base corrigée : {backend_path}")
    print(f"Référence     : {robo_path}")

    backend.execute("BEGIN IMMEDIATE")
    try:
        backend.execute(
            "CREATE TABLE IF NOT EXISTS migrations_appliquees "
            "(nom TEXT PRIMARY KEY, applique_le DATETIME)"
        )
        deja = backend.execute(
            "SELECT applique_le FROM migrations_appliquees WHERE nom = ?", (NOM_MIGRATION,)
        ).fetchone()
        if deja:
            backend.execute("COMMIT")
            print(f"Déjà appliquée le {deja['applique_le']} (UTC) : aucune modification.")
            return

        corrections = []  # (table, id, colonne, ancienne, nouvelle)

        def corriger(table, id_ligne, colonnes):
            row = backend.execute(
                f"SELECT {', '.join(colonnes)} FROM {table} WHERE id = ?", (id_ligne,)
            ).fetchone()
            nouvelles = {c: vers_utc(row[c]) for c in colonnes}
            backend.execute(
                f"UPDATE {table} SET {', '.join(c + ' = ?' for c in colonnes)} WHERE id = ?",
                (*nouvelles.values(), id_ligne),
            )
            for c in colonnes:
                corrections.append((table, id_ligne, c, row[c], nouvelles[c]))

        deja_corrige = set()  # (table, id) : une ligne n'est corrigée qu'une fois

        def corriger_correspondances(table, requete, params, colonnes):
            for (id_ligne,) in backend.execute(requete, params).fetchall():
                if (table, id_ligne) in deja_corrige:
                    continue
                deja_corrige.add((table, id_ligne))
                corriger(table, id_ligne, colonnes)

        # Missions : date_creation = dateCreation et mis_a_jour_le = dateFin|dateDebut|dateCreation
        # (valeurs posées par l'import) et même état.
        etat_map = {"Planifiee": "planifiée", "En cours": "en_cours",
                    "Terminee": "terminée", "Interrompue": "interrompue"}
        for m in robo.execute("SELECT * FROM MISSION"):
            fin = m["dateFin"] or m["dateDebut"] or m["dateCreation"]
            corriger_correspondances(
                "missions",
                "SELECT id FROM missions WHERE date_creation = ? AND mis_a_jour_le = ? AND etat = ?",
                (m["dateCreation"], fin, etat_map.get(m["statutMission"], "planifiée")),
                ["date_creation", "mis_a_jour_le"],
            )

        # Mesures : triptyque (bootId, sequence) + horodatage identique.
        for me in robo.execute("SELECT * FROM MESURE"):
            corriger_correspondances(
                "mesures",
                "SELECT id FROM mesures WHERE boot_id = ? AND numero_sequence = ? AND horodatage = ?",
                (me["bootId"] or me["codeMesure"], me["sequence"] or 1, me["dateCollecte"]),
                ["horodatage"],
            )

        # Recommandations : date_heure = dateReco, rattachée à la mesure importée correspondante.
        for rc in robo.execute(
            "SELECT r.dateReco, m.bootId, m.sequence, m.codeMesure FROM RECOMMANDATION r "
            "JOIN MESURE m ON m.codeMesure = r.codeMesure WHERE r.resultat = 'insuffisante'"
        ):
            corriger_correspondances(
                "recommandations",
                "SELECT r.id FROM recommandations r JOIN mesures m ON m.id = r.mesure_id "
                "WHERE r.date_heure = ? AND m.boot_id = ? AND m.numero_sequence = ?",
                (rc["dateReco"], rc["bootId"] or rc["codeMesure"], rc["sequence"] or 1),
                ["date_heure"],
            )

        # Incidents : horodatage, type et description identiques.
        for ic in robo.execute("SELECT * FROM INCIDENT WHERE codeMission IS NOT NULL"):
            corriger_correspondances(
                "incidents",
                "SELECT id FROM incidents WHERE horodatage = ? AND type_incident = ? AND description = ?",
                (ic["dateIncident"], ic["typeIncident"], ic["description"] or ""),
                ["horodatage"],
            )

        # Arrosage importé : interventions manuelles uniquement (même date et même durée).
        for it in robo.execute("SELECT * FROM INTERVENTION WHERE origine = 'manuelle'"):
            corriger_correspondances(
                "arrosages_manuels",
                "SELECT a.id FROM arrosages_manuels a JOIN zones z ON z.id = a.zone_id "
                "WHERE a.date_heure = ? AND a.duree_minutes = ? AND z.nom = ?",
                (it["dateIntervention"], it["dureeReelle"],
                 robo.execute("SELECT nomZone FROM ZONE WHERE codeZone = ?",
                              (it["codeZone"],)).fetchone()[0]),
                ["date_heure"],
            )

        # Seuils et historique importés : date d'effet identique, mêmes bornes, même zone.
        for s in robo.execute(
            "SELECT s.*, z.nomZone FROM SEUIL s JOIN ZONE z ON z.codeZone = s.codeZone"
        ):
            corriger_correspondances(
                "seuils",
                "SELECT s.id FROM seuils s JOIN zones z ON z.id = s.zone_id "
                "WHERE s.mis_a_jour_le = ? AND s.valeur_basse = ? AND s.valeur_haute = ? AND z.nom = ?",
                (s["dateEffet"], s["seuilMin"], s["seuilMax"], s["nomZone"]),
                ["mis_a_jour_le"],
            )
            corriger_correspondances(
                "historique_seuils",
                "SELECT h.id FROM historique_seuils h JOIN zones z ON z.id = h.zone_id "
                "WHERE h.date_modification = ? AND h.nouvelle_valeur_basse = ? "
                "AND h.nouvelle_valeur_haute = ? AND z.nom = ?",
                (s["dateEffet"], s["seuilMin"], s["seuilMax"], s["nomZone"]),
                ["date_modification"],
            )

        backend.execute(
            "INSERT INTO migrations_appliquees (nom, applique_le) VALUES (?, CURRENT_TIMESTAMP)",
            (NOM_MIGRATION,),
        )
        backend.execute("COMMIT")
    except Exception:
        backend.execute("ROLLBACK")
        print("ÉCHEC : transaction annulée, aucune modification.")
        raise
    finally:
        robo.close()

    for table, id_ligne, colonne, ancienne, nouvelle in corrections:
        print(f"  {table}#{id_ligne}.{colonne} : {ancienne} -> {nouvelle}")
    par_table = {}
    for table, *_ in corrections:
        par_table[table] = par_table.get(table, 0) + 1
    resume = ", ".join(f"{t} {n}" for t, n in par_table.items()) or "aucune"
    print(f"Correction appliquée : {len(corrections)} valeur(s) ({resume}). "
          f"Marqueur '{NOM_MIGRATION}' enregistré.")
    backend.close()


if __name__ == "__main__":
    main()
