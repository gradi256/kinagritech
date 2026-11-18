"""Caméras, éclairage (ciel procédural + soleil), réglages Cycles et les cinq rendus PNG.

1 vue d'ensemble de la parcelle ; 2 robot de trois quarts avant ; 3 gros plan sur la sonde plantée ;
4 vue éclatée des pièces imprimables (scène « Eclate ») ; 5 matériel simulé semi-transparent, acheté opaque.
"""
import math
import os

import bpy
from mathutils import Matrix, Vector

import materiaux as MAT
from outils import M, collection, marquer, multi, boite, texte, cylindre
from parametres import mm

SOLEIL_ELEV, SOLEIL_AZ = 48.0, 215.0  # degrés


def reglages(scene, echantillons=128, pourcent=100):
    scene.render.engine = "CYCLES"
    cy = scene.cycles
    prefs = bpy.context.preferences.addons["cycles"].preferences
    gpu = False
    try:
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for d in prefs.devices:
            d.use = d.type == "METAL"
            gpu = gpu or d.use
    except Exception:
        gpu = False
    cy.device = "GPU" if gpu else "CPU"
    cy.samples = echantillons
    cy.use_adaptive_sampling = True
    cy.adaptive_threshold = 0.02
    cy.use_denoising = True
    try:
        cy.denoiser = "OPENIMAGEDENOISE"
    except TypeError:
        pass
    cy.max_bounces = 8
    cy.transparent_max_bounces = 24
    cy.caustics_reflective = cy.caustics_refractive = False
    scene.render.use_persistent_data = True
    scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
    scene.render.resolution_percentage = pourcent
    scene.render.image_settings.file_format = "PNG"
    scene.render.film_transparent = False
    try:
        scene.view_settings.view_transform = "AgX"
        scene.view_settings.look = "AgX - Medium High Contrast"
    except TypeError:
        pass
    return "GPU Metal" if gpu else "CPU"


