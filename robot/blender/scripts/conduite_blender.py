"""Conduite du robot AgriKin au clavier, dans Blender (comme la maquette web).

Ce texte est enregistré dans agrikin_robot.blend sous le nom « agrikin_conduite.py », case « Enregistrer »
cochée : Blender l'exécute à l'ouverture du fichier si l'utilisateur clique « Autoriser l'exécution ».
Il ajoute l'onglet « AgriKin » dans le panneau latéral (touche N) de la vue 3D :
  - bouton « Conduire au clavier » : flèches ↑ ↓ avancer / reculer, ← → tourner,
    M prendre une mesure, F la vue suit le robot, V vue derrière le robot, Échap arrêter ;
  - bouton « Remettre le robot au départ ».

Le robot suit le relief (sable, planches), les roues tournent (différentiel au virage) et les obstacles
(rochers, arbre, citerne, souche, panneaux, clôture) l'arrêtent ; il glisse le long d'un obstacle comme dans la
maquette web. Les plantes ne bloquent pas (elles se couchent sous un vrai robot) : à éviter en conduisant.
Source dans le dépôt : robot/blender/scripts/conduite_blender.py (installé par conduite.py).
"""
import math
import time

import bpy
from mathutils import Euler, Matrix, Vector
from mathutils.bvhtree import BVHTree

VITESSE = 0.25                 # m/s, ordre de grandeur d'un châssis à moteurs TT
VIRAGE = math.radians(75)      # rad/s, rotation sur place
R_ROBOT = 0.16                 # m, rayon du disque qui enveloppe le robot (roues comprises)
R_ROUE = 0.033                 # m
DEMI_VOIE = 0.096              # m
DEMI_EMP = 0.085               # m
CLOTURE = (2.05, 1.28)         # m, demi-dimensions de l'enclos
PREFIXES_OBSTACLES = ("Rocher_", "Arbre_tronc", "Citerne", "Souche", "Panneau_zone_")
SOLS = ("Sol_sable", "Planche_A", "Planche_B", "Planche_C")
IMAGES_PAR_SECONDE = 30
IMPULSION = 0.15              # s : un appui bref fait quand même avancer un peu le robot
FIN_MESURE = 120
CASE = "Utiliser_les_curseurs"
NOMS = {"Rocher": "un rocher", "Arbre": "l'arbre", "Citerne": "la citerne", "Souche": "la souche",
        "Panneau": "un panneau"}

AVANT = {"UP_ARROW", "Z", "W"}
ARRIERE = {"DOWN_ARROW", "S"}
GAUCHE = {"LEFT_ARROW", "Q", "A"}
DROITE = {"RIGHT_ARROW", "D"}
TOUCHES = AVANT | ARRIERE | GAUCHE | DROITE

AIDE = "Conduite : ↑ ↓ avancer/reculer · ← → tourner · M mesure · F suivre · V vue arrière · Échap arrêter"


def obstacles():
    """Disques (nom, x, y, rayon) en m, calculés sur la partie basse (≤ 35 cm) de chaque obstacle."""
    res = []
    for o in bpy.data.objects:
        if o.type != "MESH" or not o.name.startswith(PREFIXES_OBSTACLES) or o.name.endswith("_texte"):
            continue
        mw = o.matrix_world
        pts = [mw @ v.co for v in o.data.vertices]
        if not pts:
            continue
        zmin = min(p.z for p in pts)
        bas = [p for p in pts if p.z <= zmin + 0.35] or pts
        xs, ys = [p.x for p in bas], [p.y for p in bas]
        cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
        r = max(math.hypot(p.x - cx, p.y - cy) for p in bas)
        res.append((o.name, cx, cy, r))
    return res


def arbre_du_sol():
    dg = bpy.context.evaluated_depsgraph_get()
    verts, polys = [], []
    for nom in SOLS:
        o = bpy.data.objects.get(nom)
        if o is None:
            continue
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        off, mw = len(verts), o.matrix_world
        verts += [mw @ v.co for v in me.vertices]
        polys += [[off + i for i in p.vertices] for p in me.polygons]
        ev.to_mesh_clear()
    return BVHTree.FromPolygons(verts, polys) if polys else None


