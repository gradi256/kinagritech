"""Parcelle sableuse, planches A/B/C labourées, plantes procédurales, rochers, arbre, citerne, souche, clôture.

Même plan général que la maquette web (unités converties de cm en mm, axe Z three.js → -Y Blender) :
planches de 1,16 m le long de Y, rangs à Y = ±240 et ±440 mm, allée centrale où roule le robot (X).
Tout est procédural et reproductible (graine fixée). Les objets du décor portent statut = « simule »
et piece = « Terrain (décor) » (le terrain n'est pas du matériel acheté).
"""
import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

import materiaux as MAT
from outils import M, boite, cylindre, marquer, multi, objet, prisme, rect_arrondi, sphere, texte, tube
from parametres import GRAINE, TERRAIN, ZONES, mm

SIM = "simule"
DECOR = "Terrain (décor)"
Z_SABLE = -15.0
PLANCHE_HY = TERRAIN["planche_l"] / 2


def _bruit(x, y, echelle, octaves=4, graine=0.0):
    """Bruit fractal déterministe dans [-1, 1] (coordonnées en mm)."""
    p = Vector((x / echelle + graine * 17.3, y / echelle - graine * 9.1, graine * 3.7))
    return noise.fractal(p, 0.55, 2.0, octaves, noise_basis="PERLIN_ORIGINAL")


def _lisse(a, b, t):
    t = max(0.0, min(1.0, (t - a) / (b - a)))
    return t * t * (3 - 2 * t)


def hauteur_planche(x, y, zone):
    """Hauteur du sol labouré (mm) : allée aplanie, buttes sur les rangs, bords qui rejoignent le sable."""
    ay = abs(y)
    buttes = 0.0
    for yr in TERRAIN["rangs"]:
        d = abs(y - yr)
        if d < 100:
            buttes = max(buttes, 32.0 * math.cos(math.pi * d / 200.0) ** 2)
    buttes *= _lisse(TERRAIN["allee"], TERRAIN["allee"] + 25, ay)
    mottes = 5.0 * _bruit(x, y, 45.0, 4, 1.0) + 2.5 * _bruit(x, y, 12.0, 2, 2.0)
    sillons = 3.0 * math.sin(y / 18.0) * _lisse(TERRAIN["allee"], TERRAIN["allee"] + 25, ay)
    allee = 1.2 * _bruit(x, y, 30.0, 2, 3.0)  # allée tassée par le passage
    h = buttes + sillons + (mottes if ay > TERRAIN["allee"] else allee)
    bord = min(_lisse(0, 60, x - (zone["x0"] + 30)), _lisse(0, 60, zone["x1"] - 30 - x), _lisse(0, 60, PLANCHE_HY - ay))
    return Z_SABLE + 2 + (h - Z_SABLE - 2) * bord


def hauteur_sable(x, y):
    return Z_SABLE + 6.0 * _bruit(x, y, 400.0, 3, 5.0) + 1.5 * _bruit(x, y, 40.0, 2, 6.0)


def zone_de(x):
    for z in ZONES:
        if z["x0"] + 30 <= x <= z["x1"] - 30:
            return z
    return None


def sol_z(x, y):
    """Hauteur du sol en (x, y) mm, planche ou sable."""
    z = zone_de(x)
    if z is not None and abs(y) <= PLANCHE_HY:
        return max(hauteur_planche(x, y, z), hauteur_sable(x, y))
    return hauteur_sable(x, y)


def _grille(nom, x0, x1, y0, y1, pas, fz, coll, mat):
    nx, ny = int(round((x1 - x0) / pas)), int(round((y1 - y0) / pas))
    bm = bmesh.new()
    vs = []
    for j in range(ny + 1):
        ligne = []
        for i in range(nx + 1):
            x, y = x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny
            ligne.append(bm.verts.new((mm(x), mm(y), mm(fz(x, y)))))
        vs.append(ligne)
    for j in range(ny):
        for i in range(nx):
            bm.faces.new((vs[j][i], vs[j][i + 1], vs[j + 1][i + 1], vs[j + 1][i]))
    return objet(nom, bm, coll, SIM, DECOR, mat, lisse=True, angle=80)


# ---------------------------------------------------------------------------------------------
# Plantes (rubans de feuilles le long d'une nervure courbée)
# ---------------------------------------------------------------------------------------------


