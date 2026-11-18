"""Point d'entrée : reconstruit toute la scène AgriKin depuis zéro, enregistre le .blend, exporte les STL,
effectue les contrôles et lance les rendus demandés.

Usage (depuis la racine du dépôt) :
  /Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup \
      --python robot/blender/scripts/construire.py -- [options]

Options :
  --rendus LISTE      rendus à produire : « tous », « aucun » (défaut) ou liste « 1,2,5 »
  --echantillons N    échantillons Cycles par pixel (défaut 128)
  --pourcent P        pourcentage de la résolution 1920 × 1080 (défaut 100)
  --sans-stl          ne pas réécrire les STL
  --suffixe TEXTE     suffixe ajouté au nom des PNG (essais)
"""
import argparse
import json
import os
import sys
import time

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
RACINE = os.path.dirname(ICI)  # robot/blender

import bpy  # noqa: E402

T0 = time.time()


def options():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser(prog="construire.py")
    p.add_argument("--rendus", default="aucun")
    p.add_argument("--echantillons", type=int, default=128)
    p.add_argument("--pourcent", type=int, default=100)
    p.add_argument("--sans-stl", action="store_true")
    p.add_argument("--suffixe", default="")
    a = p.parse_args(argv)
    if a.rendus == "tous":
        a.liste = [1, 2, 3, 4, 5]
    elif a.rendus == "aucun":
        a.liste = []
    else:
        a.liste = [int(x) for x in a.rendus.split(",") if x.strip()]
    return a


def journal(msg):
    print(f"[AgriKin {time.time() - T0:6.1f} s] {msg}", flush=True)


def scene_vide():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.name = "AgriKin"
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0
    sc.unit_settings.length_unit = "METERS"
    return sc


