"""Matériaux entièrement procéduraux (aucune texture externe).

``obtenir(nom)`` crée le matériau à la première demande puis le réutilise.
Les couleurs sont données en sRGB hexadécimal (comme dans la maquette web) et converties en linéaire.
"""
import bpy

_CACHE = {}


def lin(hexa):
    """#rrggbb (sRGB) -> RGBA linéaire."""
    h = hexa.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(h[i:i + 2], 16) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


class _G:
    """Petit assistant de construction de graphe de nœuds."""

    def __init__(self, nom):
        self.mat = bpy.data.materials.new(nom)
        self.mat.use_nodes = True
        self.nt = self.mat.node_tree
        self.n = self.nt.nodes
        self.l = self.nt.links
        self.bsdf = self.n["Principled BSDF"]
        self.out = self.n["Material Output"]

    def node(self, typ, **props):
        nd = self.n.new(typ)
        for k, v in props.items():
            setattr(nd, k, v)
        return nd

    def link(self, a, b):
        self.l.new(a, b)

    def set(self, **inputs):
        for k, v in inputs.items():
            self.bsdf.inputs[k.replace("_", " ")].default_value = v

    def mix(self, data_type, blend="MIX", fac=0.5):
        nd = self.node("ShaderNodeMix", data_type=data_type)
        if data_type == "RGBA":
            nd.blend_type = blend
        self.entree(nd, "Factor").default_value = fac
        return nd

    @staticmethod
    def entree(nd, nom):
        return [s for s in nd.inputs if s.name == nom and s.enabled][0]

    @staticmethod
    def sortie(nd):
        return [s for s in nd.outputs if s.enabled][0]

    def coord(self, sortie="Object"):
        return self.node("ShaderNodeTexCoord").outputs[sortie]

    def bruit(self, echelle, detail=4.0, rugosite=0.55, vect=None):
        nz = self.node("ShaderNodeTexNoise")
        nz.inputs["Scale"].default_value = echelle
        nz.inputs["Detail"].default_value = detail
        nz.inputs["Roughness"].default_value = rugosite
        self.link(vect or self.coord(), nz.inputs["Vector"])
        return nz

    def rampe(self, entree, couleurs):
        r = self.node("ShaderNodeValToRGB")
        el = r.color_ramp.elements
        el[0].position, el[0].color = couleurs[0][0], lin(couleurs[0][1])
        el[1].position, el[1].color = couleurs[-1][0], lin(couleurs[-1][1])
        for pos, col in couleurs[1:-1]:
            e = el.new(pos)
            e.color = lin(col)
        self.link(entree, r.inputs["Fac"])
        return r

    def relief(self, hauteur, force=0.3, distance=0.001):
        b = self.node("ShaderNodeBump")
        b.inputs["Strength"].default_value = force
        b.inputs["Distance"].default_value = distance
        self.link(hauteur, b.inputs["Height"])
        self.link(b.outputs["Normal"], self.bsdf.inputs["Normal"])
        return b


def _simple(nom, couleur, rug=0.5, metal=0.0, **autres):
    g = _G(nom)
    g.set(Base_Color=lin(couleur), Roughness=rug, Metallic=metal)
    for k, v in autres.items():
        g.bsdf.inputs[k.replace("_", " ")].default_value = v
    return g


# ---------------------------------------------------------------------------------------------
# Fabriques
# ---------------------------------------------------------------------------------------------


def _pla(nom, couleur):
    """PLA imprimé : lignes de couche de 0,2 mm le long de Z de l'objet (= Z d'impression)."""
    g = _simple(nom, couleur, rug=0.42, Specular_IOR_Level=0.45)
    w = g.node("ShaderNodeTexWave", wave_type="BANDS", bands_direction="Z", wave_profile="SIN")
    w.inputs["Scale"].default_value = 1570.0  # période ≈ 0,2 mm dans le repère objet
    w.inputs["Distortion"].default_value = 0.0
    g.link(g.coord(), w.inputs["Vector"])
    nz = g.bruit(4000.0, 2.0)
    mix = g.node("ShaderNodeMath", operation="ADD")
    g.link(w.outputs["Fac"], mix.inputs[0])
    m2 = g.node("ShaderNodeMath", operation="MULTIPLY")
    g.link(nz.outputs["Fac"], m2.inputs[0])
    m2.inputs[1].default_value = 0.3
    g.link(m2.outputs[0], mix.inputs[1])
    g.relief(mix.outputs[0], force=0.12, distance=0.00008)
    return g.mat


