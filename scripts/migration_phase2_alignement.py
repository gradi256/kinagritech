#!/usr/bin/env python3
"""Phase 2 — correction des données existantes de `kin_agri_tech.db`.

Usage (depuis la racine du projet, APRÈS un `cargo run` qui applique les migrations
de schéma, puis serveur arrêté) :

    python3 scripts/migration_phase2_alignement.py [chemin_base.db]

Opérations (idempotentes, une seule transaction, journal ligne par ligne) :
  1. Fusion du robot dupliqué `RoboAgri-1` (importé de robo.db) dans `RoboAgri-01`.
  2. Suppression des capteurs d'amorçage CAP-001/CAP-002 s'ils ne sont référencés par aucune mesure.
  3. Suppression des recommandations `aucune_action` / `mesure_invalide` (le moteur ne crée
     que des lignes `arrosage_recommande`).
  4. Contrôles finaux (integrity_check, foreign_key_check, comptes par table).

Refuse de s'exécuter si la sauvegarde d'avant-phase 2 est absente.
"""
import os
import sqlite3
import sys

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SAUVEGARDE = os.path.join(RACINE, "backups", "kin_agri_tech-avant-phase2-20261112.db")
BASE_PAR_DEFAUT = os.path.join(RACINE, "kin_agri_tech.db")

ROBOT_CIBLE = "RoboAgri-01"
ROBOT_DOUBLON = "RoboAgri-1"
TABLES = [
    "utilisateurs", "parcelles", "cultures", "zones", "robots", "capteurs", "missions",
    "etape_missions", "incidents", "mesures", "seuils", "historique_seuils",
    "recommandations", "arrosages_manuels",
]


def log(msg):
    print(msg)


def arreter(msg):
    print(f"ARRÊT : {msg}", file=sys.stderr)
    sys.exit(1)


def colonnes(db, table):
    return {r[1] for r in db.execute(f"PRAGMA table_info({table})")}


def main():
    chemin = sys.argv[1] if len(sys.argv) > 1 else BASE_PAR_DEFAUT

    if not os.path.isfile(SAUVEGARDE):
        arreter(f"sauvegarde introuvable : {SAUVEGARDE}. Aucune modification effectuée.")
    if os.path.abspath(chemin) == os.path.abspath(SAUVEGARDE):
        arreter("la cible ne doit pas être le fichier de sauvegarde.")
    if not os.path.isfile(chemin):
        arreter(f"base introuvable : {chemin}")

    db = sqlite3.connect(chemin, isolation_level=None)
    db.execute("PRAGMA foreign_keys = ON;")

    if "decision" not in colonnes(db, "recommandations"):
        arreter("migrations de schéma non appliquées : lancer d'abord `cargo run` (puis l'arrêter).")

    log(f"Base : {chemin}")
    log(f"Sauvegarde présente : {SAUVEGARDE}")
    db.execute("BEGIN IMMEDIATE")
    try:
        # 1. Fusion du robot dupliqué
        cible = db.execute("SELECT id FROM robots WHERE nom = ?", (ROBOT_CIBLE,)).fetchone()
        doublon = db.execute("SELECT id FROM robots WHERE nom = ?", (ROBOT_DOUBLON,)).fetchone()
        if cible is None:
            raise RuntimeError(f"robot cible '{ROBOT_CIBLE}' introuvable")
        if doublon is None:
            log(f"[1] Robot '{ROBOT_DOUBLON}' absent : fusion déjà effectuée, rien à faire.")
        else:
            rc, rd = cible[0], doublon[0]
            log(f"[1] Fusion du robot {rd} ('{ROBOT_DOUBLON}') dans le robot {rc} ('{ROBOT_CIBLE}').")
            collisions = db.execute(
                """SELECT a.boot_id, a.numero_sequence FROM mesures a
                   JOIN mesures b ON a.boot_id = b.boot_id AND a.numero_sequence = b.numero_sequence
                   WHERE a.robot_id = ? AND b.robot_id = ?""",
                (rd, rc),
            ).fetchall()
            if collisions:
                raise RuntimeError(
                    f"collision UNIQUE(robot_id, boot_id, numero_sequence) pour {len(collisions)} mesure(s) : "
                    f"{collisions[:5]} — à traiter manuellement."
                )
            log("    Aucune collision UNIQUE(robot_id, boot_id, numero_sequence).")
            for table in ("missions", "mesures", "capteurs"):
                n = db.execute(f"UPDATE {table} SET robot_id = ? WHERE robot_id = ?", (rc, rd)).rowcount
                log(f"    {table}.robot_id : {n} ligne(s) réaffectée(s) {rd} -> {rc}")
            db.execute("DELETE FROM robots WHERE id = ?", (rd,))
            log(f"    Robot {rd} supprimé.")

        # 2. Capteurs d'amorçage redondants
        for code in ("CAP-001", "CAP-002"):
            ligne = db.execute("SELECT id FROM capteurs WHERE code = ?", (code,)).fetchone()
            if ligne is None:
                log(f"[2] Capteur {code} absent : rien à faire.")
                continue
            refs = db.execute("SELECT COUNT(*) FROM mesures WHERE capteur_id = ?", (code,)).fetchone()[0]
            if refs:
                log(f"[2] Capteur {code} conservé : référencé par {refs} mesure(s).")
            else:
                db.execute("DELETE FROM capteurs WHERE id = ?", (ligne[0],))
                log(f"[2] Capteur {code} supprimé (aucune mesure ne le référence).")
        for code in ("CP01", "CP02"):
            ok = db.execute("SELECT COUNT(*) FROM capteurs WHERE code = ?", (code,)).fetchone()[0]
            log(f"    Capteur {code} : {'présent' if ok else 'ABSENT'}")

        # 3. Recommandations hors périmètre du moteur
        lignes = db.execute(
            "SELECT id, mesure_id, statut_action FROM recommandations "
            "WHERE statut_action IN ('aucune_action', 'mesure_invalide') ORDER BY id"
        ).fetchall()
        if not lignes:
            log("[3] Aucune recommandation 'aucune_action'/'mesure_invalide' : déjà nettoyé.")
        for rid, mid, st in lignes:
            db.execute("DELETE FROM recommandations WHERE id = ?", (rid,))
            log(f"[3] Recommandation {rid} (mesure {mid}, '{st}') supprimée.")
        restantes = db.execute(
            "SELECT id, mesure_id, statut_action, decision FROM recommandations ORDER BY id"
        ).fetchall()
        log(f"    Recommandations restantes : {len(restantes)} -> {restantes}")
        if len(restantes) != 2 or {r[1] for r in restantes} != {2, 5} or any(r[3] != "en_attente" for r in restantes):
            log("    ÉCART : attendu 2 recommandations (mesures 2 et 5) en 'en_attente'.")

        db.execute("COMMIT")
        log("Transaction validée.")
    except Exception as e:
        db.execute("ROLLBACK")
        log(f"ERREUR, transaction annulée (aucune modification) : {e}")
        db.close()
        sys.exit(1)

    # 4. Contrôles finaux
    log("[4] Contrôles finaux")
    log(f"    integrity_check : {db.execute('PRAGMA integrity_check').fetchall()}")
    fk = db.execute("PRAGMA foreign_key_check").fetchall()
    log(f"    foreign_key_check : {fk if fk else 'aucune violation'}")
    for t in TABLES:
        log(f"    {t:<18} {db.execute(f'SELECT COUNT(*) FROM {t}').fetchone()[0]}")
    db.close()


if __name__ == "__main__":
    main()