def ruban(bm, pts, largeurs, nref, pli=0.15, ondulation=0.0, rng=None):
    """Feuille : surface à 3 colonnes (bord, nervure, bord) le long des points (mm)."""
    rang = []
    n = len(pts)
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, n - 1)] - pts[max(i - 1, 0)]).normalized()
        s = t.cross(nref)
        if s.length < 1e-6:
            s = t.orthogonal()
        s.normalize()
        nn = s.cross(t).normalized()
        w = largeurs[i] / 2
        ond = ondulation * w * math.sin(i * 2.3 + (rng.random() * 6 if rng else 0))
        g = p - s * w + nn * (pli * w + ond)
        d = p + s * w + nn * (pli * w - ond)
        rang.append([bm.verts.new(g / 1000.0), bm.verts.new(p / 1000.0), bm.verts.new(d / 1000.0)])
    for i in range(n - 1):
        for k in range(2):
            bm.faces.new((rang[i][k], rang[i][k + 1], rang[i + 1][k + 1], rang[i + 1][k]))


def courbe_feuille(base, azimut, incl, longueur, gravite, seg=14):
    d = Vector((math.cos(azimut) * math.sin(incl), math.sin(azimut) * math.sin(incl), math.cos(incl)))
    pts = [Vector(base)]
    pas = longueur / seg
    for _ in range(seg):
        d = (d + Vector((0, 0, -gravite))).normalized()
        pts.append(pts[-1] + d * pas)
    return pts


def plante_mais(nom, x, y, rng, coll, seche=False):
    if seche:
        h, nf, lg, lw, grav = rng.uniform(150, 220), rng.randint(5, 7), (90, 140), (12, 17), 0.12
    else:
        h, nf, lg, lw, grav = rng.uniform(300, 430), rng.randint(7, 9), (170, 260), (24, 34), 0.055
    z0 = sol_z(x, y)

    def tige(bm):
        cylindre(bm, 7.0 if not seche else 4.0, h, 0, 0, h / 2 - 5, seg=10, r2=3.5 if not seche else 2.2)

    def feuilles(bm):
        for i in range(nf):
            zf = h * (0.12 + 0.8 * i / nf)
            az = i * math.radians(180) + rng.uniform(-0.35, 0.35)
            L = rng.uniform(*lg) * (1.0 - 0.35 * i / nf)
            pts = courbe_feuille((0, 0, zf), az, math.radians(rng.uniform(25, 45)), L, grav * rng.uniform(0.8, 1.3))
            W = rng.uniform(*lw)
            larg = [W * (1 - (k / 14) ** 2.2) * (0.5 + 0.5 * min(1.0, k / 3)) + 0.6 for k in range(len(pts))]
            ruban(bm, pts, larg, Vector((0, 0, 1)), pli=0.45 if seche else 0.18,
                  ondulation=0.05 if seche else 0.12, rng=rng)
        # cornet de feuilles du sommet
        for k in range(2):
            pts = courbe_feuille((0, 0, h - 8), rng.uniform(0, 6.28), math.radians(8), 45 if not seche else 20, 0.0, 6)
            ruban(bm, pts, [6 - j * 0.8 for j in range(7)], Vector((1, 0, 0)), pli=0.6)

    parties = [(MAT.obtenir("tige_seche" if seche else "tige_mais"), tige),
               (MAT.obtenir("feuille_seche" if seche else "feuille_mais"), feuilles)]
    if not seche and rng.random() < 0.45:
        ze = h * 0.5
        az = rng.uniform(0, 6.28)
        m = Matrix.Rotation(az, 4, "Z") @ Matrix.Translation((mm(9), 0, mm(ze))) @ Matrix.Rotation(math.radians(28), 4, "Y")

        def epi(bm):
            cylindre(bm, 11.0, 80.0, 0, 0, 40, seg=14, r2=6.0, m=m)

        def spathes(bm):
            for k in range(4):
                a = k * math.pi / 2
                pts = [m @ Vector((mm(13 * math.cos(a)), mm(13 * math.sin(a)), mm(z))) * 1000 for z in (0, 25, 55, 85, 100)]
                ruban(bm, pts, [12, 18, 16, 9, 2], (m.to_3x3() @ Vector((math.cos(a), math.sin(a), 0))), pli=-0.4)

        def soies(bm):
            cylindre(bm, 3.0, 22.0, 0, 0, 108, seg=8, r2=6.0, m=m)

        parties += [(MAT.obtenir("epi"), epi), (MAT.obtenir("feuille_mais"), spathes), (MAT.obtenir("soie"), soies)]
    return multi(nom, parties, coll, SIM, DECOR, m=M(x, y, z0, rz=rng.uniform(0, 360)), lisse=True, angle=60)