def _pcb(nom, couleur, rug=0.32):
    g = _simple(nom, couleur, rug=rug, Coat_Weight=0.25, Coat_Roughness=0.2)
    nz = g.bruit(900.0, 3.0)
    g.relief(nz.outputs["Fac"], force=0.05, distance=0.00005)
    return g.mat


def _metal(nom, couleur, rug=0.28, brosse=False):
    g = _simple(nom, couleur, rug=rug, metal=1.0)
    if brosse:
        g.set(Anisotropic=0.6)
        nz = g.node("ShaderNodeTexNoise")
        nz.inputs["Scale"].default_value = 3000.0
        mp = g.node("ShaderNodeMapping")
        mp.inputs["Scale"].default_value = (1.0, 60.0, 1.0)
        g.link(g.coord(), mp.inputs["Vector"])
        g.link(mp.outputs["Vector"], nz.inputs["Vector"])
        g.relief(nz.outputs["Fac"], force=0.04, distance=0.00003)
    return g.mat


def _caoutchouc(nom):
    g = _simple(nom, "#1a1a1a", rug=0.86)
    nz = g.bruit(2500.0, 6.0, 0.7)
    r = g.rampe(nz.outputs["Fac"], [(0.3, "#141414"), (0.7, "#2a2a28")])
    g.link(r.outputs["Color"], g.bsdf.inputs["Base Color"])
    g.relief(nz.outputs["Fac"], force=0.15, distance=0.0002)
    return g.mat


def _sol(nom, couleurs, grain=900.0, mottes=60.0, force=0.6, humide=0.0):
    """Sol procédural : couleur variée, grains (Voronoï) et mottes (bruit)."""
    g = _simple(nom, couleurs[1][1], rug=0.95 - 0.25 * humide)
    co = g.coord()
    nz = g.bruit(mottes, 8.0, 0.6, co)
    vo = g.node("ShaderNodeTexVoronoi", feature="F1")
    vo.inputs["Scale"].default_value = grain
    vo.inputs["Randomness"].default_value = 1.0
    g.link(co, vo.inputs["Vector"])
    gros = g.bruit(4.0, 3.0, 0.5, co)
    mel = g.mix("FLOAT", fac=0.35)
    g.link(nz.outputs["Fac"], g.entree(mel, "A"))
    g.link(gros.outputs["Fac"], g.entree(mel, "B"))
    r = g.rampe(g.sortie(mel), couleurs)
    # Grains plus clairs : on mélange la couleur du Voronoï
    mx = g.mix("RGBA", "OVERLAY", 0.35)
    g.link(r.outputs["Color"], g.entree(mx, "A"))
    g.link(vo.outputs["Distance"], g.entree(mx, "B"))
    g.link(g.sortie(mx), g.bsdf.inputs["Base Color"])
    h = g.node("ShaderNodeMath", operation="ADD")
    g.link(nz.outputs["Fac"], h.inputs[0])
    hv = g.node("ShaderNodeMath", operation="MULTIPLY")
    g.link(vo.outputs["Distance"], hv.inputs[0])
    hv.inputs[1].default_value = 0.6
    g.link(hv.outputs[0], h.inputs[1])
    g.relief(h.outputs[0], force=force, distance=0.003)
    return g.mat