def main():
    a = options()
    import random
    from parametres import GRAINE
    random.seed(GRAINE)

    import materiaux as MAT  # noqa: F401
    import bras
    import boitier
    import exports
    import pieces_simulees as PS
    import poses
    import rendu
    import terrain
    from outils import collection, parenter, vide

    sc = scene_vide()
    c_robot = collection("Robot")
    c_achete = collection("Robot/Achete")
    c_simule = collection("Robot/Simule")
    c_bras = collection("Bras")
    c_boitier = collection("Boitier")
    c_terrain = collection("Terrain")

    journal("terrain")
    terrain.construire(c_terrain)

    journal("châssis et pièces simulées")
    racine = vide("Robot", c_robot, taille=0.15, forme="PLAIN_AXES")
    simules = []
    simules += PS.chassis(c_simule)
    for i, (x, y) in enumerate(PS.ROUES):
        simules.append(PS.moteur_tt(f"Moteur_TT_{i + 1}", x, y, c_simule))
        simules.append(PS.roue(f"Roue_{i + 1}", x, y, c_simule))
    simules.append(PS.l298n(c_simule))
    simules.append(PS.batterie(c_simule))
    simules.append(PS.dcdc("DCDC_XL4015_servos", PS.POS_XL4015, 54.0, 23.0, c_simule, True))
    simules.append(PS.dcdc("DCDC_LM2596_logique", PS.POS_LM2596, 43.0, 21.0, c_simule, False))
    simules.append(PS.fusible(c_simule))
    simules.append(PS.interrupteur(c_simule))
    simules += PS.recepteur_ps2(c_simule)
    simules += PS.cablage_puissance(c_simule)
    for o in simules:
        parenter(o, racine)
    from outils import M
    PS.manette(M(-1500, -1000, terrain.sol_z(-1500, -1000) + 9.5, rz=28), c_simule)
    import pieces_achetees as PA
    PA.cable_usbc(M(-1330, -1120, terrain.sol_z(-1330, -1120)), c_achete)

    journal("bras")
    B = bras.construire(racine, c_bras, c_achete)
    journal("boîtier")
    BO = boitier.construire(racine, c_boitier, c_achete)
    vides = B["vides"]

    # ----------------------------------------------------------------------------- contrôles STL
    journal("contrôles et export STL")
    imprimees = B["imprimees"] + BO["imprimees"]
    poses.appliquer(vides, {k: 0 for k in poses.ORDRE})
    bpy.context.view_layer.update()
    if a.sans_stl:
        res_stl = [exports.controler(o) for o in imprimees]
    else:
        res_stl = exports.exporter(imprimees, os.path.join(RACINE, "stl"))
    cache = {r["objet"]: r["masse_g"] for r in res_stl}
    for o in BO.get("poussoirs", []):
        cache.setdefault(o.name, cache.get("Boitier_03_Poussoir_1", 0.0))

    def masse(o):
        return cache[o.name] if o.name in cache else exports.masse_piece(o)

    # ----------------------------------------------------------------------------- poses
    journal("poses, animation et mesures")
    transport, approche, mesure = poses.poses_cles()
    sol = [o for o in c_terrain.objects if o.name.startswith("Planche_") or o.name == "Sol_sable"]
    capteur = [o for o in B["capteur"] if o.name == "Capteur_capacitif_v1.2"]
    chassis = [o for o in c_simule.objects if o.name.startswith(("Chassis_", "Roue_", "Moteur_TT_"))]
    autres = [o for o in c_simule.objects if o.parent == racine and o.type == "MESH"] + \
             [o for o in c_boitier.objects if o.type == "MESH"] + \
             [o for o in c_achete.objects if o.parent == racine and o.type == "MESH" and not o.name.startswith("Fil_")]
    dg = bpy.context.evaluated_depsgraph_get

    mes = {"poses": {}}
    poses.appliquer(vides, transport)
    bpy.context.view_layer.update()
    mes["poses"]["transport"] = {
        "angles": poses.consignes(transport),
        "distance_sonde_chassis_mm": round(poses.distance_min(capteur, chassis, dg()), 1),
        "distance_sonde_robot_mm": round(poses.distance_min(capteur, autres, dg()), 1),
        "hauteur_pointe_mm": round(vides["Pointe_Sonde"].matrix_world.translation.z * 1000 - terrain.sol_z(
            vides["Pointe_Sonde"].matrix_world.translation.x * 1000, vides["Pointe_Sonde"].matrix_world.translation.y * 1000), 1),
    }
    poses.appliquer(vides, mesure)
    bpy.context.view_layer.update()
    prof, p = poses.profondeur_pointe(sc, vides, sol)
    mes["poses"]["mesure"] = {
        "angles": poses.consignes(mesure),
        "profondeur_pointe_mm": round(prof, 1),
        "pointe_mm": [round(c * 1000, 1) for c in p],
        "ecart_verticale_deg": round(poses.angle_sonde_verticale(vides), 2),
        "distance_sonde_chassis_mm": round(poses.distance_min(capteur, chassis, dg()), 1),
        "zone": terrain.zone_de(p.x * 1000)["nom"] if terrain.zone_de(p.x * 1000) else "hors planche",
    }
    mes["poses"]["approche"] = {"angles": poses.consignes(approche)}

    journal("animation 0–120 et garde minimale sur toute l'animation")
    poses.animer(sc, vides)
    mini, img_mini = 1e9, None
    for f in range(0, 121, 4):
        sc.frame_set(f)
        d = poses.distance_min(capteur, chassis, dg())
        if d < mini:
            mini, img_mini = d, f
    mes["animation"] = {"images": [0, 120], "distance_min_sonde_chassis_mm": round(mini, 1), "image": img_mini,
                        "pas_de_controle": 4}

    xt, _ = poses.cibles()
    terrain.terre_remuee(xt, 0.0, c_terrain, 50)
    journal("couples statiques")
    cpl = poses.couples(sc, vides, masse)
    from parametres import MG996R, SG90
    mes["couples"] = {
        k: {"couple_kgcm": round(v["couple_kgcm"], 2), "masse_portee_g": round(v["masse_portee_g"], 1),
            "detail": v["detail"]} for k, v in cpl.items()}
    cpl_m = poses.couples(sc, vides, masse, mesure)
    mes["couples_pose_mesure"] = {
        k: {"couple_pesanteur_kgcm": round(v["couple_kgcm"], 2), "levier_pointe_cm": round(v["levier_pointe_cm"], 2)}
        for k, v in cpl_m.items()}
    # Effort d'enfoncement admissible à la pointe (épaule = articulation la plus sollicitée)
    for k, ref in (("epaule", MG996R["couple_48"]), ("coude", MG996R["couple_48"]), ("poignet", SG90["couple_48"])):
        v = mes["couples_pose_mesure"][k]
        # Le poids du bras (en avant de l'articulation) aide l'enfoncement : la réaction du sol s'y oppose.
        dispo = ref + v["couple_pesanteur_kgcm"]
        v["effort_max_blocage_N"] = round(dispo / v["levier_pointe_cm"] * 9.81, 1) if v["levier_pointe_cm"] > 0.05 else None
        v["effort_max_50pc_N"] = round((ref / 2 + v["couple_pesanteur_kgcm"]) / v["levier_pointe_cm"] * 9.81, 1) if v["levier_pointe_cm"] > 0.05 else None
    mes["couples"]["reference"] = {"MG996R_4.8V": MG996R["couple_48"], "MG996R_6V": MG996R["couple_6"],
                                   "SG90_4.8V": SG90["couple_48"]}
    sc.frame_set(0)

    # ----------------------------------------------------------------------------- rendu
    journal("caméras, lumière, scène éclatée")
    appareil = rendu.reglages(sc, a.echantillons, a.pourcent)
    rendu.monde(sc)
    sc.frame_set(65)
    pointe = vides["Pointe_Sonde"].matrix_world.translation.copy()
    cams = rendu.cameras(sc, pointe)
    # vue éclatée : pose d'exposition, puis copies statiques
    sc.frame_set(0)
    poses.appliquer(vides, {"base": 0, "epaule": 20, "coude": 70, "poignet": 30, "sonde": 0})
    bpy.context.view_layer.update()
    dz = -80.0
    decal = {
        "Bras_00_Support_Servo_Base": (0, 0, dz), "Bras_01_Plateau_Tournant": (0, 0, dz + 45),
        "Bras_02_Segment_Epaule": (0, 60, dz + 45), "Bras_03_Segment_Coude": (0, 115, dz + 45),
        "Bras_04_Poignet": (0, 160, dz + 45), "Bras_05_Support_Sonde": (0, 205, dz + 45),
        "Boitier_01_Fond": (-30, 0, dz), "Boitier_02_Couvercle": (-30, 0, dz + 70),
    }
    for i, o in enumerate(BO["poussoirs"]):
        decal[o.name] = (-30, 0, dz + 40)
    etiquettes = {"Bras_00_Support_Servo_Base": "00 support base", "Bras_01_Plateau_Tournant": "01 plateau",
                  "Bras_02_Segment_Epaule": "02 épaule", "Bras_03_Segment_Coude": "03 coude",
                  "Bras_04_Poignet": "04 poignet", "Bras_05_Support_Sonde": "05 support sonde",
                  "Boitier_01_Fond": "boîtier", "Boitier_02_Couvercle": "couvercle"}
    porteur = {"MG996R_base": "Bras_00_Support_Servo_Base", "MG996R_epaule": "Bras_01_Plateau_Tournant",
               "MG996R_coude": "Bras_02_Segment_Epaule", "SG90_poignet": "Bras_03_Segment_Coude",
               "SG90_sonde": "Bras_04_Poignet"}
    pieces_ecl = [(o, decal[o.name]) for o in B["imprimees"] + BO["imprimees"] + BO["poussoirs"][1:] if o.name in decal]
    servos_ecl = [(s, decal[porteur[s.name]]) for s in B["servos"]]
    sc_ecl, cam4 = rendu.scene_eclatee(sc, pieces_ecl, servos_ecl, etiquettes)
    cams[4] = cam4
    sc.frame_set(0)

    # ----------------------------------------------------------------------------- pupitre de commande
    # Installé en dernier : les contrôles et la vue éclatée ont fini de poser les servos directement.
    # Case décochée par défaut : les rendus et l'animation restent identiques.
    journal("pupitre de commande du bras (5 curseurs)")
    import pupitre
    pup = pupitre.installer(sc, vides, transport)
    pupitre.vue_ouverture(sc, pup)
    journal("conduite au clavier (texte agrikin_conduite.py enregistré dans le .blend)")
    import conduite
    conduite.installer()

    # ----------------------------------------------------------------------------- enregistrement
    chemin_blend = os.path.join(RACINE, "agrikin_robot.blend")
    bpy.context.preferences.filepaths.save_version = 0  # pas de copie .blend1
    bpy.ops.wm.save_as_mainfile(filepath=chemin_blend, compress=True)
    journal(f"enregistré : {chemin_blend}")

    duree_construction = time.time() - T0
    stats = {"objets": len(bpy.data.objects),
             "achete": sum(1 for o in bpy.data.objects if o.get("statut") == "achete"),
             "simule": sum(1 for o in bpy.data.objects if o.get("statut") == "simule"),
             "sans_statut": [o.name for o in bpy.data.objects if "statut" not in o or "piece" not in o]}
    rapport = {"duree_construction_s": round(duree_construction, 1), "blender": bpy.app.version_string,
               "appareil_rendu": appareil, "stl": res_stl, "mesures": mes, "statistiques": stats,
               "rendus": {}}

    # ----------------------------------------------------------------------------- rendus
    fichiers = {1: "1_vue_ensemble_parcelle", 2: "2_robot_trois_quarts_avant", 3: "3_gros_plan_sonde_plantee",
                4: "4_vue_eclatee_pieces_imprimables", 5: "5_achete_opaque_simule_transparent"}
    images = {1: 65, 2: 40, 3: 65, 4: None, 5: 65}
    os.makedirs(os.path.join(RACINE, "rendus"), exist_ok=True)
    for n in a.liste:
        t = time.time()
        chemin = os.path.join(RACINE, "rendus", fichiers[n] + a.suffixe + ".png")
        if n == 4:
            rendu.rendre(sc_ecl, cams[4], chemin)
        else:
            if n == 5:
                rendu.mode_fantome(True)
            if n in (2, 3, 5):
                rendu.masquer_premier_plan(cams[n], rendu.CIBLES[n], 0.22 if n != 3 else 0.12)
            rendu.rendre(sc, cams[n], chemin, images[n])
            rendu.masquer_premier_plan(cams[n], rendu.CIBLES[n], actif=False)
            if n == 5:
                rendu.mode_fantome(False)
        rapport["rendus"][fichiers[n]] = round(time.time() - t, 1)
        journal(f"rendu {n} : {chemin} ({time.time() - t:.0f} s)")

    rapport["duree_totale_s"] = round(time.time() - T0, 1)
    nom_json = "controles.json" if not a.liste or not a.suffixe else f"controles{a.suffixe}.json"
    if os.path.exists(os.path.join(RACINE, "controles.json")) and not a.suffixe:
        # conserve les durées de rendus des passes précédentes
        try:
            ancien = json.load(open(os.path.join(RACINE, "controles.json")))
            for k, v in ancien.get("rendus", {}).items():
                rapport["rendus"].setdefault(k, v)
        except Exception:
            pass
    with open(os.path.join(RACINE, nom_json), "w") as f:
        json.dump(rapport, f, indent=2, ensure_ascii=False)
    journal(f"terminé en {rapport['duree_totale_s']} s (construction {duree_construction:.1f} s)")


main()