def plante_feuillue(nom, x, y, rng, coll):
    z0 = sol_z(x, y)
    nf = rng.randint(11, 15)

    def feuilles(bm):
        for i in range(nf):
            az = i * 2.39996 + rng.uniform(-0.2, 0.2)
            interieur = i / nf
            L = rng.uniform(110, 160) * (1.0 - 0.45 * interieur)
            incl = math.radians(rng.uniform(55, 72) - 35 * interieur)
            pts = courbe_feuille((0, 0, 8 + 20 * interieur), az, incl, L, 0.07 * (1 - interieur), seg=12)
            W = rng.uniform(55, 80) * (1.0 - 0.35 * interieur)
            larg = [W * math.sin(math.pi * (0.06 + 0.9 * k / 12)) ** 0.8 + 2 for k in range(len(pts))]
            larg[0] = 6.0
            ruban(bm, pts, larg, Vector((0, 0, 1)), pli=0.32, ondulation=0.22, rng=rng)

    def coeur(bm):
        cylindre(bm, 10.0, 25.0, 0, 0, 10, seg=10, r2=6.0)

    return multi(nom, [(MAT.obtenir("feuille_legume"), feuilles), (MAT.obtenir("tige_mais"), coeur)],
                 coll, SIM, DECOR, m=M(x, y, z0, rz=rng.uniform(0, 360)), lisse=True, angle=60)


# ---------------------------------------------------------------------------------------------
# Éléments de décor
# ---------------------------------------------------------------------------------------------


def _deformer(bm, amplitude, echelle, graine):
    for v in bm.verts:
        p = v.co * 1000.0
        d = noise.fractal(Vector((p.x / echelle + graine, p.y / echelle, p.z / echelle)), 0.6, 2.0, 4, noise_basis="PERLIN_ORIGINAL")
        n = v.co.normalized() if v.co.length > 0 else Vector((0, 0, 1))
        v.co += n * mm(amplitude * d)


def rocher(nom, x, y, r, rng, coll):
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=4, radius=mm(r))
    _deformer(bm, r * 0.28, r * 0.9, rng.uniform(0, 100))
    bm.transform(Matrix.Diagonal((rng.uniform(0.9, 1.25), rng.uniform(0.8, 1.1), 0.62, 1)))
    o = objet(nom, bm, coll, SIM, DECOR, MAT.obtenir("roche"), lisse=True, angle=70)
    o.matrix_world = M(x, y, sol_z(x, y) + r * 0.12, rz=rng.uniform(0, 360), rx=rng.uniform(-8, 8))
    return o


def cailloux(coll, rng, n=320):
    bm = bmesh.new()
    for _ in range(n):
        x, y = rng.uniform(-2000, 2000), rng.uniform(-1250, 1250)
        if zone_de(x) and abs(y) < PLANCHE_HY + 20:
            continue
        r = rng.uniform(4, 16)
        sphere(bm, r, x, y, sol_z(x, y) + r * 0.2, sub=1, echelle=(rng.uniform(0.8, 1.4), rng.uniform(0.7, 1.2), 0.6))
    return objet("Cailloux", bm, coll, SIM, DECOR, MAT.obtenir("roche"), lisse=True, angle=60)


