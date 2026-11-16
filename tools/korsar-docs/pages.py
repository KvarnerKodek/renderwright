from lib import *

MATS = ("grp", "alu")


def hdr(mat, n):
    return node("bar", children=[
        node("masthead", children=[
            tx("title", "doc.title." + mat,
               {"grp": "SENTINEL USV · GRP HULL", "alu": "SENTINEL USV · ALUMINIUM HULL"}[mat],
               {"grp": "SENTINEL USV · GRP TRUP", "alu": "SENTINEL USV · ALUMINIJSKI TRUP"}[mat]),
            tx("meta", "doc.meta.p%d" % n, "Korsar d.o.o. · Rev C · 2026-11-16 · Page %d of 3 · Electronics layout is a proposal" % n,
               "Korsar d.o.o. · Rev. C · 2026-11-16 · Str. %d od 3 · Elektronika je prijedlog" % n)]),
        node("rule")])


def title(key, en, hr):
    return tx("section_title", "sec." + key, en, hr)


def fig(src, key, en, hr):
    return node("fig", props={"src": src, "alt": put("alt." + key, en, hr)})


def tbl(component, head, rows, **kw):
    kids = []
    if head:
        kids.append(row(*head))
    kids.extend(rows)
    return node(component, children=kids, **kw)


def hcell(variant, key, en, hr):
    return node("th", put("h." + key, en, hr), variant)


def lbl(key, en, hr, variant="item"):
    return node("td", put("l." + key, en, hr), variant)


def num(path, d, variant="num"):
    return node("td", "{{%s | fixed:%d}}" % (path, d), variant)


def plain(text, variant="mono", key=None):
    if "." in text and key:
        return node("td", put(key, text, text.replace(".", ",")), variant)
    return node("td", th(text), variant)


def fitrows(mat):
    return []


def page1(mat, M):
    tiles = []
    for key, value, en, hr in M["tiles"]:
        tiles.append(node("tile", children=[
            node("tile_value", value),
            tx("tile_label", "tile." + key, *M["tile_labels"][key])]))
    hero = node("hero", children=[
        node("render", props={"alt": put("alt.render." + mat, "The catamaran with the " + M["name_en"] + " hulls and the cross tubes",
                                         "Katamaran s " + M["name_hr"] + " trupovima i poprečnim cijevima"), "src": "assets/render.png"}),
        node("facts", children=[
            node("tiles", children=tiles),
            tx("note", "p1.note",
               "Build two identical hulls except the bores: the sonar bore is in the starboard hull only and the camera bore in the port hull only. "
               "The cross tubes and the mast plate are shown for reference and are supplied by Korsar. The electronics bay and the cable gland are a Korsar proposal. The outer surface is the datum.",
               "Izradite dva identična trupa, osim provrta: provrt za sonar je samo u desnom trupu (starboard), a provrt za kameru samo u lijevom trupu (port). "
               "Poprečne cijevi i ploča jarbola prikazane su samo kao referenca, isporučuje ih Korsar. Odjeljak za elektroniku i provodnica kabela su prijedlog Korsara. Vanjska ploha trupa je referentna ploha (datum).")])])
    ga = node("sheet", children=[fig("assets/drawings/ga-{{t.meta.locale}}.svg", "ga",
                                     "Plan and side profile of one hull with fittings and dimensions in millimetres",
                                     "Tlocrt i bokocrt jednog trupa s opremom i mjerama u milimetrima")])
    lam = tbl("schedule", None, [row(node("td", put("lam.%s.%d.k" % (mat, i), k[0], k[1]), "label"),
                                     node("td", put("lam.%s.%d.v" % (mat, i), v[0], v[1]))) for i, (k, v) in enumerate(M["lam"])])
    mid = node("plate", children=[title("midship", "Midship section, x 1 200", "Glavni presjek, x 1~200"),
                                  fig("assets/drawings/mid-{{t.meta.locale}}.svg", "mid", "Midship cross-section of one hull", "Glavni poprečni presjek jednog trupa")])
    split = node("split", children=[node("wide", children=[title("lam." + mat, M["lam_title"][0], M["lam_title"][1]), lam]), mid])
    fit = node("doc", children=[title("fit", "Fittings", "Oprema"), tbl("fittings", [
        hcell("index", "num", "#", "#"), hcell("label", "item", "Item", "Stavka"),
        hcell("position", "pos", "Position", "Položaj"), hcell(None, "spec", "Specification", "Specifikacija")],
        [row(node("td", str(i + 1), "index"), node("td", put("fit.%s.%d.item" % (mat, i), r[0], r[1]), "item"),
             node("td", put("fit.%s.%d.pos" % (mat, i), r[2], r[3]), "position"),
             node("td", put("fit.%s.%d.spec" % (mat, i), r[4], r[5]))) for i, r in enumerate(M["fit"])])])
    strip = node("doc", children=[title("timeline." + mat, M["timeline"][0], M["timeline"][1]),
                                  fig("assets/drawings/strip-%s-{{t.meta.locale}}.svg" % mat, "strip", M["strip_alt"][0], M["strip_alt"][1])])
    return node("leaf", children=[hdr(mat, 1), hero, ga, split, fit, strip])


