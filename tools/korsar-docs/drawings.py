from lib import *

L = {
    "en": dict(stern="STERN", bow="BOW", wl="WATERLINE", beam="300 beam", deck="deck", rise="keel rise", fr="F",
               a_ga="Plan and side profile of one hull with fittings and dimensions in millimetres",
               a_bp="Body plan, half sections every 100 mm", a_pw="Profile with waterlines and half-breadth plan",
               aft="AFT SECTIONS", fwd="FORWARD SECTIONS", cl="CL", crown="crown", keel="keel", sheer="deck edge",
               hb="HALF-BREADTH PLAN", pr="PROFILE", axes="Coordinate system", lc="LC y/z", uc="UC y/z", a_mid="Midship cross-section of one hull at x 1200"),
    "hr": dict(stern="KRMA", bow="PRAMAC", wl="VODNA LINIJA", beam="300 širina", deck="paluba", rise="uspon kobilice", fr="R",
               a_ga="Tlocrt i bokocrt jednog trupa s opremom i mjerama u milimetrima",
               a_bp="Poprečni presjeci, polovice presjeka svakih 100 mm", a_pw="Bokocrt s vodnim linijama i tlocrt poluširina",
               aft="KRMENI PRESJECI", fwd="PRAMČANI PRESJECI", cl="SR", crown="svod", keel="kobilica", sheer="rub palube",
               hb="TLOCRT POLUŠIRINA", pr="BOKOCRT", axes="Koordinatni sustav", lc="brid1 y/z", uc="brid2 y/z", a_mid="Glavni poprečni presjek jednog trupa na x 1200"),
}


def column(geo, name):
    return [(o["x_mm"], o[name]) for o in geo["offsets"]]