class Conduite:
    """État et calcul d'un pas de conduite (utilisable aussi sans interface, pour les tests)."""

    def __init__(self, scene):
        self.scene = scene
        self.robot = bpy.data.objects["Robot"]
        self.roues = [o for o in bpy.data.objects if o.name.startswith("Roue_") and o.parent == self.robot]
        self.terre = bpy.data.objects.get("Terre_remuee_sonde")
        self.pupitre = bpy.data.objects.get("Pupitre_Bras")
        self.obs = obstacles()
        self.sol = arbre_du_sol()
        self.x, self.y = self.robot.location.x, self.robot.location.y
        self.cap = self.robot.rotation_euler.z
        h = self._assiette(self.x, self.y, self.cap)
        self.dz = self.robot.location.z - (h[0] if h else 0.0)
        self.bloque_par = None
        self.mesure = None            # image courante de la mesure en cours (float) ou None
        self._case = None

    # -- terrain
    def hauteur(self, x, y):
        if self.sol is None:
            return 0.0
        p, _n, _i, _d = self.sol.ray_cast(Vector((x, y, 5.0)), Vector((0.0, 0.0, -1.0)))
        return p.z if p else None

    def _assiette(self, x, y, cap):
        c, s = math.cos(cap), math.sin(cap)
        hf = self.hauteur(x + c * DEMI_EMP, y + s * DEMI_EMP)
        hb = self.hauteur(x - c * DEMI_EMP, y - s * DEMI_EMP)
        hg = self.hauteur(x - s * DEMI_VOIE, y + c * DEMI_VOIE)
        hd = self.hauteur(x + s * DEMI_VOIE, y - c * DEMI_VOIE)
        if None in (hf, hb, hg, hd):
            return None
        tangage = math.atan2(hb - hf, 2 * DEMI_EMP)
        roulis = math.atan2(hg - hd, 2 * DEMI_VOIE)
        return (hf + hb + hg + hd) / 4, tangage, roulis

    def libre(self, x, y):
        if abs(x) > CLOTURE[0] - R_ROBOT or abs(y) > CLOTURE[1] - R_ROBOT:
            self.bloque_par = "la clôture"
            return False
        for nom, ox, oy, r in self.obs:
            if math.hypot(x - ox, y - oy) < r + R_ROBOT:
                self.bloque_par = NOMS.get(nom.split("_")[0], "un obstacle")
                return False
        if self.hauteur(x, y) is None:
            self.bloque_par = "le bord du terrain"
            return False
        return True

    # -- un pas de conduite
    def pas(self, dt, avance, tourne):
        """avance, tourne ∈ {-1, 0, 1}. Renvoie True si le robot est bloqué par un obstacle."""
        self.bloque_par = None
        if self.mesure is not None:
            return False
        dcap = tourne * VIRAGE * dt
        cap = self.cap + dcap
        d = avance * VITESSE * dt
        nx, ny = self.x + math.cos(cap) * d, self.y + math.sin(cap) * d
        if self.libre(nx, ny):
            px, py = nx, ny
        elif self.libre(nx, self.y):
            px, py = nx, self.y
        elif self.libre(self.x, ny):
            px, py = self.x, ny
        else:
            px, py = self.x, self.y
        fait = math.hypot(px - self.x, py - self.y)
        bloque = d != 0 and fait < 0.5 * abs(d)
        # Rotation des roues : distance parcourue par chaque côté (différentiel)
        signe = 1.0 if d >= 0 else -1.0
        for o in self.roues:
            cote = 1.0 if o.location.y > 0 else -1.0
            s = signe * fait - cote * dcap * DEMI_VOIE
            o.rotation_euler.y += s / R_ROUE
        self.x, self.y, self.cap = px, py, cap
        self.appliquer()
        return bloque

    def appliquer(self):
        a = self._assiette(self.x, self.y, self.cap)
        z, tangage, roulis = a if a else (self.robot.location.z - self.dz, 0.0, 0.0)
        self.robot.location = (self.x, self.y, z + self.dz)
        self.robot.rotation_euler = Euler((roulis, tangage, self.cap), "XYZ")
        if self.terre is not None:
            self.terre.matrix_world = Matrix.Translation((self.x, self.y, z + self.dz)) @ Matrix.Rotation(self.cap, 4, "Z")

    # -- mesure (rejoue l'animation 0–120 du bras)
    def lancer_mesure(self):
        if self.mesure is not None:
            return
        if self.pupitre is not None:
            self._case = bool(self.pupitre.get(CASE, False))
            self.pupitre[CASE] = False
            self.pupitre.update_tag()
        self.mesure = 0.0
        self.scene.frame_set(0)

    def avancer_mesure(self, dt):
        if self.mesure is None:
            return False
        self.mesure += IMAGES_PAR_SECONDE * dt
        if self.mesure >= FIN_MESURE:
            self.mesure = None
            self.scene.frame_set(0)
            if self.pupitre is not None and self._case is not None:
                self.pupitre[CASE] = self._case
                self.pupitre.update_tag()
            return True
        self.scene.frame_set(int(self.mesure))
        return False