def ch(kind, key, en, hr, variant=None):
    return node("thn" if kind == "n" else "thl", put("h." + key, en, hr), variant)


def cn(text):
    return node("tcn", th(text))


def cnk(key, text):
    return node("tcn", put(key, text, text.replace(".", ",")) if "." in text else th(text))


def cl(key, en, hr, variant=None):
    return node("tcl", put(key, en, hr), variant)


def page2(mat, M, geo):
    dims = [
        ("loa", "Length overall", "Ukupna duljina", "{{hull.dim.loa | fixed:2}}", "±3 (proposal)", "±3 (prijedlog)"),
        ("beam", "Beam, maximum (2 × 149.74)", "Najveća širina (2 × 149,74)", "{{hull.dim.beam | fixed:1}}", "±2 (proposal)", "±2 (prijedlog)"),
        ("depth", "Depth at the deck edge, from the keel base line", "Visina na rubu palube od osnovice kobilice", "{{hull.dim.depth | fixed:1}}", "±2 (proposal)", "±2 (prijedlog)"),
        ("crown", "Deck crown above the deck edge, centreline, at most", "Svod palube iznad ruba palube, u osi, najviše", "{{hull.dim.crown | fixed:1}}", "model", "model"),
        ("rise", "Keel rise at the stem, x 2 995.5", "Uspon kobilice na pramcu, x 2~995,5", "{{hull.dim.rise | fixed:1}}", "model", "model"),
        ("space", "Hull spacing, centre to centre", "Razmak trupova, od osi do osi", "{{hull.dim.space | fixed:0}}", "±2 (proposal)", "±2 (prijedlog)"),
        ("draft", "Draft at the 76.0 kg ready mass, fresh water", "Gaz pri gotovoj masi 76,0 kg, slatka voda", "{{hull.hydro_ready.draft_fresh | fixed:1}}", "studio 94.9", "studio 94,9"),
    ]
    kd = [row(cl("dim.%s" % k, en, hr, "long"), node("tcn", v), node("tcl", put("dimt.%s" % k, te, th_), "after")) for k, en, hr, v, te, th_ in dims]
    kd = tbl("fittings", [ch("l", "dim", "Dimension", "Mjera", "long"), ch("n", "mm", "mm", "mm"), ch("l", "tol", "Tolerance or source", "Tolerancija ili izvor", "after")], kd)
    cs = node("c8", children=[
        title("coords", "Coordinate system and key dimensions", "Koordinatni sustav i glavne mjere"),
        tx("note", "p2.coords", "Units are mm. x runs from the stern (0) to the bow, y from the hull centreline (positive to port), z up from the keel base line. "
           "Every dimension is to the outer surface. Tolerances marked proposal are Korsar's proposal for the builder to confirm.",
           "Jedinice su mm. x ide od krme (0) prema pramcu, y od središnje linije trupa (pozitivno prema lijevoj strani, port), z prema gore od osnovice kobilice. "
           "Sve mjere odnose se na vanjsku plohu. Tolerancije označene s prijedlog su Korsarov prijedlog koji graditelj treba potvrditi."),
        kd])
    bp = node("c4", children=[title("bodyplan", "Body plan", "Poprečni presjeci"),
                              fig("assets/drawings/bp-{{t.meta.locale}}.svg", "bp", "Body plan, half sections every 100 mm", "Poprečni presjeci, polovice presjeka svakih 100 mm")])
    r1 = node("split", children=[cs, bp])

    oh = [ch("n", "x", "x", "x"), ch("n", "kz", "keel z", "kobilica z"), ch("n", "lcy", "LC y", "brid1 y"),
          ch("n", "lcz", "LC z", "brid1 z"), ch("n", "ucy", "UC y", "brid2 y"), ch("n", "ucz", "UC z", "brid2 z"),
          ch("n", "crz", "crown z", "svod z"), ch("n", "gir", "girth", "opseg")]

    def block(path):
        body = row(*[node("tcn", "{{item.%s | fixed:1}}" % k) for k in ("x", "kz", "lcy", "lcz", "ucy", "ucz", "crz", "gir")])
        body["each"] = path
        return node("c6", children=[node("offsets", children=[row(*oh), body])])

    offs = node("doc", children=[title("offsets", "Hull offsets, outer surface, every 200 mm (50 mm table in offsets_50mm.csv). LC and UC are the lower and upper chine, girth is half the girth from the keel to the deck edge",
                                       "Ordinate trupa, vanjska ploha, svakih 200 mm (tablica od 50 mm u offsets_50mm.csv). LC i UC su donji i gornji brid (chine), opseg je pola opsega od kobilice do ruba palube"),
                                  node("split", children=[block("hull.off_a"), block("hull.off_b")])])
    pw = node("doc", children=[title("profile", "Profile, waterlines and half-breadth plan", "Bokocrt, vodne linije i tlocrt poluširina"),
                               node("sheet", children=[fig("assets/drawings/pw-{{t.meta.locale}}.svg", "pw", "Profile with waterlines and half-breadth plan", "Bokocrt s vodnim linijama i tlocrt poluširina")])])
    fh = [ch("l", "item", "Item", "Stavka", "long"), ch("n", "x", "x", "x"), ch("n", "y", "y", "y"), ch("n", "z", "z", "z"), ch("l", "size", "Size", "Veličina", "after")]
    frows = []
    for key, en, hr, x, y, z, se, sh in M["fitcoords"]:
        zc = node("tcn", put("fcz.%s" % key, *z)) if isinstance(z, tuple) else cnk("fcn.%s" % key, z)
        frows.append(row(cl("fc.%s" % key, en, hr, "long"), cnk("fcx.%s" % key, x), cnk("fcy.%s" % key, y), zc,
                         node("tcl", put("fcs.%s" % key, se, sh), "after")))
    fc = node("doc", children=[title("fitc", "Fitting coordinates", "Koordinate opreme"), tbl("fittings", fh, frows)])
    mrows = [row(cl("mass.%s.%s" % (mat, key), en, hr, "long"), node("tcn", val)) for key, en, hr, val in M["mass"]]
    ms = node("c5", children=[title("mass", "Mass budget per hull", "Bilanca mase po trupu"),
                              tbl("fittings", [ch("l", "item", "Item", "Stavka", "long"), ch("n", "kg", "kg", "kg")], mrows)])
    hyh = [ch("n", "draft", "Draft mm", "Gaz mm"), ch("n", "vol", "Volume L", "Volumen L"), ch("n", "pf", "Pair kg fresh", "Par kg slatka"),
           ch("n", "ps", "Pair kg sea", "Par kg more"), ch("n", "lcb", "LCB mm", "LCB mm"), ch("n", "tpc", "TPC kg/cm", "TPC kg/cm")]
    hbody = row(*[node("tcn", "{{item.%s | fixed:%d}}" % (f, d)) for f, d in (("draft", 0), ("vol", 1), ("pair_fresh", 1), ("pair_sea", 1), ("lcb", 0), ("tpc", 2))])
    hbody["each"] = "hull.hydro"
    hy = node("c7", children=[title("hydro", "Hydrostatics, one hull volume, both hulls displacement, even keel",
                                    "Hidrostatika, volumen jednog trupa, istisnina oba trupa, na ravnoj kobilici"),
                              tbl("offsets", None, [row(*hyh), hbody])])
    r2 = node("split", children=[hy, ms])
    return node("leaf", children=[hdr(mat, 2), r1, offs, pw, fc, r2])


def page3(mat, M, geo):
    return node("leaf", children=[hdr(mat, 3)] + M["p3"](mat))
