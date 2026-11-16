import csv
import json
import math
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "examples" / "korsar-docs"
GEO = Path.home() / "Documents" / "korsar-usv-hull" / "geometry"
LOCALES = ("en", "hr")
NNBSP = " "

STRINGS = {l: {} for l in LOCALES}


def th(s):
    return s.replace("~", NNBSP)


def put(key, en, hr):
    for loc, text in (("en", en), ("hr", hr)):
        node = STRINGS[loc]
        parts = key.split(".")
        for p in parts[:-1]:
            node = node.setdefault(p, {})
        if parts[-1] in node and node[parts[-1]] != th(text):
            raise KeyError(key)
        node[parts[-1]] = th(text)
    return "{{t.%s}}" % key


def node(component, text=None, variant=None, props=None, children=None, **extra):
    n = {"component": component}
    if text is not None:
        n["text"] = text
    if variant:
        n["variant"] = variant
    if props:
        n["props"] = props
    if children:
        n["children"] = children
    n.update(extra)
    return n


def tx(component, key, en, hr, variant=None, props=None):
    return node(component, put(key, en, hr), variant, props)


def cell(component, variant, text):
    return node(component, text, variant)


def row(*cells):
    return node("tr", children=list(cells))


def fmt(v, d, loc):
    s = ("%." + str(d) + "f") % v
    whole, _, frac = s.partition(".")
    neg = whole.startswith("-")
    whole = whole.lstrip("-")
    groups = []
    while len(whole) > 3:
        groups.insert(0, whole[-3:])
        whole = whole[:-3]
    groups.insert(0, whole)
    out = NNBSP.join(groups)
    if frac:
        out += ("," if loc == "hr" else ".") + frac
    return ("-" if neg else "") + out


CSS = (
    ".hull{fill:var(--rw-color\\.hull);stroke:var(--rw-color\\.ink);stroke-width:1.4}"
    ".cl{stroke:var(--rw-color\\.mute);stroke-width:.8;stroke-dasharray:10 4 2 4;fill:none}"
    ".hatch{fill:var(--rw-color\\.ambertint);stroke:var(--rw-color\\.amber);stroke-width:1.1}"
    ".open,.strutp{fill:none;stroke:var(--rw-color\\.amber);stroke-width:1;stroke-dasharray:4 3}"
    ".pad{fill:var(--rw-color\\.tealtint);stroke:var(--rw-color\\.teal);stroke-width:1}"
    ".tubeo{fill:var(--rw-color\\.metal);stroke:var(--rw-color\\.ink2);stroke-width:.9;fill-opacity:.6}"
    ".bore{fill:var(--rw-color\\.paper);stroke:var(--rw-color\\.teal);stroke-width:1.4}"
    ".fr{stroke:var(--rw-color\\.faint);stroke-width:.9;stroke-dasharray:3 3}"
    ".fl{font-size:10px;fill:var(--rw-color\\.faint)}"
    ".wl{stroke:var(--rw-color\\.teal);stroke-width:1;stroke-dasharray:6 4;fill:none}"
    ".dim line{stroke:var(--rw-color\\.teal);stroke-width:1}"
    ".dim text,.dt{fill:var(--rw-color\\.teal);font-size:11px}"
    ".lbl{font-size:10px;letter-spacing:.12em;fill:var(--rw-color\\.mute)}"
    ".tag circle{fill:var(--rw-color\\.amber);r:8.5px}"
    ".tag text{fill:var(--rw-color\\.onamber);font-weight:600;font-size:11px}"
    ".sec{fill:none;stroke:var(--rw-color\\.ink);stroke-width:.9}"
    ".secf{fill:none;stroke:var(--rw-color\\.faint);stroke-width:.7}"
    ".secw{fill:var(--rw-color\\.tealtint);stroke:var(--rw-color\\.teal);stroke-width:1.2}"
    ".part{fill:var(--rw-color\\.hull);stroke:var(--rw-color\\.ink);stroke-width:1}"
    ".partb{fill:var(--rw-color\\.ambertint);stroke:var(--rw-color\\.amber);stroke-width:1}"
    ".partt{fill:var(--rw-color\\.tealtint);stroke:var(--rw-color\\.teal);stroke-width:1}"
    ".sheetb{fill:var(--rw-color\\.panel);stroke:var(--rw-color\\.mute);stroke-width:1.2}"
    ".hole{fill:var(--rw-color\\.paper);stroke:var(--rw-color\\.bad);stroke-width:1.1}"
    ".blind{fill:none;stroke:var(--rw-color\\.amber);stroke-width:1.1;stroke-dasharray:2 2}"
    ".weld{stroke:var(--rw-color\\.bad);stroke-width:2;fill:none}"
    ".bar1{fill:var(--rw-color\\.tealtint);stroke:var(--rw-color\\.teal);stroke-width:1}"
    ".bar2{fill:var(--rw-color\\.ambertint);stroke:var(--rw-color\\.amber);stroke-width:1}"
    ".bar3{fill:var(--rw-color\\.panel);stroke:var(--rw-color\\.ink2);stroke-width:1}"
    ".grid{stroke:var(--rw-color\\.line);stroke-width:.6}"
    ".tx{fill:var(--rw-color\\.ink2);font-size:10px}"
    ".txs{fill:var(--rw-color\\.mute);font-size:8.5px}"
    ".txb{fill:var(--rw-color\\.ink);font-size:10px;font-weight:600}"
    ".arrow{fill:var(--rw-color\\.teal)}"
    "svg text{font-family:\"JetBrains Mono\",monospace;fill:var(--rw-color\\.ink2);font-size:11.5px}"
)