def ga(geo, loc, mat):
    l = L[loc]
    s = 0.31
    X0 = 50
    PY = 86
    BZ = 286
    loa = geo["loa_mm"]
    X = lambda x: X0 + x * s
    py = lambda y: PY - y * s
    pz = lambda z: BZ - z * s
    off = geo["offsets"]
    P = []
    top = [(X(o["x_mm"]), py(o["half_breadth_max"])) for o in off]
    bot = [(X(o["x_mm"]), py(-o["half_breadth_max"])) for o in reversed(off)]
    P.append('<polygon points="%s" class="hull"/>' % pts(top + bot))
    P.append(line(X(-60), py(0), X(loa + 60), py(0), "cl"))

    def R(x0, x1, y0, y1, cls):
        return rect(X(x0), py(y1), (x1 - x0) * s, (y1 - y0) * s, cls)

    f = geo["fittings"]
    hx = f["hatch_opening"]["x_centre"]
    hl = f["hatch_opening"]["length_x"]
    hw = f["hatch_opening"]["width_y"]
    fo = f["hatch_opening"]["flange_outer"]
    P.append(R(hx - fo[0] / 2, hx + fo[0] / 2, -fo[1] / 2, fo[1] / 2, "hatch"))
    P.append(R(hx - hl / 2, hx + hl / 2, -hw / 2, hw / 2, "open"))
    h2 = f["hatch2_opening"]
    h2x = h2["x_centre"]
    P.append(R(h2x - h2["flange_outer"][0] / 2, h2x + h2["flange_outer"][0] / 2, -h2["flange_outer"][1] / 2, h2["flange_outer"][1] / 2, "hatch"))
    P.append(R(h2x - h2["length_x"] / 2, h2x + h2["length_x"] / 2, -h2["width_y"] / 2, h2["width_y"] / 2, "open"))
    gl = f["cable_gland"]
    P.append(circle(X(gl["x"]), py(gl["y_inboard"]), gl["d"] / 2 * s, "bore"))
    sx = f["strut_pad"]["x_centre"]
    sl = f["strut_pad"]["slot_length_x"]
    sw = f["strut_pad"]["slot_width_y"]
    P.append(R(sx - sl / 2, sx + sl / 2, -sw / 2, sw / 2, "strutp"))
    for tp in f["tube_pads"]:
        x = tp["x"]
        P.append(R(x - tp["size_x"] / 2, x + tp["size_x"] / 2, -60, 150, "pad"))
        P.append(R(x - f["tube_d"] / 2, x + f["tube_d"] / 2, -30, 150, "tubeo"))
    sn = f["sonar"]
    P.append(R(sn["x"] - sn["pad"][0] / 2, sn["x"] + sn["pad"][0] / 2, -sn["pad"][1] / 2, sn["pad"][1] / 2, "pad"))
    P.append(circle(X(sn["x"]), py(0), sn["bore_d"] / 2 * s, "bore"))
    for i, (name, x) in enumerate(f["frames"].items()):
        P.append(line(X(x), py(150) + 2, X(x), py(-150) - 2, "fr"))
        P.append(text(X(x), py(-150) + 12, "%s%d" % (l["fr"], i + 1), "fl", "middle"))
    P.append(tag(X(hx), py(0), 1))
    P.append(tag(X(h2x), py(0), 2))
    P.append(tag(X(sx), py(0) - 24, 3))
    for tp in f["tube_pads"]:
        P.append(tag(X(tp["x"]), py(90), 4))
    P.append(tag(X(sn["x"]), py(0) - 30, 5))
    P.append(tag(X(sn["x"]), py(0) + 30, 6))
    P.append(tag(X(gl["x"] + 40), py(gl["y_inboard"]) + 18, 7))
    P.append(text(X(0), py(150) - 14, l["stern"], "lbl"))
    P.append(text(X(loa), py(150) - 14, l["bow"], "lbl", "end"))
    P.append(text(X(loa / 2), py(150) - 14, l["beam"] + ", y 0", "dt", "middle"))
    keel = column(geo, "keel_z")
    crown = column(geo, "crown_z_centreline")
    tp = [(X(x), pz(z)) for x, z in crown]
    bt = [(X(x), pz(z)) for x, z in reversed(keel)]
    P.append('<polygon points="%s" class="hull"/>' % pts(tp + bt))
    P.append(line(X(-60), pz(106), X(loa + 60), pz(106), "wl"))
    P.append(text(X(1700), pz(106) - 4, l["wl"] + " 106", "lbl"))
    P.append(rect(X(sx - sl / 2), pz(0), sl * s, 25 * s, "strutp"))
    P.append(rect(X(hx - fo[0] / 2), pz(350), fo[0] * s, 3, "hatch"))
    P.append(rect(X(h2x - h2["flange_outer"][0] / 2), pz(350), h2["flange_outer"][0] * s, 3, "hatch"))
    for t in f["tube_pads"]:
        x = t["x"]
        P.append(rect(X(x - t["size_x"] / 2), pz(347), t["size_x"] * s, 3, "pad"))
        P.append(circle(X(x), pz(f["tube_axis_z"]), f["tube_d"] / 2 * s, "tubeo"))
    P.append(rect(X(sn["x"] - sn["pad"][0] / 2), pz(sn["pad_z"][1]), sn["pad"][0] * s, (sn["pad_z"][1] - sn["pad_z"][0]) * s, "pad"))
    for name, x in f["frames"].items():
        P.append(line(X(x), pz(340), X(x), pz(0), "fr"))
    P.append(tag(X(hx), pz(350) - 12, 1))
    P.append(tag(X(h2x), pz(350) - 12, 2))
    P.append(tag(X(sx), pz(-25) + 14, 3))
    for t in f["tube_pads"]:
        P.append(tag(X(t["x"]), pz(f["tube_axis_z"]) - 20, 4))
    P.append(tag(X(sn["x"]), pz(0) + 16, 5))
    P.append(dim_v(X(2640), pz(0), pz(330), "330 " + l["deck"]))
    P.append(dim_v(X(2880), pz(0), pz(off[-1]["keel_z"]), "%d %s" % (round(off[-1]["keel_z"]), l["rise"])))
    xs = [0, h2x - h2["flange_outer"][0] / 2, h2x + h2["flange_outer"][0] / 2, hx + fo[0] / 2, f["tube_pads"][0]["x"], sn["x"], f["tube_pads"][1]["x"], loa]
    y = pz(-75) + 34
    chain = ['<g class="dim">']
    for a, b in zip(xs, xs[1:]):
        chain.append(line(X(a), y, X(b), y))
        chain.append(line(X(b), y - 5, X(b), y + 5))
        chain.append(text((X(a) + X(b)) / 2, y - 4, fmt(b - a, 0, loc), anchor="middle"))
    chain.append(line(X(0), y - 5, X(0), y + 5))
    chain.append("</g>")
    P.append("".join(chain))
    return svg(1000, 366, l["a_ga"], "".join(P))


def body_plan(geo, loc):
    l = L[loc]
    s = 0.42
    cx = 120
    zb = 160
    P = []
    P.append(line(cx, 14, cx, zb + 6, "cl"))
    P.append(line(20, zb, 240, zb, "secf"))
    xs = sorted(geo["body_plan"])
    for x in xs:
        p = [q for q in geo["body_plan"][x] if q[0] >= -1e-9][:5]
        sign = -1 if x <= 1500 else 1
        poly = [(cx + sign * y * s, zb - z * s) for y, z in p]
        P.append('<polyline points="%s" class="%s"/>' % (pts(poly), "sec" if int(x) % 500 == 0 or x == xs[-1] else "secf"))
    P.append(text(cx - 8, 12, l["stern"], "lbl", "end"))
    P.append(text(cx + 8, 12, l["bow"], "lbl", "start"))
    P.append(dim_h(cx - 150 * s, cx + 150 * s, zb + 16, "300"))
    P.append(dim_v(cx + 150 * s + 40, zb, zb - 330 * s, "330"))
    return svg(240, 184, l["a_bp"], "".join(P))