def touffes(coll, rng, n=420):
    """Herbe sèche : 3 maillages de touffes partagés par des copies liées."""
    modeles = []
    for k in range(3):
        bm = bmesh.new()
        for i in range(14 + 4 * k):
            az = rng.uniform(0, 6.28)
            pts = courbe_feuille((rng.uniform(-8, 8), rng.uniform(-8, 8), 0), az, math.radians(rng.uniform(5, 35)),
                                 rng.uniform(60, 160), rng.uniform(0.02, 0.09), seg=8)
            ruban(bm, pts, [3.0 * (1 - j / 8) + 0.3 for j in range(9)], Vector((0, 0, 1)), pli=0.3)
        me = bpy.data.meshes.new(f"Touffe_{k}")
        bm.to_mesh(me)
        bm.free()
        me.materials.append(MAT.obtenir("feuille_seche" if k != 1 else "feuille_mais"))
        for p in me.polygons:
            p.use_smooth = True
        modeles.append(me)
    objs = []
    fx, fy = TERRAIN["cloture_x"], TERRAIN["cloture_y"]
    tentatives = 0
    while len(objs) < n and tentatives < 20 * n:
        tentatives += 1
        x, y = rng.uniform(-4300, 4300), rng.uniform(-3300, 3300)
        dedans = abs(x) < fx - 120 and abs(y) < fy - 120
        if zone_de(x) and abs(y) < PLANCHE_HY + 40:
            continue
        if dedans and rng.random() < 0.75:
            continue
        o = bpy.data.objects.new(f"Touffe_{len(objs):03d}", modeles[rng.randrange(3)])
        s = rng.uniform(0.6, 1.4)
        o.matrix_world = M(x, y, sol_z(x, y) - 3, rz=rng.uniform(0, 360)) @ Matrix.Diagonal((s, s, s, 1))
        coll.objects.link(o)
        marquer(o, SIM, DECOR)
        objs.append(o)
    return objs


def arbre(x, y, coll, rng):
    """Manguier : tronc et branches déformés, feuillage par particules (feuilles instanciées)."""
    z0 = sol_z(x, y)
    branches = []

    def tronc(bm):
        cylindre(bm, 95.0, 1000.0, 0, 0, 480, seg=18, r2=62.0)
        for k in range(5):
            az = k * 2 * math.pi / 5 + rng.uniform(-0.3, 0.3)
            incl = math.radians(rng.uniform(30, 55))
            L = rng.uniform(550, 800)
            d = Vector((math.cos(az) * math.sin(incl), math.sin(az) * math.sin(incl), math.cos(incl)))
            base = Vector((0, 0, rng.uniform(820, 960)))
            m = Matrix.Translation(base / 1000) @ d.to_track_quat("Z", "Y").to_matrix().to_4x4()
            cylindre(bm, 45.0, L, 0, 0, L / 2, seg=12, r2=16.0, m=m)
            branches.append(base + d * L)
        for k in range(6):  # contreforts racinaires
            az = k * math.pi / 3 + rng.uniform(-0.2, 0.2)
            d = Vector((math.cos(az), math.sin(az), -0.35)).normalized()
            m = Matrix.Translation((0, 0, mm(60))) @ d.to_track_quat("Z", "Y").to_matrix().to_4x4()
            cylindre(bm, 40.0, 220, 0, 0, 90, seg=10, r2=8.0, m=m)
        _deformer(bm, 12.0, 120.0, 4.2)

    o = multi("Arbre_tronc", [(MAT.obtenir("ecorce"), tronc)], coll, SIM, DECOR, m=M(x, y, z0), lisse=True, angle=60)
    # Feuille de manguier (lancéolée)
    bmf = bmesh.new()
    pts = [Vector((t * 140.0, 0, 6.0 * math.sin(math.pi * t))) for t in [k / 10 for k in range(11)]]
    ruban(bmf, pts, [34 * math.sin(math.pi * (0.05 + 0.9 * k / 10)) ** 0.9 + 1 for k in range(11)], Vector((0, 0, 1)), pli=0.12)
    feuille = objet("Feuille_manguier", bmf, coll, SIM, DECOR, MAT.obtenir("feuille_arbre"), lisse=True)
    feuille.location = (0, 0, -5)  # modèle d'instance, rangé sous le sol (il doit rester « rendable »)
    # Volumes de feuillage (émetteurs invisibles)
    bm = bmesh.new()
    centres = branches + [Vector((0, 0, 1650))]
    for c in centres:
        r = rng.uniform(380, 520)
        sphere(bm, r, c.x, c.y, c.z + r * 0.25, sub=3, echelle=(1, 1, 0.75))
    _deformer(bm, 80.0, 400.0, 7.7)
    emet = objet("Arbre_feuillage", bm, coll, SIM, DECOR, MAT.obtenir("feuille_arbre"))
    emet.matrix_world = M(x, y, z0)
    mod = emet.modifiers.new("feuilles", "PARTICLE_SYSTEM")
    ps = mod.particle_system
    ps.seed = GRAINE % 1000
    st = ps.settings
    st.name = "Feuillage_manguier"
    st.type = "HAIR"
    st.count = 9000
    st.hair_length = 0.12
    st.emit_from = "FACE"
    st.distribution = "RAND"
    st.use_advanced_hair = True
    st.render_type = "OBJECT"
    st.instance_object = feuille
    st.particle_size = 10.0  # les instances de poils sont réduites d'un facteur ~10 : on compense
    st.size_random = 0.35
    st.use_rotations = True
    st.rotation_mode = "NOR"
    st.phase_factor_random = 2.0
    st.rotation_factor_random = 0.6
    emet.show_instancer_for_render = False
    emet.show_instancer_for_viewport = True
    return [o, feuille, emet]


