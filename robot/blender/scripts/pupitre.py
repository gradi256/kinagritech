"""Pupitre de commande du bras : 5 curseurs (degrés) utilisables dans Blender sans script ni module.

Principe :
- l'objet vide « Pupitre_Bras » porte les curseurs Base, Epaule, Coude, Poignet, Sonde et la case
  « Utiliser_les_curseurs » ;
- l'animation de la prise de mesure (images 0 à 120) est recopiée dans des propriétés cachées anim_* du pupitre ;
- chaque servo est piloté par un pilote (driver) à expression simple :
      radians(c * curseur + (1 - c) * anim)
  c = case cochée (1) ou non (0). Case décochée : l'animation joue comme avant. Case cochée : les curseurs
  commandent le bras et la timeline ne les écrase plus.
Les expressions simples sont évaluées par Blender sans exécution de Python : aucune autorisation de script
n'est demandée à l'ouverture du fichier.
"""
import math

import bpy

from parametres import PLAGES
from poses import ORDRE, VIDES

NOMS = {"base": "Base", "epaule": "Epaule", "coude": "Coude", "poignet": "Poignet", "sonde": "Sonde"}
AXE = {"base": 2, "epaule": 1, "coude": 1, "poignet": 1, "sonde": 2}  # indice de rotation_euler piloté
AIDE = {
    "base": "Rotation de la base autour de la verticale (degrés). Consigne servo = 90 + angle.",
    "epaule": "Inclinaison de l'épaule depuis la verticale, > 0 vers l'avant (degrés). Consigne = 90 + angle.",
    "coude": "Pliage du coude, > 0 vers l'avant et le bas (degrés). Consigne servo = angle.",
    "poignet": "Pliage du poignet (degrés). Consigne servo = 90 + angle.",
    "sonde": "Rotation de la sonde sur son axe (degrés). Consigne servo = 90 + angle.",
}
CASE = "Utiliser_les_curseurs"


def _fcurves(action):
    try:
        return list(action.fcurves)
    except AttributeError:  # actions « en couches » (Blender ≥ 4.4)
        return [fc for layer in action.layers for strip in layer.strips for cb in strip.channelbags for fc in cb.fcurves]


def installer(scene, vides, depart):
    """Crée le pupitre, transfère l'animation des servos et installe les pilotes. `depart` : angles initiaux."""
    pup = bpy.data.objects.new("Pupitre_Bras", None)
    pup.empty_display_type = "CUBE"
    pup.empty_display_size = 0.02
    pup.location = (-0.30, -0.30, 0.02)
    pup.hide_render = True
    scene.collection.objects.link(pup)
    pup["statut"] = "outil"
    pup["piece"] = "Pupitre de commande du bras"

    pup[CASE] = False
    pup.id_properties_ui(CASE).update(description="Cochée : les 5 curseurs commandent le bras. Décochée : l'animation 0–120 joue.")
    for k in ORDRE:
        lo, hi = PLAGES[k]
        pup[NOMS[k]] = float(round(depart[k], 1))
        pup.id_properties_ui(NOMS[k]).update(min=lo, max=hi, soft_min=lo, soft_max=hi, step=100, precision=1, description=AIDE[k])
        pup["anim_" + k] = 0.0

    # Recopie de l'animation des servos dans les propriétés anim_* (degrés), image par image
    for f in range(scene.frame_start, scene.frame_end + 1):
        scene.frame_set(f)
        for k, n in zip(ORDRE, VIDES):
            pup["anim_" + k] = math.degrees(vides[n].rotation_euler[AXE[k]])
            pup.keyframe_insert(f'["anim_{k}"]', frame=f)
    if pup.animation_data and pup.animation_data.action:
        for fc in _fcurves(pup.animation_data.action):
            for kp in fc.keyframe_points:
                kp.interpolation = "LINEAR"

    # Les servos perdent leurs images clés : ce sont les pilotes qui les positionnent désormais
    for k, n in zip(ORDRE, VIDES):
        o = vides[n]
        o.animation_data_clear()
        fc = o.driver_add("rotation_euler", AXE[k])
        drv = fc.driver
        drv.type = "SCRIPTED"
        for nom_var, chemin in (("c", f'["{CASE}"]'), ("m", f'["{NOMS[k]}"]'), ("a", f'["anim_{k}"]')):
            v = drv.variables.new()
            v.name = nom_var
            v.type = "SINGLE_PROP"
            v.targets[0].id_type = "OBJECT"
            v.targets[0].id = pup
            v.targets[0].data_path = chemin
        drv.expression = "radians(c * m + (1 - c) * a)"
        # Les autres axes restent à zéro (rotation d'un seul axe par servo)
        for i in range(3):
            if i != AXE[k]:
                o.rotation_euler[i] = 0.0

    scene.frame_set(scene.frame_start)
    return pup


def vue_ouverture(scene, pup, camera_nom="Cam_2_Trois_quarts", cible=(0.0, 0.0, 0.15)):
    """Réglages d'ouverture : couleurs (aperçu des matériaux), panneau latéral ouvert, pupitre sélectionné."""
    cam = bpy.data.objects.get(camera_nom)
    if cam:
        scene.camera = cam
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    pup.select_set(True)
    bpy.context.view_layer.objects.active = pup
    from mathutils import Euler
    for ecran in bpy.data.screens:
        for zone in ecran.areas:
            if zone.type != "VIEW_3D":
                continue
            esp = zone.spaces[0]
            esp.shading.type = "MATERIAL"
            if ecran.name == "Layout":
                esp.show_region_ui = True
                r3d = esp.region_3d
                r3d.view_perspective = "PERSP"
                r3d.view_location = cible
                r3d.view_distance = 1.1
                r3d.view_rotation = Euler((math.radians(62), 0.0, math.radians(125))).to_quaternion()