def monde(scene):
    w = bpy.data.worlds.new("Ciel_Kinshasa")
    w.use_nodes = True
    nt = w.node_tree
    bg = nt.nodes["Background"]
    sky = nt.nodes.new("ShaderNodeTexSky")
    sky.sky_type = "MULTIPLE_SCATTERING"
    sky.sun_disc = False
    sky.sun_elevation = math.radians(SOLEIL_ELEV)
    sky.sun_rotation = math.radians(SOLEIL_AZ)
    sky.altitude = 300.0
    sky.air_density = 1.2
    sky.aerosol_density = 2.0
    nt.links.new(sky.outputs["Color"], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = 0.15
    scene.world = w
    # Soleil aligné sur le ciel
    sd = bpy.data.lights.new("Soleil", "SUN")
    sd.energy = 3.0
    sd.angle = math.radians(1.2)
    sd.color = (1.0, 0.96, 0.9)
    so = bpy.data.objects.new("Soleil", sd)
    so.rotation_euler = (math.radians(90 - SOLEIL_ELEV), 0, math.radians(SOLEIL_AZ + 90))
    scene.collection.objects.link(so)
    marquer(so, "simule", "Rendu")
    return w


def camera(nom, position, cible, focale=35.0, scene=None, ouverture=None, mise_au_point=None):
    scene = scene or bpy.context.scene
    cd = bpy.data.cameras.new(nom)
    cd.lens = focale
    cd.clip_start = 0.005
    cd.clip_end = 200.0
    if ouverture:
        cd.dof.use_dof = True
        cd.dof.aperture_fstop = ouverture
        cd.dof.focus_distance = mise_au_point or (Vector(position) - Vector(cible)).length
    co = bpy.data.objects.new(nom, cd)
    co.location = position
    d = (Vector(cible) - Vector(position)).normalized()
    co.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(co)
    marquer(co, "simule", "Rendu")
    return co


CIBLES = {}


def cameras(scene, pointe):
    p = pointe
    CIBLES.update({1: (0.2, 0.05, 0.0), 2: (0.08, 0.0, 0.12), 3: (p.x - 0.01, p.y, 0.03), 5: (0.04, 0.0, 0.11)})
    return {
        1: camera("Cam_1_Vue_ensemble", (-1.75, -3.55, 2.55), CIBLES[1], 30.0),
        2: camera("Cam_2_Trois_quarts", (0.56, -0.43, 0.235), CIBLES[2], 40.0, ouverture=5.6),
        3: camera("Cam_3_Sonde", (p.x + 0.17, p.y + 0.27, 0.085), CIBLES[3], 60.0, ouverture=5.6),
        5: camera("Cam_5_Achete_simule", (0.42, 0.40, 0.30), CIBLES[5], 38.0),
    }


def masquer_premier_plan(cam, cible, rayon=0.2, actif=True):
    """Rend invisibles pour la caméra (ombres conservées) les plantes entre la caméra et le sujet."""
    a = Vector((cam.location.x, cam.location.y))
    b = Vector(cible[:2])
    ab = b - a
    for o in bpy.data.objects:
        if not o.name.startswith(("Plante_", "Touffe_")):
            continue
        if not actif:
            o.visible_camera = True
            continue
        p = Vector((o.location.x, o.location.y))
        t = max(0.0, min(1.0, (p - a).dot(ab) / ab.length_squared))
        if (a + ab * t - p).length < rayon and t < 1.05:
            o.visible_camera = False


def rendre(scene, cam, chemin, image=None):
    scene.camera = cam
    if image is not None:
        scene.frame_set(image)
    scene.render.filepath = chemin
    bpy.ops.render.render(write_still=True, scene=scene.name)
    return chemin


# ---------------------------------------------------------------------------------------------
# Mode « acheté / simulé » (rendu 5)
# ---------------------------------------------------------------------------------------------

COLLECTIONS_ROBOT = ("Achete", "Simule", "Bras", "Boitier")


def _objets_robot():
    vus = set()
    for nom in COLLECTIONS_ROBOT:
        c = bpy.data.collections.get(nom)
        if c is None:
            continue
        for o in c.all_objects:
            if o.name not in vus and o.type in ("MESH", "CURVE", "FONT"):
                vus.add(o.name)
                yield o


def mode_fantome(actif):
    for o in _objets_robot():
        if o.get("statut") != "simule" or not o.material_slots:
            continue
        for s in o.material_slots:
            if actif:
                src = s.material
                s.link = "OBJECT"
                s.material = MAT.fantome(src) if src else MAT.fantome(MAT.obtenir("gris"))
            else:
                s.material = None
                s.link = "DATA"


# ---------------------------------------------------------------------------------------------
# Vue éclatée (scène séparée)
# ---------------------------------------------------------------------------------------------


def scene_eclatee(source, imprimees, servos, etiquettes):
    """Copies liées des pièces imprimées, écartées le long de leur axe de montage, sur fond studio."""
    sc = bpy.data.scenes.new("Eclate")
    sc.world = source.world
    reglages(sc, source.cycles.samples, source.render.resolution_percentage)
    coll = bpy.data.collections.new("Eclate")
    sc.collection.children.link(coll)
    objs = []
    for src, decal in imprimees:
        o = bpy.data.objects.new(src.name + "_eclate", src.data)
        o.matrix_world = Matrix.Translation(Vector(decal) / 1000.0) @ src.matrix_world
        coll.objects.link(o)
        for k in src.keys():
            o[k] = src[k]
        objs.append(o)
        nom = etiquettes.get(src.name)
        if nom:
            c = o.matrix_world.translation
            bb = [o.matrix_world @ Vector(v) for v in src.bound_box]
            haut = max(v.z for v in bb)
            t = texte(src.name + "_etiquette", nom, 11.0, M(c.x * 1000, c.y * 1000 + 0, haut * 1000 + 14) @ _face_camera(),
                      coll, "simule", "Rendu", MAT.obtenir("noir"))
            objs.append(t)
    for src, decal in servos:
        o = bpy.data.objects.new(src.name + "_eclate", src.data)
        o.matrix_world = Matrix.Translation(Vector(decal) / 1000.0) @ src.matrix_world
        coll.objects.link(o)
        for s in o.material_slots:
            s.link = "OBJECT"
            s.material = MAT.fantome(s.material or MAT.obtenir("gris"), 0.28, "#5a6aa8")
        marquer(o, "simule", src.get("piece", "Servomoteurs"))
    # Fond studio arrondi
    import bmesh
    bm = bmesh.new()
    prof = [(-3.0, -1.2, 0.0)]
    for k in range(9):
        a = math.radians(90 * k / 8)
        prof.append((-3.0, 0.6 + 0.6 * math.sin(a), 0.6 * (1 - math.cos(a))))
    prof.append((-3.0, 1.2, 1.6))
    vs = []
    for x in (-3.0, 3.0):
        vs.append([bm.verts.new((x, y, z)) for _, y, z in prof])
    for i in range(len(prof) - 1):
        bm.faces.new((vs[0][i], vs[1][i], vs[1][i + 1], vs[0][i + 1]))
    me = bpy.data.meshes.new("Fond_studio")
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    fond = bpy.data.objects.new("Fond_studio", me)
    m = bpy.data.materials.new("Fond studio")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = MAT.lin("#e9ebe6")
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    me.materials.append(m)
    coll.objects.link(fond)
    marquer(fond, "simule", "Rendu")
    for nom, pos, e, taille in (("Boite_gauche", (-0.5, -0.9, 1.1), 45.0, 1.6), ("Boite_droite", (0.9, -0.3, 0.9), 22.0, 1.2),
                                ("Boite_haut", (0.0, 0.2, 1.6), 30.0, 2.0)):
        ld = bpy.data.lights.new(nom, "AREA")
        ld.energy = e
        ld.size = taille
        lo = bpy.data.objects.new(nom, ld)
        lo.location = pos
        d = (Vector((0.0, 0.05, 0.15)) - Vector(pos)).normalized()
        lo.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
        coll.objects.link(lo)
        marquer(lo, "simule", "Rendu")
    # Cadrage automatique sur l'ensemble des pièces
    pts = []
    for o in objs:
        pts += [o.matrix_world @ Vector(v) for v in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    c = (lo + hi) / 2
    r = (hi - lo).length / 2
    focale = 50.0
    vfov = 2 * math.atan(math.tan(math.atan(18.0 / focale)) * 9 / 16)
    d = Vector((0.78, -0.88, 0.62)).normalized()
    cam = camera("Cam_4_Eclate", tuple(c + d * (r / math.sin(vfov / 2) * 0.6)), tuple(c - Vector((0, 0, 0.03))), focale, scene=sc)
    return sc, cam


def _face_camera():
    """Orientation des étiquettes : lisibles depuis la caméra de la vue éclatée."""
    return Matrix.Rotation(math.radians(42), 4, "Z") @ Matrix.Rotation(math.radians(65), 4, "X")