def citerne(x, y, coll):
    z0 = sol_z(x, y)

    def cuve(bm):
        cylindre(bm, 350.0, 880.0, 0, 0, 200 + 440, seg=64)
        for k in range(5):
            cylindre(bm, 356.0, 30.0, 0, 0, 260 + k * 170, seg=64)
        sphere_uv_cap(bm)

    def sphere_uv_cap(bm):
        from outils import sphere_uv
        sphere_uv(bm, 350.0, 0, 0, 1080, seg=64, anneaux=16, echelle=(1, 1, 0.22))

    def couvercle(bm):
        cylindre(bm, 120.0, 40.0, 0, 0, 1160, seg=48)

    def socle(bm):
        for s in (-1, 1):
            boite(bm, 400, 200, 200, 0, s * 160, 100)

    def robinet(bm):
        cylindre(bm, 14.0, 70.0, 0, -385, 280, axe="Y", seg=16)
        cylindre(bm, 10.0, 50.0, 0, -415, 255, seg=16)
        boite(bm, 40, 8, 8, 0, -400, 300)

    return multi("Citerne", [(MAT.obtenir("citerne"), cuve), (MAT.obtenir("citerne"), couvercle),
                             (MAT.obtenir("roche"), socle), (MAT.obtenir("laiton"), robinet)],
                 coll, SIM, DECOR, m=M(x, y, z0, rz=200), lisse=True, angle=40)


def souche(x, y, coll, rng):
    z0 = sol_z(x, y)

    def flancs(bm):
        cylindre(bm, 175.0, 230.0, 0, 0, 100, seg=40, r2=160.0)
        for k in range(5):
            az = k * 2 * math.pi / 5 + rng.uniform(-0.3, 0.3)
            d = Vector((math.cos(az), math.sin(az), -0.5)).normalized()
            m = Matrix.Translation((0, 0, mm(40))) @ d.to_track_quat("Z", "Y").to_matrix().to_4x4()
            cylindre(bm, 60.0, 280, 0, 0, 110, seg=12, r2=12.0, m=m)
        _deformer(bm, 14.0, 90.0, 2.5)

    def dessus(bm):
        cylindre(bm, 150.0, 6.0, 0, 0, 213, seg=40)

    return multi("Souche", [(MAT.obtenir("ecorce"), flancs), (MAT.obtenir("souche"), dessus)],
                 coll, SIM, DECOR, m=M(x, y, z0), lisse=True, angle=50)


def cloture(coll, rng):
    fx, fy = TERRAIN["cloture_x"], TERRAIN["cloture_y"]
    poteaux = []
    for i in range(11):
        x = -fx + i * 2 * fx / 10
        poteaux += [(x, -fy), (x, fy)]
    for j in range(1, 8):
        y = -fy + j * 2 * fy / 8
        poteaux += [(-fx, y), (fx, y)]

    def bois(bm):
        for (x, y) in poteaux:
            h = rng.uniform(700, 760)
            m = M(x, y, 0, rx=rng.uniform(-2, 2), ry=rng.uniform(-2, 2), rz=rng.uniform(0, 90))
            cylindre(bm, rng.uniform(30, 38), h + 150, 0, 0, (h - 150) / 2, seg=10, r2=rng.uniform(26, 32), m=m)
        for z in (250, 560):
            for s in (-1, 1):
                boite(bm, 2 * fx + 60, 22, 70, 0, s * (fy + 38), z)
                boite(bm, 22, 2 * fy + 60, 70, s * (fx + 38), 0, z)
        _deformer(bm, 4.0, 160.0, 9.9)

    return multi("Cloture", [(MAT.obtenir("bois"), bois)], coll, SIM, DECOR, lisse=True, angle=45)


