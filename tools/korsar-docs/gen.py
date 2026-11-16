import json
import subprocess
import sys

from lib import *
import drawings as D
import content as C
import pages as P
import materials as MT

geo = load_geometry()

DRAW = SPEC / "assets" / "drawings"
for old in DRAW.glob("*.svg"):
    old.unlink()


def fixture(mat):
    off = geo["offsets"]
    rows = []
    for o in off:
        if o["x_mm"] % 200 == 0 or o["x_mm"] == geo["loa_mm"]:
            rows.append(dict(x=o["x_mm"], kz=o["keel_z"], lcy=o["lower_chine_y"], lcz=o["lower_chine_z"],
                             ucy=o["upper_chine_y"], ucz=o["upper_chine_z"], crz=o["crown_z_centreline"],
                             gir=o["half_girth_keel_to_deck_edge"]))
    hydro = []
    for h in [r for r in geo["hydrostatics_rows"] if r[0] in (80, 90, 100, 106, 120, 150)]:
        hydro.append(dict(draft=h[0], vol=h[1], pair_fresh=h[3], pair_sea=h[4], wp=h[6], lcb=h[7], tpc=h[10]))
    ready = geo["draft_at_ready_mass"]
    crown = max(o["crown_z_centreline"] - o["deck_edge_z"] for o in off)
    fx = dict(
        dim=dict(loa=geo["loa_mm"], beam=2 * geo["max_half_breadth_mm"], depth=330.0, crown=crown,
                 rise=off[-1]["keel_z"], space=1150, tube_z=geo["fittings"]["tube_axis_z"]),
        hydro_ready=dict(draft_fresh=ready["mine_fresh_1000_mm"], draft_sea=ready["mine_sea_1025_mm"],
                         draft_studio=ready["studio_mm"], mass=ready["mass_kg"]),
        off_a=rows[:8], off_b=rows[8:],
        hydro=hydro,
    )
    fx.update(MT.fixture(mat, geo))
    return fx


def build(mat):
    M = dict(P.MATS and C.common(mat))
    M.update(MT.content(mat, geo))
    M["fitcoords"] = C.fitcoords()
    M["tile_labels"] = C.TILE_LABELS
    screen_title = put("doc.ttl." + mat,
                       {"grp": "Korsar d.o.o. · Sentinel USV GRP hull specification", "alu": "Korsar d.o.o. · Sentinel USV aluminium hull specification"}[mat],
                       {"grp": "Korsar d.o.o. · Sentinel USV, specifikacija GRP trupa", "alu": "Korsar d.o.o. · Sentinel USV, specifikacija aluminijskog trupa"}[mat])
    body = [node("book", children=[P.page1(mat, M), P.page2(mat, M, geo), P.page3(mat, M, geo)])]
    return dict(title=screen_title, pages=3, data={"hull": {"get": "/hull-" + mat, "fixture": "fixtures/hull-%s.json" % mat}}, body=body)


def main():
    mats = sys.argv[1:] or ["grp", "alu"]
    for mat in mats:
        write_json(SPEC / "screens" / ("hull-%s.yaml" % mat), build(mat))
        write_json(SPEC / "fixtures" / ("hull-%s.json" % mat), fixture(mat))
    for loc in LOCALES:
        (DRAW / ("ga-%s.svg" % loc)).write_text(D.ga(geo, loc, "x"))
        (DRAW / ("bp-%s.svg" % loc)).write_text(D.body_plan(geo, loc))
        (DRAW / ("pw-%s.svg" % loc)).write_text(D.profile_waterlines(geo, loc))
        (DRAW / ("mid-%s.svg" % loc)).write_text(D.mid(geo, loc))
        for mat in mats:
            MT.drawings(mat, geo, loc, DRAW)
    put("meta.locale", "en", "hr")
    STRINGS["en"]["format"] = {"thousands": NNBSP, "decimal": "."}
    STRINGS["hr"]["format"] = {"thousands": NNBSP, "decimal": ","}
    for loc in LOCALES:
        out = SPEC / "strings" / ("%s.yaml" % loc)
        out.parent.mkdir(exist_ok=True)
        out.write_text(json.dumps(STRINGS[loc], ensure_ascii=False, indent=1) + "\n")

    subprocess.run([str(ROOT / "target" / "release" / "renderwright"), "fmt", str(SPEC)], check=True)


main()
