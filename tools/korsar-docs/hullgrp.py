import csv

from lib import *
import alu as A

G = GEO / "grp"


def rows(name):
    return list(csv.DictReader(open(G / name)))


def data():
    return json.load(open(G / "grp_data.json"))


def mould(loc, geo):
    s = 0.3
    X0 = 40
    cl = 90
    X = lambda x: X0 + x * s
    pl = rows("mould_split_flange_plan.csv")
    inner = [(X(float(r["x_mm"])), cl - float(r["half_breadth_at_split_z330"]) * s) for r in pl]
    outer = [(X(float(r["x_mm"])), cl - float(r["half_breadth_flange_outer_60"]) * s) for r in pl]
    inner2 = [(x, 2 * cl - y) for x, y in reversed(inner)]
    outer2 = [(x, 2 * cl - y) for x, y in reversed(outer)]
    P = ['<polygon points="%s" class="partb"/>' % pts(outer + outer2)]
    P.append('<polygon points="%s" class="hull"/>' % pts(inner + inner2))
    P.append(line(X(-40), cl, X(2540), cl, "cl"))
    for i, fr in enumerate(data()["frames"]):
        P.append(line(X(fr["x"]), cl - 80, X(fr["x"]), cl + 80, "fr"))
        P.append(text(X(fr["x"]), cl + 92, "%s%d" % ({"en": "F", "hr": "R"}[loc], i + 1), "fl", "middle"))
    for x in range(0, 2500, 500):
        P.append(line(X(x), 6, X(x), 12, "secf"))
        P.append(text(X(x), 22, str(x), "txs", "middle"))
    P.append(dim_h(X(0), X(2496.25), 188, fmt(2496.25, 2, loc)))
    P.append(dim_v(X(2560), cl - 202.5 * s, cl + 202.5 * s, fmt(405, 0, loc)))
    return svg(1000, 196, {"en": "Mould split plan with the 60 mm release flange", "hr": "Plan podjele kalupa sa 60 mm prirubnice za odvajanje"}[loc], "".join(P))


def core(loc):
    (w, h), items = A.parse(G / "core_strips.svg", True, ("t",))
    k = 0.26
    body = rect(0, 0, w * k, h * k, "sheetb", ' fill-opacity=".15"') + A.emit(items, 0, 0, k, 8)
    return svg(w * k, h * k, {"en": "Core strips laid flat", "hr": "Trake jezgre položene ravno"}[loc], body)