def _feuillage(nom, couleurs, translucide=0.3, rug=0.55):
    """Feuille : couleur variée par objet et par zone, nervures légères, translucidité."""
    g = _simple(nom, couleurs[0][1], rug=rug, Specular_IOR_Level=0.35)
    info = g.node("ShaderNodeObjectInfo")
    nz = g.bruit(180.0, 3.0, 0.5)
    m = g.node("ShaderNodeMath", operation="ADD")
    g.link(info.outputs["Random"], m.inputs[0])
    m2 = g.node("ShaderNodeMath", operation="MULTIPLY")
    g.link(nz.outputs["Fac"], m2.inputs[0])
    m2.inputs[1].default_value = 0.5
    g.link(m2.outputs[0], m.inputs[1])
    m3 = g.node("ShaderNodeMath", operation="MULTIPLY")
    g.link(m.outputs[0], m3.inputs[0])
    m3.inputs[1].default_value = 0.67
    r = g.rampe(m3.outputs[0], couleurs)
    g.link(r.outputs["Color"], g.bsdf.inputs["Base Color"])
    # nervures : bandes le long de l'axe local X des feuilles (UV générées)
    w = g.node("ShaderNodeTexWave", wave_type="BANDS", bands_direction="Y")
    w.inputs["Scale"].default_value = 6.0
    w.inputs["Distortion"].default_value = 2.0
    g.link(g.coord("Generated"), w.inputs["Vector"])
    g.relief(w.outputs["Fac"], force=0.08, distance=0.0005)
    tr = g.node("ShaderNodeBsdfTranslucent")
    g.link(r.outputs["Color"], tr.inputs["Color"])
    mix = g.node("ShaderNodeMixShader")
    mix.inputs["Fac"].default_value = translucide
    g.link(g.bsdf.outputs["BSDF"], mix.inputs[1])
    g.link(tr.outputs["BSDF"], mix.inputs[2])
    g.link(mix.outputs["Shader"], g.out.inputs["Surface"])
    return g.mat


def _bois(nom, c1, c2, anneaux=False):
    g = _simple(nom, c1, rug=0.8)
    co = g.coord()
    if anneaux:
        w = g.node("ShaderNodeTexWave", wave_type="RINGS", rings_direction="Z")
        w.inputs["Scale"].default_value = 18.0
        w.inputs["Distortion"].default_value = 6.0
        w.inputs["Detail"].default_value = 3.0
    else:
        w = g.node("ShaderNodeTexWave", wave_type="BANDS", bands_direction="X")
        mp = g.node("ShaderNodeMapping")
        mp.inputs["Scale"].default_value = (12.0, 1.0, 1.0)
        g.link(co, mp.inputs["Vector"])
        co = mp.outputs["Vector"]
        w.inputs["Scale"].default_value = 3.0
        w.inputs["Distortion"].default_value = 9.0
        w.inputs["Detail"].default_value = 4.0
    g.link(co, w.inputs["Vector"])
    r = g.rampe(w.outputs["Fac"], [(0.0, c1), (1.0, c2)])
    g.link(r.outputs["Color"], g.bsdf.inputs["Base Color"])
    nz = g.bruit(300.0, 6.0)
    h = g.node("ShaderNodeMath", operation="ADD")
    g.link(w.outputs["Fac"], h.inputs[0])
    g.link(nz.outputs["Fac"], h.inputs[1])
    g.relief(h.outputs[0], force=0.35, distance=0.002)
    return g.mat