def svg(w, h, label, body):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %g %g" role="img" aria-label="%s"><style>%s</style>%s</svg>'
        % (w, h, label.replace('"', "'"), CSS, body)
    )


def pts(points):
    return " ".join("%.1f,%.1f" % p for p in points)


def line(x1, y1, x2, y2, cls=None):
    return '<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f"%s/>' % (x1, y1, x2, y2, ' class="%s"' % cls if cls else "")


def text(x, y, s, cls=None, anchor=None, extra=""):
    return '<text x="%.1f" y="%.1f"%s%s%s>%s</text>' % (
        x, y, ' class="%s"' % cls if cls else "", ' text-anchor="%s"' % anchor if anchor else "", extra, s)


def rect(x, y, w, h, cls=None, extra=""):
    return '<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f"%s%s/>' % (x, y, w, h, ' class="%s"' % cls if cls else "", extra)


def circle(x, y, r, cls=None):
    return '<circle cx="%.1f" cy="%.1f" r="%.2f"%s/>' % (x, y, r, ' class="%s"' % cls if cls else "")


def dim_h(x0, x1, y, label, tick=4):
    return ('<g class="dim">%s%s%s%s</g>' % (
        line(x0, y, x1, y), line(x0, y - tick, x0, y + tick), line(x1, y - tick, x1, y + tick),
        text((x0 + x1) / 2, y - 3, label, anchor="middle")))


def dim_v(x, y0, y1, label, tick=4):
    ym = (y0 + y1) / 2
    return ('<g class="dim">%s%s%s%s</g>' % (
        line(x, y0, x, y1), line(x - tick, y0, x + tick, y0), line(x - tick, y1, x + tick, y1),
        text(x - 5, ym, label, anchor="middle", extra=' transform="rotate(-90 %.1f %.1f)"' % (x - 5, ym))))


def tag(x, y, n):
    return '<g class="tag"><circle cx="%.1f" cy="%.1f"/><text x="%.1f" y="%.1f" text-anchor="middle">%s</text></g>' % (x, y, x, y + 4, n)


def load_geometry():
    d = json.load(open(GEO / "hull_data.json"))
    rows = list(csv.DictReader(open(GEO / "offsets_50mm.csv")))
    d["offsets"] = [{k: float(v) for k, v in r.items()} for r in rows]
    bp = {}
    for r in csv.DictReader(open(GEO / "body_plan_100mm.csv")):
        bp.setdefault(float(r["x_mm"]), []).append((float(r["y_mm"]), float(r["z_mm"])))
    d["body_plan"] = bp
    d["waterlines"] = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(open(GEO / "waterlines_halfbreadth.csv"))]
    d["buttocks"] = [{k: (float(v) if v != "" else None) for k, v in r.items()} for r in csv.DictReader(open(GEO / "buttocks_z.csv"))]
    return d


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=1) + "\n")
