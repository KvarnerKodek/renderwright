import csv
import re

from lib import *
import drawings as D
import pages as P

ALU = GEO / "alu"
CLASSES = {"cut": "part", "hole": "hole", "blind": "blind", "mark": "secf", "dim": "grid"}


def rows(name):
    return list(csv.DictReader(open(ALU / name)))


def num_pairs(d):
    return [float(v) for v in re.findall(r"-?\d+\.?\d*", d)]


def turn(d, w):
    nums = num_pairs(d)
    cmds = re.findall(r"[MLZ]", d)
    out = []
    i = 0
    for c in cmds:
        if c == "Z":
            out.append("Z")
        else:
            x, y = nums[i], nums[i + 1]
            i += 2
            out.append("%s%.1f %.1f" % (c, y, w - x))
    return " ".join(out)


def parse(path, landscape=False, labels=("tm",)):
    s = open(path).read()
    vb = [float(v) for v in re.search(r'viewBox="([^"]+)"', s).group(1).split()]
    W, H = vb[2], vb[3]
    items = []
    for m in re.finditer(r"<(path|circle|rect|text)([^>]*?)(?:/>|>([^<]*)</text>)", s):
        tag, attr, body = m.group(1), m.group(2), m.group(3)
        cls = re.search(r'class="(\w+)"', attr)
        cls = cls.group(1) if cls else None
        if tag == "path" and cls in ("cut", "hole", "blind", "mark"):
            d = re.search(r'd="([^"]+)"', attr).group(1)
            items.append(("path", CLASSES[cls], turn(d, W) if landscape else d))
        elif tag == "circle" and cls in ("hole", "blind"):
            cx, cy, r = [float(re.search(k + r'="([^"]+)"', attr).group(1)) for k in ("cx", "cy", "r")]
            items.append(("circle", CLASSES[cls], (cy, W - cx, r) if landscape else (cx, cy, r)))
        elif tag == "text" and cls in labels:
            x, y = [float(re.search(k + r'="([^"]+)"', attr).group(1)) for k in ("x", "y")]
            items.append(("text", None, (y, W - x, body.strip()) if landscape else (x, y, body.strip())))
    return (H, W) if landscape else (W, H), items


def emit(items, ox, oy, k, label_size):
    out = []
    for kind, cls, v in items:
        if kind == "path":
            out.append('<path d="%s" class="%s" transform="translate(%.1f %.1f) scale(%.4f)" vector-effect="non-scaling-stroke"/>' % (v, cls, ox, oy, k))
        elif kind == "circle":
            out.append('<circle cx="%.2f" cy="%.2f" r="%.2f" class="%s" vector-effect="non-scaling-stroke"/>' % (ox + v[0] * k, oy + v[1] * k, v[2] * k, cls))
        else:
            out.append('<text x="%.1f" y="%.1f" class="txs" style="font-size:%gpx">%s</text>' % (ox + v[0] * k, oy + v[1] * k, label_size, v[2]))
    return "".join(out)


def sheet(path, ox, oy, k, label, loc):
    (w, h), items = parse(path, True)
    body = rect(ox + 20 * k, oy + 20 * k, 2500 * k, 1250 * k, "sheetb", ' fill-opacity=".25"')
    body += emit(items, ox, oy, k, 7)
    body += text(ox, oy + h * k + 12, label, "tx")
    return body, w * k, h * k + 16


def cutting(loc, sets):
    big, bw, bh = sheet(ALU / "nesting" / "1250x2500_one-hull_2mm_1.svg", 4, 4, 0.165, sets["2.0"], loc)
    mid, mw, mh = sheet(ALU / "nesting" / "1250x2500_one-hull_1.5mm_1.svg", 450, 4, 0.13, sets["1.5"], loc)
    return svg(1000, max(bh, mh + 4) + 8, {"en": "Cutting plan, one hull, 5083 plate", "hr": "Plan rezanja, jedan trup, 5083 lim"}[loc], big + mid)


def part_view(name, ox, oy, k, label=None):
    (w, h), items = parse(ALU / "parts" / ("%s.svg" % name))
    body = emit([i for i in items if i[0] != "text"], ox, oy, k, 7)
    body += text(ox + w * k / 2, oy + h * k + 11, label or name, "tx", "middle")
    return body, w * k, h * k + 14


def frames_drawing(loc):
    x = 6
    body = []
    heights = []
    for name, k in (("F1", 0.27), ("F2", 0.27), ("F3", 0.27), ("F4", 0.27), ("HFR", 0.2), ("HF2", 0.2), ("SPT", 0.27), ("SPD", 0.27), ("TPD_aft", 0.27), ("RNG_S", 0.27), ("RNG_C", 0.27)):
        b, w, h = part_view(name, x, 4, k)
        body.append(b)
        heights.append(h)
        x += w + 12
    return svg(max(x, 1000), max(heights) + 10, {"en": "Ring frames, doublers and rings with holes", "hr": "Prstenasta rebra, podložne ploče i prstenovi s provrtima"}[loc], "".join(body))


def fixture_alu(geo):
    boms = rows("bom.csv")
    dev = json.load(open(ALU / "development.json"))
    return dict(mass=dict(stbd=dev["mass_kg_per_hull_net_parts"]["stbd"], port=dev["mass_kg_per_hull_net_parts"]["port"],
                          pred=dev["mass_kg_per_hull_net_parts"]["stbd"]), misfit=max(dev["misfit_mm"].values()))