class AGRIKIN_OT_conduire(bpy.types.Operator):
    bl_idname = "agrikin.conduire"
    bl_label = "Conduire au clavier"
    bl_description = "Conduis le robot avec les flèches du clavier ; Échap pour arrêter"

    def invoke(self, context, event):
        if context.area is None or context.area.type != "VIEW_3D":
            self.report({"ERROR"}, "Lance la conduite depuis la vue 3D (panneau N, onglet AgriKin)")
            return {"CANCELLED"}
        if bpy.data.objects.get("Robot") is None:
            self.report({"ERROR"}, "Objet « Robot » introuvable dans la scène")
            return {"CANCELLED"}
        self.c = Conduite(context.scene)
        self.zone = context.area
        self.r3d = context.space_data.region_3d
        self.enfoncees = set()
        self.appuis = {}
        self.suivre = False
        self.derriere = False
        self.message_jusqua = 0.0
        self.t = time.perf_counter()
        wm = context.window_manager
        self.minuteur = wm.event_timer_add(1 / 30, window=context.window)
        wm.modal_handler_add(self)
        self._entete(AIDE)
        return {"RUNNING_MODAL"}

    def _entete(self, texte):
        try:
            self.zone.header_text_set(texte)
        except (ReferenceError, AttributeError):
            pass

    def _vue(self):
        if not (self.suivre or self.derriere):
            return
        r = self.c.robot.location
        self.r3d.view_location = (r.x, r.y, r.z + 0.12)
        if self.derriere:
            self.r3d.view_rotation = Euler((math.radians(72), 0.0, self.c.cap - math.pi / 2)).to_quaternion()
            self.r3d.view_distance = 0.95

    def modal(self, context, event):
        if event.type == "TIMER":
            now = time.perf_counter()
            dt, self.t = min(0.1, now - self.t), now
            if self.c.mesure is not None:
                if self.c.avancer_mesure(dt):
                    self._entete(AIDE)
            else:
                actives = set(self.enfoncees) | {k for k, t in self.appuis.items() if now - t < IMPULSION}
                av = (1 if actives & AVANT else 0) - (1 if actives & ARRIERE else 0)
                to = (1 if actives & GAUCHE else 0) - (1 if actives & DROITE else 0)
                if av or to:
                    if self.c.pas(dt, av, to):
                        self._entete(f"Obstacle ! Le robot est bloqué par {self.c.bloque_par}. Recule ou tourne.")
                        self.message_jusqua = now + 1.5
                    elif now > self.message_jusqua:
                        self._entete(AIDE)
            self._vue()
            try:
                self.zone.tag_redraw()
            except ReferenceError:
                pass
            return {"PASS_THROUGH"}
        if event.type in TOUCHES:
            if event.value == "PRESS":
                self.enfoncees.add(event.type)
                self.appuis[event.type] = time.perf_counter()
            elif event.value == "RELEASE":
                self.enfoncees.discard(event.type)
            return {"RUNNING_MODAL"}
        if event.value == "PRESS":
            if event.type == "M":
                self.enfoncees.clear()
                self.appuis.clear()
                self.c.lancer_mesure()
                self._entete("Mesure en cours : le bras plante la sonde dans le sol…")
                return {"RUNNING_MODAL"}
            if event.type == "F":
                self.suivre = not self.suivre
                self.derriere = False if not self.suivre else self.derriere
                return {"RUNNING_MODAL"}
            if event.type == "V":
                self.derriere = not self.derriere
                self.suivre = self.suivre or self.derriere
                return {"RUNNING_MODAL"}
            if event.type == "ESC":
                self.terminer(context)
                return {"FINISHED"}
        return {"PASS_THROUGH"}

    def terminer(self, context):
        context.window_manager.event_timer_remove(self.minuteur)
        if self.c.mesure is not None:
            self.c.mesure = FIN_MESURE
            self.c.avancer_mesure(0)
        self._entete(None)


class AGRIKIN_OT_retour(bpy.types.Operator):
    bl_idname = "agrikin.retour_depart"
    bl_label = "Remettre le robot au départ"
    bl_description = "Replace le robot au centre de l'allée, roues et bras au repos"
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        robot = bpy.data.objects.get("Robot")
        if robot is None:
            return {"CANCELLED"}
        robot.location = (0.0, 0.0, 0.0)
        robot.rotation_euler = (0.0, 0.0, 0.0)
        for o in bpy.data.objects:
            if o.name.startswith("Roue_") and o.parent == robot:
                o.rotation_euler.y = 0.0
        terre = bpy.data.objects.get("Terre_remuee_sonde")
        if terre is not None:
            terre.matrix_world = Matrix.Identity(4)
        context.scene.frame_set(0)
        return {"FINISHED"}


class AGRIKIN_PT_conduite(bpy.types.Panel):
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "AgriKin"
    bl_label = "Conduire le robot"

    def draw(self, context):
        lay = self.layout
        col = lay.column()
        col.scale_y = 1.8
        col.operator("agrikin.conduire", icon="PLAY")
        boite = lay.box().column(align=True)
        for ligne in ("↑  ↓   avancer / reculer", "←  →   tourner", "M   prendre une mesure",
                      "F   la vue suit le robot", "V   vue derrière le robot", "Échap   arrêter de conduire"):
            boite.label(text=ligne)
        lay.operator("agrikin.retour_depart", icon="LOOP_BACK")


CLASSES = (AGRIKIN_OT_conduire, AGRIKIN_OT_retour, AGRIKIN_PT_conduite)


def register():
    for c in CLASSES:
        if hasattr(bpy.types, c.__name__):
            try:
                bpy.utils.unregister_class(getattr(bpy.types, c.__name__))
            except RuntimeError:
                pass
        bpy.utils.register_class(c)


def unregister():
    for c in reversed(CLASSES):
        if hasattr(bpy.types, c.__name__):
            bpy.utils.unregister_class(getattr(bpy.types, c.__name__))


register()