def _ecorce(nom):
    g = _simple(nom, "#5a4030", rug=0.9)
    co = g.coord()
    mp = g.node("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (1.0, 1.0, 0.15)
    g.link(co, mp.inputs["Vector"])
    vo = g.node("ShaderNodeTexVoronoi", feature="DISTANCE_TO_EDGE")
    vo.inputs["Scale"].default_value = 40.0
    g.link(mp.outputs["Vector"], vo.inputs["Vector"])
    r = g.rampe(vo.outputs["Distance"], [(0.0, "#2a1d14"), (0.12, "#5a4030"), (1.0, "#7a604a")])
    g.link(r.outputs["Color"], g.bsdf.inputs["Base Color"])
    g.relief(vo.outputs["Distance"], force=0.8, distance=0.01)
    return g.mat


def _roche(nom):
    g = _simple(nom, "#8d8a83", rug=0.85)
    nz = g.bruit(25.0, 10.0, 0.65)
    r = g.rampe(nz.outputs["Fac"], [(0.3, "#6e6a62"), (0.55, "#958f84"), (0.75, "#b0a99b")])
    g.link(r.outputs["Color"], g.bsdf.inputs["Base Color"])
    vo = g.node("ShaderNodeTexVoronoi", feature="DISTANCE_TO_EDGE")
    vo.inputs["Scale"].default_value = 30.0
    g.link(g.coord(), vo.inputs["Vector"])
    h = g.node("ShaderNodeMath", operation="ADD")
    g.link(nz.outputs["Fac"], h.inputs[0])
    g.link(vo.outputs["Distance"], h.inputs[1])
    g.relief(h.outputs[0], force=0.6, distance=0.01)
    return g.mat


def _led(nom, allumee):
    g = _simple(nom, "#3ddc5a", rug=0.05, Transmission_Weight=0.85, IOR=1.5)
    if allumee:
        g.set(Emission_Color=lin("#5cff7a"), Emission_Strength=6.0)
    return g.mat


def _texte(nom, couleur="#f2f2f2"):
    g = _simple(nom, couleur, rug=0.6)
    return g.mat


FABRIQUES = {
    # Plastiques imprimés
    "pla_orange": lambda: _pla("PLA orange", "#e2833a"),
    "pla_orange_fonce": lambda: _pla("PLA orange foncé", "#c96a24"),
    # Plaques et cartes
    "acrylique": lambda: _simple("Acrylique fumé", "#2c3e50", rug=0.06, Coat_Weight=0.6,
                                 Coat_Roughness=0.04, Transmission_Weight=0.35),
    "pcb_noir": lambda: _pcb("PCB noir", "#141414"),
    "pcb_capteur": lambda: _pcb("PCB capteur", "#101010", 0.38),
    "pcb_rouge": lambda: _pcb("PCB rouge", "#b0261c"),
    "pcb_bleu": lambda: _pcb("PCB bleu", "#1f5fa8"),
    "pcb_vert": lambda: _pcb("PCB vert", "#1e5a32"),
    "etain": lambda: _metal("Étain", "#c8c8c4", 0.25),
    "or": lambda: _metal("Or", "#d8a84a", 0.22),
    "blindage": lambda: _metal("Blindage acier", "#b9bcbf", 0.3, brosse=True),
    "laiton": lambda: _metal("Laiton", "#c9a227", 0.3),
    "acier": lambda: _metal("Acier zingué", "#a9adb2", 0.32),
    "cuivre": lambda: _metal("Cuivre", "#c07a4a", 0.3),
    "alu_noir": lambda: _metal("Alu anodisé noir", "#1d1d1f", 0.45),
    "caoutchouc": lambda: _caoutchouc("Caoutchouc"),
    # Plastiques moulés
    "jaune": lambda: _simple("Plastique jaune", "#f2c230", 0.45),
    "noir": lambda: _simple("Plastique noir", "#161616", 0.5),
    "noir_mat": lambda: _simple("Plastique noir mat", "#0e0e0e", 0.75),
    "gris": lambda: _simple("Plastique gris", "#30343b", 0.5),
    "blanc": lambda: _simple("Plastique blanc", "#ecebe6", 0.55),
    "creme": lambda: _simple("Plastique crème", "#f3efe2", 0.6),
    "bleu_bornier": lambda: _simple("Bornier bleu", "#1f6fd0", 0.4),
    "servo_noir": lambda: _simple("Servo noir", "#1b1b1d", 0.45),
    "servo_bleu": lambda: _simple("Servo bleu translucide", "#2f6fd6", 0.2, Transmission_Weight=0.55),
    "rouge": lambda: _simple("Plastique rouge", "#c0392b", 0.4),
    "cellule": lambda: _simple("Gaine 18650", "#2a7bc0", 0.3, Coat_Weight=0.5),
    "condensateur": lambda: _simple("Condensateur", "#1d3a7a", 0.35),
    "ferrite": lambda: _simple("Bobine ferrite", "#2a2a2a", 0.6),
    "led_on": lambda: _led("LED verte allumée", True),
    "led_off": lambda: _led("LED verte éteinte", False),
    "silk": lambda: _texte("Sérigraphie blanche"),
    "rail_rouge": lambda: _simple("Rail rouge", "#d23b3b", 0.5),
    "rail_bleu": lambda: _simple("Rail bleu", "#2f6fd0", 0.5),
    "trou": lambda: _simple("Trou de plaque", "#121212", 0.9),
    # Fils
    **{f"fil_{n}": (lambda n=n, c=c: _simple(f"Fil {n}", c, 0.4)) for n, c in {
        "rouge": "#d0302a", "noir": "#1a1a1a", "jaune": "#f1c40f", "orange": "#f08a24",
        "vert": "#27ae60", "bleu": "#2f6fd0", "violet": "#8e44ad", "marron": "#6b3d1f",
        "blanc": "#e8e8e8", "gris": "#7c7c7c"}.items()},
    # Terrain
    "sable": lambda: _sol("Sable", [(0.25, "#b49a70"), (0.5, "#c4aa80"), (0.8, "#d2bb94")], 1400.0, 40.0, 0.35),
    "terre_A": lambda: _sol("Terre zone A (sèche)", [(0.25, "#b79a6c"), (0.5, "#c9ab7c"), (0.8, "#d8bd92")], 700.0, 45.0, 0.7),
    "terre_B": lambda: _sol("Terre zone B", [(0.25, "#7f6242"), (0.5, "#9c7b52"), (0.8, "#b08e64")], 700.0, 45.0, 0.75, 0.3),
    "terre_C": lambda: _sol("Terre zone C (humide)", [(0.25, "#4f3b28"), (0.5, "#6b5238"), (0.8, "#7c6146")], 700.0, 45.0, 0.8, 0.7),
    "feuille_mais": lambda: _feuillage("Feuille de maïs", [(0.0, "#3f7a2a"), (0.5, "#5f9e3a"), (1.0, "#7cae48")]),
    "feuille_seche": lambda: _feuillage("Feuille en manque d'eau", [(0.0, "#8a7a3a"), (0.5, "#b59a4a"), (1.0, "#c9b064")], 0.2, 0.7),
    "feuille_legume": lambda: _feuillage("Feuille de légume", [(0.0, "#2a6a32"), (0.5, "#3f8f45"), (1.0, "#5aa84f")], 0.35, 0.45),
    "feuille_arbre": lambda: _feuillage("Feuille de manguier", [(0.0, "#2c5e26"), (0.5, "#3c7a34"), (1.0, "#4f8c3a")], 0.25, 0.4),
    "tige_mais": lambda: _simple("Tige de maïs", "#6f9a3a", 0.6),
    "tige_seche": lambda: _simple("Tige sèche", "#9c8a4a", 0.75),
    "epi": lambda: _simple("Épi de maïs", "#e2c25a", 0.6),
    "soie": lambda: _simple("Soies de maïs", "#a8642c", 0.7),
    "ecorce": lambda: _ecorce("Écorce"),
    "bois": lambda: _bois("Bois de clôture", "#7a5a3a", "#9b7a52"),
    "souche": lambda: _bois("Souche", "#6b4a2f", "#b08a5a", anneaux=True),
    "roche": lambda: _roche("Roche"),
    "citerne": lambda: _simple("Citerne PEHD", "#2f6db5", 0.45),
    "fil_fer": lambda: _metal("Fil de fer", "#8a8a86", 0.5),
}


def obtenir(nom):
    if nom not in _CACHE:
        m = FABRIQUES[nom]()
        _CACHE[nom] = m.mat if isinstance(m, _G) else m
    return _CACHE[nom]


def fantome(mat, opacite=0.16, teinte="#6b7bb8"):
    """Copie semi-transparente teintée (mode « matériel simulé » de la maquette web)."""
    cle = "fantome_" + mat.name
    if cle in _CACHE:
        return _CACHE[cle]
    m = bpy.data.materials.new("Fantôme " + mat.name)
    m.use_nodes = True
    nt = m.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    pr = nt.nodes.new("ShaderNodeBsdfPrincipled")
    pr.inputs["Base Color"].default_value = lin(teinte)
    pr.inputs["Roughness"].default_value = 0.3
    pr.inputs["Emission Color"].default_value = lin(teinte)
    pr.inputs["Emission Strength"].default_value = 0.25
    tr = nt.nodes.new("ShaderNodeBsdfTransparent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    mix.inputs["Fac"].default_value = opacite
    nt.links.new(tr.outputs["BSDF"], mix.inputs[1])
    nt.links.new(pr.outputs["BSDF"], mix.inputs[2])
    nt.links.new(mix.outputs["Shader"], out.inputs["Surface"])
    _CACHE[cle] = m
    return m