def panneau(nom, texte_zone, x, y, coll):
    z0 = sol_z(x, y)
    o = multi(nom, [(MAT.obtenir("bois"), lambda bm: (cylindre(bm, 14, 420, 0, 0, 160, seg=10),
                                                    boite(bm, 240, 18, 110, 0, -16, 330)))],
              coll, SIM, DECOR, m=M(x, y, z0), lisse=True, angle=45)
    t = texte(nom + "_texte", texte_zone, 62.0, M(x, y - 25.2, z0 + 330) @ M(rx=90), coll, SIM, DECOR,
              MAT.obtenir("silk"), epaisseur=0.6)
    return [o, t]


# ---------------------------------------------------------------------------------------------
# Construction
# ---------------------------------------------------------------------------------------------


def construire(coll):
    noise.seed_set(GRAINE % 100000)
    rng = random.Random(GRAINE)
    objs = []
    objs.append(_grille("Sol_sable", -4500, 4500, -3500, 3500, 50.0, hauteur_sable, coll, MAT.obtenir("sable")))
    objs.append(_grille("Sol_lointain", -60000, 60000, -60000, 60000, 4000.0, lambda x, y: Z_SABLE - 8.0 if max(abs(x), abs(y)) > 4000 else Z_SABLE - 30.0,
                        coll, MAT.obtenir("sable")))
    for k, z in enumerate(ZONES):
        mat = MAT.obtenir("terre_" + "ABC"[k])
        objs.append(_grille(f"Planche_{'ABC'[k]}", z["x0"] + 30, z["x1"] - 30, -PLANCHE_HY, PLANCHE_HY, 10.0,
                            lambda x, y, z=z: hauteur_planche(x, y, z), coll, mat))
        objs += panneau(f"Panneau_zone_{'ABC'[k]}", z["nom"], (z["x0"] + z["x1"]) / 2, -PLANCHE_HY - 90, coll)
    n = 0
    for z in ZONES:
        for yr in TERRAIN["rangs"]:
            x = z["x0"] + 90
            while x <= z["x1"] - 90:
                px, py = x + rng.uniform(-15, 15), yr + rng.uniform(-15, 15)
                prng = random.Random(GRAINE + n)
                if z["plante"] == "feuillus":
                    objs.append(plante_feuillue(f"Plante_C_{n:03d}", px, py, prng, coll))
                else:
                    objs.append(plante_mais(f"Plante_{'A' if z['plante'] == 'seche' else 'B'}_{n:03d}", px, py, prng, coll,
                                            seche=(z["plante"] == "seche")))
                n += 1
                x += TERRAIN["pas_plantes"]
    for i, (x, zc, r) in enumerate([(-120, 82, 9), (-30, 92, 7), (60, 86, 11), (140, -86, 10), (-90, -90, 8),
                                    (30, -82, 6), (146, 0, 6), (-5, -100, 5)]):
        objs.append(rocher(f"Rocher_{i}", x * 10.0, -zc * 10.0, r * 10.0, rng, coll))
    objs.append(cailloux(coll, rng))
    objs += arbre(-1720.0, 920.0, coll, rng)
    objs.append(citerne(1720.0, -900.0, coll))
    objs.append(souche(1000.0, 960.0, coll, rng))
    objs.append(cloture(coll, rng))
    objs += touffes(coll, rng)
    return objs


def terre_remuee(x, y, coll, image_apparition):
    """Mottes soulevées autour du point d'insertion de la sonde (visibles à partir de l'insertion)."""
    rng = random.Random(GRAINE + 7)
    bm = bmesh.new()
    z0 = sol_z(x, y)
    for k in range(70):
        a = rng.uniform(0, 2 * math.pi)
        r = rng.uniform(3.0, 16.0) ** 1.0
        s = rng.uniform(0.8, 2.6) * (1.3 - r / 20)
        sphere(bm, s, x + r * math.cos(a), y + r * math.sin(a), z0 + s * 0.3, sub=1,
               echelle=(rng.uniform(0.8, 1.3), rng.uniform(0.8, 1.3), 0.7))
    o = objet("Terre_remuee_sonde", bm, coll, SIM, DECOR, MAT.obtenir("terre_B"), lisse=True, angle=60)
    for f, cache in ((0, True), (image_apparition - 1, True), (image_apparition, False)):
        o.hide_render = cache
        o.hide_viewport = cache
        o.keyframe_insert("hide_render", frame=f)
        o.keyframe_insert("hide_viewport", frame=f)
    return o