def profile_waterlines(geo, loc):
    l = L[loc]
    s = 0.29
    X0 = 40
    loa = geo["loa_mm"]
    X = lambda x: X0 + x * s
    zb = 128
    pz = lambda z: zb - z * s
    P = []
    P.append(text(X0, 10, l["pr"], "lbl"))
    crown = column(geo, "crown_z_centreline")
    keel = column(geo, "keel_z")
    P.append('<polygon points="%s" class="hull"/>' % pts([(X(x), pz(z)) for x, z in crown] + [(X(x), pz(z)) for x, z in reversed(keel)]))
    P.append(line(X(0), pz(0), X(loa), pz(0), "secf"))
    for z in (20, 50, 106, 150, 250, 330):
        P.append(line(X(-20), pz(z), X(loa + 20), pz(z), "wl"))
        P.append(text(X(loa + 24), pz(z) + 3, "z %d" % z, "txs"))
    for i, (name, x) in enumerate(geo["fittings"]["frames"].items()):
        P.append(line(X(x), pz(340), X(x), pz(0), "fr"))
        P.append(text(X(x), pz(340) - 3, "%s%d" % (l["fr"], i + 1), "fl", "middle"))
    for x in range(0, 3000, 200):
        P.append(line(X(x), pz(0) + 2, X(x), pz(0) + 8, "secf"))
        P.append(text(X(x), pz(0) + 18, str(x), "txs", "middle"))
    base = pz(0) + 30
    cl = base + 52
    P.append(text(X0, cl + 14, l["hb"], "lbl"))
    P.append(line(X(0), cl, X(loa), cl, "cl"))
    for key, z in (("z=20", 20), ("z=50", 50), ("z=106", 106), ("z=150", 150), ("z=250", 250), ("z=330", 330)):
        up = []
        for w in geo["waterlines"]:
            y = w[key]
            up.append((X(w["x_mm"]), cl - y * s))
        P.append('<polyline points="%s" class="%s"/>' % (pts(up), "wl" if z == 106 else "secf"))
    P.append(text(X(loa + 24), cl - 142.5 * s + 3, "z 150, 250, 330", "txs"))
    return svg(1000, int(cl + 20), l["a_pw"], "".join(P))


def mid(geo, loc):
    l = L[loc]
    s = 0.6
    cx = 135
    zb = 238
    p = geo["body_plan"][1200.0]
    poly = [(cx + y * s, zb - z * s) for y, z in p]
    P = ['<polygon points="%s" class="secw"/>' % pts(poly)]
    P.append(line(cx, 18, cx, zb + 8, "cl"))
    ym = max(y for y, z in p)
    P.append(dim_h(cx - ym * s, cx + ym * s, zb + 22, fmt(2 * ym, 1, loc)))
    P.append(dim_v(cx - ym * s - 22, zb, zb - 330 * s, "330"))
    lc = p[1]
    uc = p[2]
    P.append(text(cx + lc[0] * s + 6, zb - lc[1] * s + 3, "LC %s/%s" % (fmt(lc[0], 1, loc), fmt(lc[1], 1, loc)), "txs"))
    P.append(text(cx + uc[0] * s + 6, zb - uc[1] * s + 3, "UC %s/%s" % (fmt(uc[0], 1, loc), fmt(uc[1], 1, loc)), "txs"))
    return svg(300, 280, l["a_mid"], "".join(P))


def gantt(rows, weeks, loc, alt, compact=False):
    W = 1000
    lab = 0 if compact else 250
    top = 22
    rh = 17 if not compact else 0
    x0 = lab + 8
    pw = (W - x0 - 8) / weeks
    P = []
    unit = {"en": "week", "hr": "tjedan"}[loc]
    for w in range(weeks + 1):
        P.append(line(x0 + w * pw, top - 6, x0 + w * pw, top + (len(rows) * rh if not compact else 46), "grid"))
        if w < weeks:
            P.append(text(x0 + (w + 0.5) * pw, top - 9, "%s %d" % (unit, w + 1), "txs", "middle"))
    if compact:
        for i, (en, hr, a, b, cls) in enumerate(rows):
            y = top + (i % 2) * 22
            P.append(rect(x0 + a * pw, y, (b - a) * pw, 18, cls))
            P.append(text(x0 + a * pw + 4, y + 13, en if loc == "en" else hr, "txb"))
        return svg(W, top + 50, alt, "".join(P))
    for i, (en, hr, a, b, cls) in enumerate(rows):
        y = top + i * rh
        P.append(text(4, y + 13, en if loc == "en" else hr, "tx"))
        P.append(rect(x0 + a * pw, y + 3, (b - a) * pw, rh - 7, cls))
        P.append(line(4, y + rh, W - 8, y + rh, "grid"))
    return svg(W, top + len(rows) * rh + 6, alt, "".join(P))
