#!/usr/bin/env python3
"""Generate design-systems/korsar-deck and examples/korsar-pitch.

Run from anywhere: python3 tools/korsar-pitch/gen.py
"""
import json
import math
import os

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DS = os.path.join(ROOT, "design-systems", "korsar-deck")
EX = os.path.join(ROOT, "examples", "korsar-pitch")


def put(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def js(o):
    return json.dumps(o, indent=2, ensure_ascii=False) + "\n"


def px(v):
    return {"value": v, "unit": "px"}


def dim(v, d=None):
    t = {"$value": px(v)}
    if d:
        t["$description"] = d
    return t


def typo(family, size, weight, lh, ls=None):
    v = {"fontFamily": "{font.%s}" % family, "fontSize": px(size), "fontWeight": weight, "lineHeight": lh}
    if ls is not None:
        v["letterSpacing"] = px(ls)
    return {"$value": v}


def border(color, w, style="solid"):
    return {"$value": {"color": "{color.%s}" % color, "width": px(w), "style": style}}


def color(v, d):
    return {"$value": v, "$description": d}


# ------------------------------------------------------------------ tokens
HERO = {
    "abyss": color("#040d14", "Deepest navy, start of the hero gradient"),
    "deep": color("#0a2433", "Navy, end of the hero gradient"),
    "on_hero": color("#f2f8fb", "Text on the hero slides"),
    "hero_mute": color("#a3bcc8", "Secondary text on the hero slides"),
    "hero_teal": color("#4cc3d6", "Accent on the hero slides"),
    "hero_amber": color("#f2a64a", "Signal on the hero slides"),
    "hero_line": color("#1f4358", "Hairlines on the hero slides"),
}


def tokens():
    return {
        "color": dict({"$type": "color"}, **HERO),
        "space": {"$type": "dimension",
                  "d1": dim(8), "d2": dim(12), "d3": dim(16), "d4": dim(24),
                  "d5": dim(32), "d6": dim(48), "d7": dim(64)},
        "size": {"$type": "dimension",
                 "slide_h": dim(720, "Slide height"),
                 "tick": dim(56, "Accent bar"),
                 "mark": dim(34, "Logo mark"),
                 "mono": dim(76, "Monogram circle"),
                 "icon": dim(56, "Card icon"),
                 "w_head": dim(1152, "Headline measure"),
                 "w_hero": dim(700, "Hero headline measure"),
                 "w_lede": dim(900, "Lede measure"),
                 "w_card": dim(300, "Narrow column"),
                 "hero_art": dim(460, "Hero artwork"),
                 "usv_art": dim(580, "USV drawing")},
        "radius": {"$type": "dimension", "tile": dim(18), "chip": dim(999)},
        "border": {"$type": "border",
                   "d_line": border("line", 1),
                   "d_head": border("ink", 2),
                   "d_amber": border("amber", 3),
                   "d_dash": border("amber", 2, "dashed"),
                   "d_hero": border("hero_line", 1)},
        "type": {"$type": "typography",
                 "d_hero": typo("head", 76, "bold", 1.26, -2),
                 "d_hero2": typo("head", 58, "bold", 1.24, -1.5),
                 "d_title": typo("head", 46, "bold", 1.2, -1),
                 "d_h2": typo("head", 28, "semi-bold", 1.2),
                 "d_h3": typo("head", 24, "semi-bold", 1.25),
                 "d_lede": typo("sans", 26, "normal", 1.4),
                 "d_body": typo("sans", 20, "normal", 1.45),
                 "d_bodyb": typo("sans", 20, "semi-bold", 1.45),
                 "d_bodyl": typo("sans", 22, "normal", 1.4),
                 "d_small": typo("sans", 17, "normal", 1.4),
                 "d_label": typo("mono", 13, "semi-bold", 1.3, 1.8),
                 "d_num": typo("head", 76, "bold", 1.25, -2),
                 "d_num2": typo("head", 46, "bold", 1.25, -1),
                 "d_cell": typo("sans", 19, "normal", 1.35),
                 "d_cellb": typo("sans", 19, "semi-bold", 1.35)},
    }


# -------------------------------------------------------------- components
def comp(prim, props=None, variants=None, states=None):
    o = {"primitive": prim}
    if props:
        o["props"] = props
    if variants:
        o["variants"] = variants
    if states:
        o["states"] = states
    return o


COMPONENTS = {
    "book": comp("stack"),
    "deck": comp("stack", {"background": "{color.paper}", "color": "{color.ink}", "typography": "{type.d_body}"}),
    "slide": comp("stack", {"background": "{color.paper}", "color": "{color.ink}", "typography": "{type.d_body}",
                            "padding_x": "{space.d7}", "padding_top": "{space.d6}", "padding_bottom": "{space.d3}",
                            "height": "{size.slide_h}", "clip": "hidden", "justify": "between", "gap": "{space.d3}"}),
    "slide_hero": comp("stack", {"background": "{color.deep}", "color": "{color.on_hero}", "typography": "{type.d_body}",
                                 "padding_x": "{space.d7}", "padding_top": "{space.d6}", "padding_bottom": "{space.d3}",
                                 "height": "{size.slide_h}", "clip": "hidden", "justify": "between", "gap": "{space.d3}"}),
    "main": comp("stack", {"gap": "{space.d4}"}),
    "rail": comp("stack", {"direction": "row", "justify": "between", "align": "center", "typography": "{type.d_label}",
                           "color": "{color.mute}", "rule_top": "{border.d_line}", "padding_top": "{space.d2}",
                           "case": "uppercase"}),
    "rail_hero": comp("stack", {"direction": "row", "justify": "between", "align": "center", "typography": "{type.d_label}",
                                "color": "{color.hero_mute}", "rule_top": "{border.d_hero}", "padding_top": "{space.d2}",
                                "case": "uppercase"}),
    "brand": comp("stack", {"direction": "row", "align": "center", "gap": "{space.d2}"}),
    "mark": comp("figure", {"width": "{size.mark}"}),
    "accent": comp("stack", {"width": "{size.tick}", "padding_top": "{space.d1}", "rule": "{border.accent}"}),
    "kicker": comp("text", {"typography": "{type.d_label}", "color": "{color.tealtext}", "case": "uppercase"}),
    "kicker_hero": comp("text", {"typography": "{type.d_label}", "color": "{color.hero_teal}", "case": "uppercase"}),
    "headline": comp("heading", {"level": 1, "typography": "{type.d_title}", "color": "{color.ink}", "maxwidth": "{size.w_head}"}),
    "headline_hero": comp("heading", {"level": 1, "typography": "{type.d_hero}", "color": "{color.on_hero}", "maxwidth": "{size.w_hero}"}),
    "headline_hero2": comp("heading", {"level": 1, "typography": "{type.d_hero2}", "color": "{color.on_hero}", "maxwidth": "{size.w_head}"}),
    "h2": comp("heading", {"level": 2, "typography": "{type.d_h2}", "color": "{color.ink}"}),
    "h3": comp("heading", {"level": 3, "typography": "{type.d_h3}", "color": "{color.ink}"}),
    "lede": comp("text", {"typography": "{type.d_lede}", "color": "{color.mute}", "maxwidth": "{size.w_lede}"}),
    "lede_hero": comp("text", {"typography": "{type.d_lede}", "color": "{color.hero_mute}", "maxwidth": "{size.w_hero}"}),
    "body": comp("text", {"typography": "{type.d_body}", "color": "{color.ink}"},
                 {"strong": {"typography": "{type.d_bodyb}"}, "mute": {"color": "{color.mute}"}}),
    "bodyl": comp("text", {"typography": "{type.d_bodyl}", "color": "{color.mute}"}),
    "small": comp("text", {"typography": "{type.d_small}", "color": "{color.mute}"}),
    "label": comp("text", {"typography": "{type.d_label}", "color": "{color.mute}", "case": "uppercase"}),
    "num": comp("text", {"typography": "{type.d_num}", "color": "{color.tealtext}"},
                {"amber": {"color": "{color.amber}"}, "ink": {"color": "{color.ink}"}, "sm": {"typography": "{type.d_num2}"}}),
    "g12": comp("grid", {"columns": 12, "gap": "{space.d5}", "align": "start"}),
    "g2": comp("grid", {"columns": 2, "gap": "{space.d4}", "align": "stretch"}),
    "g3": comp("grid", {"columns": 3, "gap": "{space.d4}", "align": "stretch"}),
    "g4": comp("grid", {"columns": 4, "gap": "{space.d4}", "align": "stretch"}),
    "g6": comp("grid", {"columns": 6, "gap": "{space.d3}", "align": "start"}),
    "col": comp("stack", {"gap": "{space.d3}"}),
    "row": comp("stack", {"direction": "row", "gap": "{space.d3}", "align": "center", "wrap": "wrap"}),
    "tile": comp("card", {"padding": "{space.d4}", "gap": "{space.d2}", "background": "{color.panel}",
                          "border": "{border.d_line}", "radius": "{radius.tile}"},
                 {"amber": {"border": "{border.d_amber}"}, "plain": {"background": "{color.paper}"}}),
    "tile_dash": comp("card", {"padding": "{space.d4}", "gap": "{space.d2}", "border": "{border.d_dash}", "radius": "{radius.tile}"}),
    "chip": comp("badge", {"typography": "{type.d_small}", "padding_x": "{space.d3}", "padding_y": "{space.d1}",
                           "radius": "{radius.chip}", "border": "{border.d_line}", "color": "{color.ink2}"},
                 {"teal": {"background": "{color.tealtint}", "color": "{color.tealtext}"},
                  "amber": {"background": "{color.ambertint}", "color": "{color.warn}"}}),
    "chip_hero": comp("badge", {"typography": "{type.d_small}", "padding_x": "{space.d3}", "padding_y": "{space.d1}",
                                "radius": "{radius.chip}", "border": "{border.d_hero}", "color": "{color.on_hero}"}),
    "callout": comp("stack", {"padding": "{space.d4}", "gap": "{space.d1}", "background": "{color.tealtint}",
                              "rule_left": "{border.accent}", "radius": "{radius.tile}"},
                    {"amber": {"background": "{color.ambertint}", "rule_left": "{border.d_amber}"}}),
    "fig": comp("figure", {}),
    "icon": comp("figure", {"width": "{size.icon}"}),
    "mono": comp("stack", {"width": "{size.mono}", "height": "{size.mono}", "radius": "{radius.chip}",
                           "background": "{color.teal}", "color": "{color.onaccent}", "align": "center",
                           "justify": "center", "typography": "{type.d_h2}"}),
    "dtable": comp("table", {"typography": "{type.d_cell}"}),
    "drow": comp("row"),
    "dth": comp("cell", {"head": True, "case": "uppercase", "typography": "{type.d_label}", "color": "{color.tealtext}",
                         "padding": "{space.d2}", "rule": "{border.d_head}"}),
    "dtd": comp("cell", {"padding": "{space.d3}", "rule": "{border.cell}", "typography": "{type.d_cell}"},
                {"b": {"typography": "{type.d_cellb}"}, "hl": {"typography": "{type.d_cellb}", "color": "{color.tealtext}"}, "t": {"padding": "{space.d2}"}, "tb": {"typography": "{type.d_cellb}", "padding": "{space.d2}"}}),
}


def design_system():
    put(os.path.join(DS, "spec.yaml"), js({
        "name": "korsar-deck",
        "extends": ["korsar"],
        "breakpoints": {"slide": {"width": 1280, "height": 720, "paper": True}},
        "themes": ["light", "dark"],
        "page": "deck",
        "components": list(COMPONENTS),
        "overrides": {"components": ["brand", "callout", "chip", "tile"]},
        "screens": [],
    }))
    for name, c in COMPONENTS.items():
        put(os.path.join(DS, "components", name + ".yaml"), js(c))
    for theme in ("light", "dark"):
        put(os.path.join(DS, "tokens", theme + ".tokens.json"), js(tokens()))


# --------------------------------------------------------------------- svg
def V(n):
    return "var(--rw-color\\.%s)" % n


STYLE = (
    ".t{font-family:Inter,sans-serif;fill:%s}.m{fill:%s}.b{font-weight:600}"
    ".mono{font-family:'JetBrains Mono',monospace}.h{font-family:'Space Grotesk',sans-serif;font-weight:700}"
    ".ln{stroke:%s;stroke-width:1;fill:none}" % (V("ink"), V("mute"), V("line"))
)


def svg(w, h, body, label, extra=""):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" role="img" aria-label="%s">'
            "<style>%s%s</style>%s</svg>\n") % (w, h, label, STYLE, extra, body)


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;")


def hbar_chart(rows, w, rh, lw, rw, mx, fs=17, ticks=None, tf=None, marks=None):
    """rows: dict(l, v, t, c, lo?, m?)  -> svg body, height"""
    top = 6
    h = top + len(rows) * rh + (26 if ticks else 8)
    x = lambda v: lw + (w - lw - rw) * v / mx
    s = ""
    for t in ticks or []:
        s += '<line x1="%.1f" x2="%.1f" y1="%d" y2="%d" class="ln"/>' % (x(t), x(t), top, top + len(rows) * rh)
        s += '<text class="t m mono" x="%.1f" y="%d" font-size="12" text-anchor="middle">%s</text>' % (
            x(t), top + len(rows) * rh + 18, (tf or str)(t))
    for i, r in enumerate(rows):
        y = top + i * rh
        a = x(r["lo"]) if r.get("lo") is not None else lw
        b = x(r["v"])
        s += '<text class="t" x="0" y="%.1f" font-size="%d">%s</text>' % (y + rh / 2 + fs * 0.35, fs, esc(r["l"]))
        s += '<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="5" fill="%s"/>' % (
            a, y + 7, max(3, b - a), rh - 14, V(r.get("c", "teal")))
        s += '<text class="t b mono" x="%.1f" y="%.1f" font-size="%d">%s</text>' % (
            b + 8, y + rh / 2 + fs * 0.33, fs - 3, esc(r["t"]))
        if r.get("m") is not None:
            s += '<line x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f" stroke="%s" stroke-width="3"/>' % (
                x(r["m"]), x(r["m"]), y + 3, y + rh - 3, V("amber"))
    for m in marks or []:
        s += '<line x1="%.1f" x2="%.1f" y1="%d" y2="%d" stroke="%s" stroke-width="2" stroke-dasharray="6 5"/>' % (
            x(m["v"]), x(m["v"]), top, top + len(rows) * rh, V("amber"))
        s += '<text class="t mono" x="%.1f" y="%d" font-size="12" style="fill:%s">%s</text>' % (
            x(m["v"]) + 5, top + 12, V("warn"), esc(m["l"]))
    return s, h


def chart_pain():
    rows = [{"l": "Collision, fixed object", "v": 929, "t": "929 · 69 deaths"},
            {"l": "Collision, vessel", "v": 747, "t": "747 · 43 deaths", "c": "amber"},
            {"l": "Grounding", "v": 394, "t": "394 · 13 deaths"}]
    s, h = hbar_chart(rows, 640, 46, 230, 170, 929, fs=18)
    return svg(640, h, s, "Top incident types, US Coast Guard 2024")


def chart_f1():
    rows = [{"l": "Marina, day", "v": .71, "t": "0.71", "c": "good", "m": .60},
            {"l": "Dusk", "v": .61, "t": "0.61", "c": "good", "m": .60},
            {"l": "Night", "v": .25, "t": "0.25", "c": "bad", "m": .50},
            {"l": "Shore", "v": .24, "t": "0.24", "c": "bad", "m": .60}]
    s, h = hbar_chart(rows, 640, 48, 150, 80, 1.0, fs=18, ticks=[0, .25, .5, .75, 1], tf=lambda v: "%.2f" % v)
    return svg(640, h, s, "Detection F1 by condition against target")


def chart_price():
    rows = [{"l": "Sea.AI Lite, daylight", "v": 4490, "t": "€4,490", "c": "faint"},
            {"l": "Sea.AI 320, thermal", "v": 8290, "t": "€8,290", "c": "faint"},
            {"l": "Sea.AI 640, thermal", "v": 17990, "t": "€17,990", "c": "faint"},
            {"l": "Korsar Sentinel", "v": 10000, "t": "€10,000", "c": "amber"},
            {"l": "Korsar founding customer", "v": 4990, "t": "€4,990", "c": "amber"}]
    s, h = hbar_chart(rows, 660, 62, 270, 100, 20000, fs=18, ticks=[0, 5000, 10000, 15000, 20000],
                      tf=lambda v: "€%dk" % (v // 1000))
    return svg(660, h, s, "List price comparison in euros")


def chart_market():
    w, lw, rw, rh = 660, 250, 170, 58
    lg = lambda v: math.log10(v / 10) / math.log10(2000)
    x = lambda v: lw + (w - lw - rw) * lg(v)
    rows = [("Croatia charter", 45, "€45M", None, "amber"), ("Five-country charter", 104, "€104M", None, "amber"),
            ("Global charter", 500, "€0.5 to 0.8B", 800, "teal"), ("All unmanned vessels", 745, "€0.75 to 1.1B", 1118, "faint")]
    s = ""
    for t, lab in ((10, "€10M"), (100, "€100M"), (1000, "€1B")):
        s += '<line x1="%.1f" x2="%.1f" y1="6" y2="%d" class="ln"/><text class="t m mono" x="%.1f" y="%d" font-size="12" text-anchor="middle">%s</text>' % (
            x(t), x(t), 6 + rh * 4, x(t), 6 + rh * 4 + 18, lab)
    for i, (l, v, t, hi, c) in enumerate(rows):
        y = 6 + i * rh
        b = x(hi or v)
        s += '<text class="t" x="0" y="%.1f" font-size="19">%s</text>' % (y + rh / 2 + 6, l)
        s += '<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="5" fill="%s"/>' % (lw, y + 10, b - lw, rh - 20, V(c))
        if hi:
            s += '<line x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f" stroke="%s" stroke-width="3"/>' % (x(v), x(v), y + 10, y + rh - 10, V("paper"))
        s += '<text class="t b mono" x="%.1f" y="%.1f" font-size="14">%s</text>' % (b + 8, y + rh / 2 + 5, t)
    return svg(w, 6 + rh * 4 + 26, s, "Market size on a log scale")


def chart_revenue():
    w, h, lw, bt, tp = 660, 330, 56, 38, 16
    data = {"Conservative": ("faint", [.05, .60, 1.50]), "Base": ("teal", [.19, 1.50, 4.00]), "Ambitious": ("amber", [.50, 3.00, 8.99])}
    mx = 10
    y = lambda v: h - bt - (h - bt - tp) * v / mx
    gw = (w - lw - 8) / 3
    bw = gw / 4.2
    s = ""
    for v in (0, 2, 4, 6, 8, 10):
        s += '<line x1="%d" x2="%d" y1="%.1f" y2="%.1f" class="ln"/><text class="t m mono" x="%d" y="%.1f" font-size="12" text-anchor="end">€%dM</text>' % (
            lw, w - 8, y(v), y(v), lw - 8, y(v) + 4, v)
    for j, (name, (c, vals)) in enumerate(data.items()):
        for i, v in enumerate(vals):
            x0 = lw + i * gw + gw * 0.12 + j * bw * 1.08
            s += '<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="4" fill="%s"/>' % (x0, y(v), bw, y(0) - y(v), V(c))
            s += '<text class="t b mono" x="%.1f" y="%.1f" font-size="12" text-anchor="middle">%s</text>' % (
                x0 + bw / 2, y(v) - 6, ("%.2f" % v) if v < 1 else ("%.1f" % v))
    for i, lab in enumerate(("Year 1, pilot", "Year 2", "Year 3")):
        s += '<text class="t m" x="%.1f" y="%d" font-size="15" text-anchor="middle">%s</text>' % (lw + i * gw + gw / 2, h - 10, lab)
    return svg(w, h, s, "Revenue scenarios by year in million euros")


def chart_margin():
    rows = [{"l": "Two thermal cores", "lo": 4, "v": 26, "t": "4 to 26%", "c": "bad"},
            {"l": "One-core variant", "lo": 30, "v": 46, "t": "30 to 46%", "c": "amber"}]
    s, h = hbar_chart(rows, 500, 64, 190, 100, 60, fs=18, ticks=[0, 10, 20, 30, 40, 50, 60], tf=lambda v: "%d%%" % v,
                      marks=[{"v": 50, "l": "50% target"}])
    return svg(500, h, s, "Gross margin at 10,000 euros by variant")


def chart_use():
    rows = [("People, from month 7", 62), ("Pilot batch, part prepaid", 60), ("Prototype hardware", 34),
            ("Legal, IP, freedom to operate", 26), ("Certification, lab tests", 24), ("Data, labelling, compute", 16),
            ("Marketing, shows", 13), ("Sea time", 7), ("Reserve", 8)]
    rr = [{"l": l, "v": v, "t": "€%dk" % v, "c": "mute" if l == "Reserve" else "amber"} for l, v in rows]
    s, h = hbar_chart(rr, 640, 40, 270, 90, 70, fs=17)
    return svg(640, h, s, "Use of 250 thousand euros over nine months")


def chart_funding():
    rr = [{"l": "Vinnova stage 1", "v": 170, "t": "up to €170k", "c": "amber"},
          {"l": "Vinnova stage 2", "v": 350, "t": "up to €350k", "c": "amber"},
          {"l": "BattleVerse", "v": 60, "t": "up to €60k", "c": "teal"}]
    s, h = hbar_chart(rr, 560, 58, 190, 150, 350, fs=18)
    return svg(560, h, s, "Defence funding amounts in thousand euros")


def polar(ox, oy, r, deg):
    a = math.radians(deg)
    return ox + r * math.sin(a), oy - r * math.cos(a)


def hero_radar():
    w, h, ox, oy = 520, 540, 260, 500
    H = lambda n: V(n)
    s = ""
    for r in (90, 160, 230, 300):
        x1, y1 = polar(ox, oy, r, -56)
        x2, y2 = polar(ox, oy, r, 56)
        s += '<path d="M%.1f %.1f A%d %d 0 0 1 %.1f %.1f" fill="none" stroke="%s" stroke-width="1.2"/>' % (x1, y1, r, r, x2, y2, H("hero_line"))
    for deg in (-56, -28, 0, 28, 56):
        x, y = polar(ox, oy, 300, deg)
        s += '<line x1="%d" y1="%d" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="1" stroke-dasharray="3 6"/>' % (ox, oy, x, y, H("hero_line"))
    for r, lab in ((90, "0.5 km"), (160, "1 km"), (230, "1.5 km"), (300, "2 km")):
        x, y = polar(ox, oy, r, 4)
        s += '<text class="mono" x="%.1f" y="%.1f" font-size="11" style="fill:%s">%s</text>' % (x + 6, y + 4, H("hero_mute"), lab)
    s += ('<defs><radialGradient id="gl" cx="50%%" cy="86%%" r="44%%"><stop offset="0" style="stop-color:%s;stop-opacity:.34"/>'
          '<stop offset="1" style="stop-color:%s;stop-opacity:0"/></radialGradient></defs><rect width="%d" height="%d" fill="url(#gl)"/>') % (H("hero_teal"), H("hero_teal"), w, h)
    a1, a2 = -4, 30
    p1, p2 = polar(ox, oy, 300, a1), polar(ox, oy, 300, a2)
    s += ('<defs><linearGradient id="sw" x1="0" y1="1" x2="0" y2="0"><stop offset="0" style="stop-color:%s;stop-opacity:.0"/>'
          '<stop offset="1" style="stop-color:%s;stop-opacity:.30"/></linearGradient></defs>') % (H("hero_teal"), H("hero_teal"))
    s += '<path d="M%d %d L%.1f %.1f A300 300 0 0 1 %.1f %.1f Z" fill="url(#sw)"/>' % (ox, oy, p1[0], p1[1], p2[0], p2[1])
    s += '<line x1="%d" y1="%d" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="2"/>' % (ox, oy, p2[0], p2[1], H("hero_teal"))
    targets = [(120, -30, "amber", "TRK 01", "1.8 km"), (205, 14, "teal", "TRK 02", "1.4 km"),
               (262, -40, "teal", "TRK 03", "0.9 km"), (75, 34, "amber", "TRK 04", "0.4 km")]
    for r, deg, c, name, rng in targets:
        x, y = polar(ox, oy, r, deg)
        tx, ty = polar(ox, oy, r + 34, deg - 9)
        col = H("hero_amber") if c == "amber" else H("hero_teal")
        s += '<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="1.5" stroke-dasharray="3 5"/>' % (tx, ty, x, y, col)
        s += '<path d="M%.1f %.1f l7 -11 l7 11 l-7 11 z" fill="%s"/>' % (x - 7, y, col)
        s += '<text class="mono" x="%.1f" y="%.1f" font-size="12" style="fill:%s">%s</text>' % (x + 14, y - 6, H("on_hero"), name)
        s += '<text class="mono" x="%.1f" y="%.1f" font-size="11" style="fill:%s">%s</text>' % (x + 14, y + 9, H("hero_mute"), rng)
    s += '<g stroke="%s" stroke-width="2.4" fill="none" stroke-linecap="round"><path d="M%d %d l-9 22"/><path d="M%d %d l9 22"/><path d="M%d %d l0 -12"/></g>' % (
        H("on_hero"), ox - 5, oy - 8, ox + 5, oy - 8, ox, oy - 8)
    s += '<circle cx="%d" cy="%d" r="4" fill="%s"/>' % (ox, oy - 22, H("hero_amber"))
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" role="img" aria-label="Radar view with tracked targets">%s</svg>\n') % (w, h, s)


def mark_svg():
    s = ('<g fill="none" stroke="%s" stroke-width="3.2" stroke-linecap="round">'
         '<path d="M6 36 A18 18 0 0 1 42 36"/><path d="M13 36 A11 11 0 0 1 35 36"/></g>'
         '<circle cx="24" cy="36" r="3.4" fill="%s"/>') % (V("tealtext"), V("amber"))
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" role="img" aria-label="Korsar mark">%s</svg>\n' % s


def mark_hero_svg():
    s = ('<g fill="none" stroke="%s" stroke-width="3.2" stroke-linecap="round">'
         '<path d="M6 36 A18 18 0 0 1 42 36"/><path d="M13 36 A11 11 0 0 1 35 36"/></g>'
         '<circle cx="24" cy="36" r="3.4" fill="%s"/>') % (V("hero_teal"), V("hero_amber"))
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" role="img" aria-label="Korsar mark">%s</svg>\n' % s


def icon(kind):
    st = 'fill="none" stroke="%s" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"' % V("tealtext")
    if kind == "see":
        b = ('<path d="M4 28 C14 10 42 10 52 28 C42 46 14 46 4 28 Z" %s/><circle cx="28" cy="28" r="8" %s/>'
             '<circle cx="28" cy="28" r="2.6" fill="%s"/>') % (st, st, V("amber"))
    elif kind == "think":
        b = ('<rect x="14" y="14" width="28" height="28" rx="5" %s/><rect x="22" y="22" width="12" height="12" rx="2" %s/>'
             '<path d="M20 14 V6 M28 14 V6 M36 14 V6 M20 50 V42 M28 50 V42 M36 50 V42 M14 20 H6 M14 28 H6 M14 36 H6 '
             'M50 20 H42 M50 28 H42 M50 36 H42" %s/>') % (st, st, st)
    else:
        b = ('<path d="M28 6 L52 48 H4 Z" %s/><path d="M28 22 V34" %s/><circle cx="28" cy="41" r="2.4" fill="%s"/>') % (st, st, V("amber"))
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 56 56" role="img" aria-label="%s icon">%s</svg>\n' % (kind, b)


def usv():
    w, h = 650, 396
    ink, mute, panel, amber, teal = V("ink"), V("mute"), V("panel"), V("amber"), V("teal")
    s = ""

    def lab(x, y, l1, l2=None, anchor="start", size=16):
        o = '<text class="t" x="%d" y="%d" font-size="%d" text-anchor="%s">%s</text>' % (x, y, size, anchor, l1)
        if l2:
            o += '<text class="t m" x="%d" y="%d" font-size="%d" text-anchor="%s">%s</text>' % (x, y + size + 3, size - 2, anchor, l2)
        return o

    def lead(x1, y1, x2, y2):
        return '<path d="M%d %d L%d %d" class="ln"/><circle cx="%d" cy="%d" r="2.6" fill="%s"/>' % (x1, y1, x2, y2, x2, y2, ink)

    s += '<text class="t m mono" x="0" y="12" font-size="12">SIDE VIEW</text>'
    wl = 168
    d = "M0 %d " % wl
    for k in range(8):
        d += "q25 %d 50 0 " % (-6 if k % 2 == 0 else 6)
    s += '<path d="%s" fill="none" stroke="%s" stroke-width="2" opacity=".55"/>' % (d, teal)
    s += ('<path d="M122 150 L420 150 C426 160 416 176 396 180 L150 180 C132 178 122 166 122 150 Z" fill="%s" stroke="%s" stroke-width="2.4"/>'
          '<path d="M140 150 H404" stroke="%s" stroke-width="3" stroke-linecap="round"/>') % (panel, ink, amber)
    s += '<path d="M270 150 V40" stroke="%s" stroke-width="5" stroke-linecap="round"/>' % ink
    s += ('<path d="M254 144 C250 120 250 90 258 66 L282 66 C290 90 290 120 286 144 Z" fill="%s" stroke="%s" stroke-width="3"/>'
          '<path d="M270 66 V144" stroke="%s" stroke-width="1.6"/>') % (amber, ink, ink)
    s += '<path d="M254 105 L150 105" stroke="%s" stroke-width="3.4" stroke-linecap="round"/>' % ink
    s += ('<path d="M150 80 L150 132 L134 132 Z" fill="%s" stroke="%s" stroke-width="2.4"/>'
          '<path d="M134 124 L122 134" stroke="%s" stroke-width="4" stroke-linecap="round"/>') % (panel, ink, amber)
    s += '<path d="M270 40 L322 40" stroke="%s" stroke-width="4" stroke-linecap="round"/>' % ink
    s += ('<rect x="318" y="26" width="56" height="40" rx="8" fill="%s" stroke="%s" stroke-width="2.4"/>'
          '<circle cx="334" cy="46" r="6" fill="%s"/><circle cx="358" cy="46" r="6" fill="%s"/>'
          '<rect x="324" y="16" width="44" height="7" rx="3" fill="%s" stroke="%s" stroke-width="2"/>') % (panel, ink, teal, amber, panel, ink)
    s += ('<ellipse cx="208" cy="190" rx="22" ry="8" fill="%s" stroke="%s" stroke-width="2.4"/>'
          '<path d="M208 182 V178" stroke="%s" stroke-width="3"/><path d="M184 182 V198" stroke="%s" stroke-width="3" stroke-linecap="round"/>') % (panel, ink, ink, amber)
    s += '<path d="M126 160 L120 200" stroke="%s" stroke-width="6" stroke-linecap="round"/>' % amber
    s += lab(0, 38, "Tail boom, fin, tab") + lead(72, 46, 142, 96)
    s += lab(228, 60, "Wingsail", anchor="end") + lead(232, 64, 256, 80)
    s += '<g>' + lab(386, 34, "Sensor head", "radar, thermal, visible") + '</g>' + lead(380, 46, 372, 46)
    s += '<g>' + lab(0, 196, "Rudder", "small, electric") + '</g>' + lead(60, 190, 118, 188)
    s += lab(208, 218, "Thrusters", "one per hull", anchor="middle") + lead(208, 200, 208, 198)
    s += ('<text class="t" x="434" y="152" font-size="16">Twin hull, 2.4 to 3 m</text>'
          '<text class="t m" x="434" y="171" font-size="15">(current best 2.4 m),</text>'
          '<text class="t m" x="434" y="190" font-size="15">about 109 kg</text>') + lead(430, 150, 416, 156)
    # top view
    ty = 20
    s += '<text class="t m mono" x="0" y="%d" font-size="12">TOP VIEW, SCHEMATIC</text>' % (252 + ty)
    for cy in (284 + ty, 346 + ty):
        s += ('<path d="M150 %d H372 Q404 %d 372 %d H150 Z" fill="%s" stroke="%s" stroke-width="2.4"/>') % (cy - 11, cy, cy + 11, panel, ink)
    cb = (315 + ty)
    for x in (156, 208, 338):
        s += '<rect x="%d" y="%d" width="9" height="%d" fill="%s" stroke="%s" stroke-width="2"/>' % (x, 284 + ty, 62, panel, ink)
    s += '<path d="M270 %d C270 %d 288 %d 306 %d C288 %d 270 %d 270 %d Z" fill="%s" stroke="%s" stroke-width="2.4"/>' % (cb, cb - 6, cb - 8, cb, cb + 8, cb + 6, cb, amber, ink)
    s += '<path d="M270 %d L214 %d" stroke="%s" stroke-width="3" stroke-linecap="round"/><path d="M214 %d L214 %d" stroke="%s" stroke-width="3"/>' % (cb, cb + 2, ink, cb - 9, cb + 13, ink)
    s += '<rect x="308" y="%d" width="18" height="16" rx="4" fill="%s" stroke="%s" stroke-width="2"/>' % (cb - 8, teal, ink)
    for cy in (284 + ty, 346 + ty):
        s += '<ellipse cx="160" cy="%d" rx="9" ry="5" fill="%s" stroke="%s" stroke-width="2"/>' % (cy, panel, ink)
    s += '<path d="M156 %d H136 V%d H156" fill="%s" stroke="%s" stroke-width="2.4"/>' % (cb - 6, cb + 6, amber, ink)
    s += lab(0, cb + 4, "Rudder", "small, electric") + lead(56, cb + 20, 134, cb + 2)
    s += lab(0, 284 + ty - 2, "Thrusters") + lead(70, 284 + ty - 6, 152, 284 + ty)
    s += lab(430, 284 + ty - 6, "Cross beams") + lead(428, 284 + ty - 10, 342, 284 + ty + 4)
    s += lab(430, cb - 4, "Wingsail, tail boom,", "fin, tab") + lead(428, cb - 8, 304, cb - 3)
    s += lab(430, 346 + ty + 12, "Sensor head") + lead(428, 346 + ty + 8, 320, cb + 6)
    return svg(w, h, s, "Twin-hull USV with wingsail, shown from the side and from above")


# ------------------------------------------------------------- the content
STR = {}


def t(key, text):
    parts = key.split(".")
    d = STR
    for p in parts[:-1]:
        d = d.setdefault(p, {})
    d[parts[-1]] = text
    return "{{t.%s}}" % key


def N(component, text=None, props=None, children=None, variant=None):
    n = {"component": component}
    if text is not None:
        n["text"] = text
    if props:
        n["props"] = props
    if variant:
        n["variant"] = variant
    if children:
        n["children"] = children
    return n


def fig(src, alt, width=None):
    p = {"src": src, "alt": alt}
    if isinstance(width, str):
        p["width"] = width
    return N("fig", props=p)


def rail(n, hero=False):
    comp_ = "rail_hero" if hero else "rail"
    return N(comp_, children=[
        N("brand", children=[N("mark", props={"src": "assets/mark-hero.svg" if hero else "assets/mark.svg", "alt": t("alt.mark", "Korsar mark")}),
                             N("label", t("rail.brand", "Korsar d.o.o."), props={"color": "{color.hero_mute}"} if hero else None)]),
        N("label", t("rail.n%d" % n, "%02d / 15" % n), props={"color": "{color.hero_mute}"} if hero else None)])


def head(k, kicker, headline, lede=None):
    kids = [N("accent"), N("kicker", t(k + ".kicker", kicker)), N("headline", t(k + ".head", headline))]
    if lede:
        kids.append(N("lede", t(k + ".lede", lede)))
    return kids


def slide(n, main, gap=None):
    return N("slide", children=[N("main", props={"gap": gap} if gap else None, children=main), rail(n)])


def tight(n):
    n["children"][0].setdefault("props", {})["gap"] = "{space.d3}"
    return n


def tile(k, value, label, variant=None, tv=None):
    return N("tile", variant=tv, children=[N("num", t(k + ".v", value), variant=variant),
                                           N("small", t(k + ".l", label))])


def slides():
    S = []

    def step(k, n, title, text):
        return N("tile", children=[N("num", t(k + ".n", n), variant="sm"), N("h3", t(k + ".h", title)), N("bodyl", t(k + ".t", text))])

    def pipe(k, title, lines):
        return N("tile", children=[N("h3", t(k + ".h", title))] + [N("body", t("%s.l%d" % (k, i), x), variant="mute") for i, x in enumerate(lines)])

    def nxt(k, d, x):
        return N("tile", variant="plain", children=[N("label", t(k + ".d", d)), N("small", t(k + ".t", x))])

    # 1 cover
    S.append(N("slide_hero", children=[
        N("g12", props={"align": "center"}, children=[
            N("main", props={"span": 7, "gap": "{space.d4}"}, children=[
                N("brand", children=[N("mark", props={"src": "assets/mark-hero.svg", "alt": t("alt.mark", "Korsar mark"), "width": "{size.mark}"}),
                                     N("label", t("s1.name", "Korsar"), props={"color": "{color.on_hero}"})]),
                N("kicker_hero", t("s1.kicker", "Investor deck, November 2026")),
                N("headline_hero", t("s1.head", "A maritime\ndata company.")),
                N("lede_hero", t("s1.lede", "Autonomous boats collect multi-sensor data at sea. Self-supervised labelling turns it into the strongest perception stack. The same stack drives the boats.")),
                N("row", children=[N("chip_hero", t("s1.c1", "Raising €250k")), N("chip_hero", t("s1.c2", "Sentinel head, about €10,000")),
                                   N("chip_hero", t("s1.c3", "Autonomous USV"))])]),
            N("col", props={"span": 5}, children=[fig("assets/hero-radar.svg", t("alt.radar", "Radar view with four tracked targets"), "{size.hero_art}")])]),
        rail(1, True)]))
    # 2 problem
    S.append(tight(slide(2, head("s2", "The problem", "Most boating incidents are collisions") + [
        N("g12", children=[
            N("tile", props={"span": 5}, children=[N("num", t("s2.big", "56%")),
                                                   N("body", t("s2.bigl", "of 3,887 reported US boating incidents in 2024 were collisions with vessels, objects and groundings."))]),
            N("col", props={"span": 7}, children=[
                fig("assets/chart-pain.svg", t("alt.pain", "Top incident types"), 560),
                N("g2", children=[tile("s2.t1", "747", "vessel against vessel incidents, 19% of the total", variant="sm"),
                                  tile("s2.t2", "43", "deaths in vessel against vessel collisions, 8% of deaths", variant="sm")])])]),
        N("body", t("s2.note", "Night, fog and glare defeat a tired human lookout. Charter guests sail unfamiliar boats in busy water."), variant="strong"),
        N("small", t("s2.src", "Source: US Coast Guard, Recreational Boating Statistics 2024. These are US figures; no European equivalent was found."))])))
    # 3 flywheel
    S.append(tight(slide(3, head("s3", "The flywheel", "Autonomy collects data, data builds perception") + [
        N("g3", children=[
            step("s3a", "1", "Autonomous boats collect data", "USVs and Sentinel heads record radar, thermal and low-light, and sonar on USVs, in every condition."),
            step("s3b", "2", "Self-supervised labelling", "Lidar, IMU, RTK, AIS and radar Doppler supply ground truth. People verify only what the uncertainty ranking surfaces."),
            step("s3c", "3", "Stronger perception stack", "Better detection makes autonomous operation safer, which puts more boats at sea.")]),
        N("callout", variant="amber", children=[N("body", t("s3.cal", "More boats at sea collect more data. Data is the moat, and autonomy is how it is collected."), variant="strong")]),
        ])))
    # 4 data engine
    S.append(tight(slide(4, head("s4", "The data engine", "Three pipelines build the moat") + [
        N("g3", children=[
            pipe("s4a", "Collect", ["Recording rigs at sea, then an unattended rig from Feb 2027", "Customer heads record in shadow mode", "AIS gives measured detection ranges on every passage"]),
            pipe("s4b", "Label", ["Autolabel from lidar, IMU and RTK teachers", "Track propagation and an offboard refiner", "Target: 800 verified frames per labelling hour"]),
            pipe("s4c", "Simulate", ["A synthetic data generator mixed with real data", "Judged against a real-only control", "A vessel simulator designs and tests USVs in software"])]),
        N("callout", children=[N("body", t("s4.cal", "Plan: 1,000 sea hours and 4 M frames by August 2027. Only better synthetic data counts as progress, never a loss or weight change."), variant="strong")])])))
    # 5 proof
    S.append(tight(slide(5, head("s5", "Proof", "A working prototype, measured at sea") + [
        N("g4", children=[tile("s5.a", "32 h", "at sea by 22 Oct", variant="sm"), tile("s5.b", "131k", "camera frames", variant="sm"),
                          tile("s5.c", "621k", "labelled boxes", variant="sm"), tile("s5.d", "0.71", "best F1, marina day", variant="sm")]),
        N("g12", children=[
            N("col", props={"span": 7}, children=[N("label", t("s5.cl", "Detection F1, measured 6 Sep 2026, target in orange")), fig("assets/chart-f1.svg", t("alt.f1", "F1 by condition"), 520)]),
            N("col", props={"span": 5}, children=[
                N("callout", variant="amber", children=[N("h3", t("s5.nh", "Night is the gap")),
                                                       N("body", t("s5.nt", "The thermal camera first recorded on 5 September."))]),
                N("callout", children=[N("h3", t("s5.lh", "Learning curve")),
                                       N("body", t("s5.lt", "Hypothesis: +0.08 F1 per doubling of frames. Not yet measured."))])])]),
        ])))
    # 6 defensibility
    S.append(tight(slide(6, head("s6", "Defensibility", "The model can leak. The moat cannot.") + [
        N("g3", children=[
            N("tile", children=[N("h3", t("s6.a", "Student, not teacher")), N("small", t("s6.at", "Retail devices run a distilled student. The teacher and labelling pipeline stay in house."))]),
            N("tile", children=[N("h3", t("s6.b", "Separate lineages")), N("small", t("s6.bt", "The military USV runs its own model lineage, never the retail one."))]),
            N("tile", children=[N("h3", t("s6.c", "Device-bound")), N("small", t("s6.ct", "Encrypted engines and signed updates: a copy never receives improvements."))]),
            N("tile", children=[N("h3", t("s6.d", "Data loop")), N("small", t("s6.dt", "Fleet data returns to Korsar. A copier gets none."))]),
            N("tile", children=[N("h3", t("s6.e", "Sensor co-adaptation")), N("small", t("s6.et", "Models are trained for exact sensors, calibration and time sync."))]),
            N("tile", children=[N("h3", t("s6.f", "Long tail and evidence")), N("small", t("s6.ft", "Rare conditions and validated evidence keep improving after the average flattens."))])]),
        N("callout", variant="amber", children=[N("body", t("s6.cal", "A copy is a stale snapshot. Gains follow a log curve, so the curve restarts in new domains and moves up the stack."), variant="strong")])])))
    # 7 sentinel head
    S.append(slide(7, head("s7", "Sentinel head", "About €10,000, with no subscription") + [
        N("g12", children=[
            N("col", props={"span": 5}, children=[
                tile("s7.a", "€10,000", "Radar, two thermal cores, four low-light cameras and a Jetson Orin Nano. Ex VAT, direct.", variant="sm"),
                tile("s7.b", "€4,990", "Founding customer: printed v5 unit with the v6 upgrade included.", variant="sm", tv="amber"),
                N("small", t("s7.c", "Every installed head records in shadow mode, so each pilot earns revenue and data."))]),
            N("col", props={"span": 7}, children=[N("label", t("s7.cl", "List price against the camera-only alternative")),
                                                  fig("assets/chart-price.svg", t("alt.price", "Price comparison"), 600),
                                                  N("small", t("s7.src", "Sea.AI prices from its spec page, ex VAT."))])])]))
    # 8 USV
    S.append(tight(slide(8, head("s8", "USV", "The autonomous collection platform") + [
        N("g12", children=[
            N("col", props={"span": 7}, children=[fig("assets/usv.svg", t("alt.usv", "Twin-hull USV with wingsail"), "{size.usv_art}")]),
            N("col", props={"span": 5}, children=[
                N("tile", children=[N("body", t("s8.a", "Twin hull, 2.4 to 3 m (current best 2.4 m), about 109 kg"), variant="strong")]),
                N("tile", children=[N("body", t("s8.b", "Wingsail, rudder, thrusters"), variant="strong"), N("small", t("s8.bt", "Radar, thermal, visible cameras; sonar to follow."))]),
                N("tile", children=[N("body", t("s8.c", "35 h simulated endurance"), variant="strong"), N("small", t("s8.ct", "Against a 72 h target."))])])]),
        N("body", t("s8.cal", "Simulation only (design loop round 9, 22 Nov 2026), no vessel built. Vinnova Baltic Marine Watchdog Challenge: caps €170k and €350k, submission 2 Dec 2026, Stage 1 demo 21 to 23 Jun 2027. Funding is not confirmed."), variant="strong")])))
    # 9 market
    S.append(slide(9, head("s9", "Market", "Start where one buyer fits many boats") + [
        N("g12", children=[
            N("col", props={"span": 7}, children=[N("label", t("s9.cl", "Hardware at €10,000 a unit, log scale")),
                                                  fig("assets/chart-market.svg", t("alt.market", "Market size"), 640)]),
            N("col", props={"span": 5}, children=[tile("s9.a", "~4,500", "charter vessels in Croatia, an estimate", variant="sm"),
                                                  tile("s9.b", "~10,400", "vessels across five countries: about 5,900 in Greece, Italy, France and Turkey", variant="sm", tv="amber")])]),
        N("small", t("s9.src", "Fleet counts are listing-based estimates. Global charter of 50,000 to 80,000 vessels and the USV market of $0.8 to 1.2B are company-cited figures."))]))
    # 10 competition
    def crow(k, a, b, c):
        return N("drow", children=[N("dtd", t(k + ".a", a), variant="tb"), N("dtd", t(k + ".b", b), variant="t"), N("dtd", t(k + ".c", c), variant="t")])

    S.append(tight(slide(10, head("s10", "Competition", "What each rival did first") + [
        N("dtable", children=[
            N("drow", children=[N("dth", t("s10.h0", "Company")), N("dth", t("s10.h1", "First traction")), N("dth", t("s10.h2", "Raised (press, aggregators)"))]),
            crow("s10.r1", "Sea.AI", "Ocean-racing fleets, then dealers", "€3M Series A"),
            crow("s10.r2", "Orca AI", "An investor's ships, then shipping lines", "$72.5M Series B"),
            crow("s10.r3", "Saildrone", "A public ocean crossing, then NOAA", "$250M to $345M"),
            crow("s10.r4", "Sea Machines", "Retrofit autonomy kits for workboats", "$1.4M seed, $30M+ per own site"),
            crow("s10.r5", "Maritime Robotics", "Survey and offshore energy USVs", "Not disclosed"),
            crow("s10.r6", "Mirai Robotics", "Surveillance vessels, before any pilots", "$4.2M pre-seed")]),
        N("callout", children=[N("body", t("s10.cal", "No rival reviewed publishes synchronised radar, thermal and low-light data from small craft near shore."), variant="strong")])])))
    # 11 business model
    S.append(slide(11, head("s11", "Business model", "Hardware first, and margin is unconfirmed") + [
        N("g12", children=[
            N("col", props={"span": 7}, children=[N("label", t("s11.cl", "Revenue scenarios, million euros")),
                                                  fig("assets/chart-revenue.svg", t("alt.rev", "Revenue scenarios"), 600),
                                                  N("small", t("s11.leg", "Conservative 220 units (€2.1M), base 578 (€5.7M), ambitious 1,250 (€12.5M) over three selling years."))]),
            N("col", props={"span": 5}, children=[N("label", t("s11.ml", "Gross margin at €10,000")),
                                                  fig("assets/chart-margin.svg", t("alt.margin", "Gross margin"), 520),
                                                  N("body", t("s11.b1", "The v6 reference bill of materials is €7.4k to €9.6k. A 50% margin needs €5k or less."), variant="strong"),
                                                  N("small", t("s11.b2", "Planning assumptions, not customer commitments. No defence, data or subscription revenue is included."))])])]))
    # 12 traction
    S.append(tight(slide(12, head("s12", "Traction", "Pre-revenue, built and measured") + [
        N("g4", children=[
            N("tile", children=[N("label", t("s12.k1", "Built")), N("num", t("s12.n1", "6"), variant="sm"),
                                N("small", t("s12.d1", "systems: sensors, fusion, onboard UI, phone app, simulator and data pipeline."))]),
            N("tile", children=[N("label", t("s12.k2", "Measured")), N("num", t("s12.n2", "32 h"), variant="sm"),
                                N("small", t("s12.d2", "at sea, with 131k frames and 621k labelled boxes."))]),
            N("tile", children=[N("label", t("s12.k3", "Funding pipeline")), N("num", t("s12.n3", "€580k"), variant="sm"),
                                N("small", t("s12.d3", "up to: BattleVerse €60k submitted, Vinnova €520k due 2 Dec. None confirmed."))]),
            N("tile", variant="amber", children=[N("label", t("s12.k4", "Customers")), N("num", t("s12.n4", "0"), variant="sm"),
                                                 N("small", t("s12.d4", "signed so far. Campaign to 31 Jan: 5 letters of intent, 10 reservations."))])]),
        N("label", t("s12.nl", "Next twelve months")),
        N("g4", children=[nxt("s12.a", "Dec 2026", "BattleVerse result, 14 Dec"), nxt("s12.b", "Jan 2027", "Vinnova pitch, 14 to 15 Jan"),
                          nxt("s12.c", "Jun 2027", "Vinnova Stage 1 demo, 21 to 23 Jun"),
                          nxt("s12.d", "Sep 2027", "Seed round of €1.5M to €2.5M")])])))
    # 13 team
    S.append(slide(13, head("s13", "Team", "Two founders who build the whole stack") + [
        N("g2", children=[
            N("tile", children=[N("row", children=[N("mono", t("s13.m1", "SJ")), N("col", children=[N("h2", t("s13.n1", "Stefan Jacholke")), N("label", t("s13.r1", "CEO and CTO"))])]),
                                N("body", t("s13.b1", "MSc computer engineering, over eight years in software and machine learning. Built the perception stack, data pipeline, firmware and simulation. Leads product and international projects."), variant="mute")]),
            N("tile", children=[N("row", children=[N("mono", t("s13.m2", "AN")), N("col", children=[N("h2", t("s13.n2", "Antonio Nekić")), N("label", t("s13.r2", "COO"))])]),
                                N("body", t("s13.b2", "MSc mechanical engineering, over five years of engineering. Leads hardware production, installation, company operations, Croatian partners and public funding."), variant="mute")])]),
        N("callout", children=[N("body", t("s13.hire", "No employees yet. First hire: a USV and marine systems engineer to build and operate the vessel and run data collection. Then a sales and installation lead before pilot sales."), variant="strong")])]))
    # 14 ask
    S.append(slide(14, head("s14", "The ask", "€250k to ship the first pilots") + [
        N("g12", children=[
            N("col", props={"span": 5}, children=[
                N("tile", children=[N("num", t("s14.v", "€250k")), N("small", t("s14.l", "Equity, first outside round, open to €200k to €300k."))]),
                N("col", children=[N("h3", t("s14.mh", "Milestones it buys")),
                                   N("body", t("s14.m1", "130 sea hours, F1 0.60 by day and 0.50 at night"), variant="mute"),
                                   N("body", t("s14.m2", "20-unit pilot batch with charter operators"), variant="mute"),
                                   N("body", t("s14.m3", "CE file ready"), variant="mute")])]),
            N("col", props={"span": 7}, children=[N("label", t("s14.cl", "Use of proceeds, €k: about nine months of the €416k plan")),
                                                  fig("assets/chart-use.svg", t("alt.use", "Use of proceeds"), 560)])])]))
    # 15 vision
    S.append(N("slide_hero", children=[
        N("main", props={"gap": "{space.d4}"}, children=[
            N("kicker_hero", t("s15.kicker", "Vision")),
            N("headline_hero2", t("s15.head", "Self-driving boats, built on proprietary sea data.")),
            N("g3", children=[
                N("tile_dash", children=[N("label", t("s15.a", "Now"), props={"color": "{color.hero_teal}"}), N("body", t("s15.at", "Charter fleets on the Adriatic"), props={"color": "{color.on_hero}"})]),
                N("tile_dash", children=[N("label", t("s15.b", "Next"), props={"color": "{color.hero_teal}"}), N("body", t("s15.bt", "Private owners across the EU"), props={"color": "{color.on_hero}"})]),
                N("tile_dash", children=[N("label", t("s15.c", "Then"), props={"color": "{color.hero_teal}"}), N("body", t("s15.ct", "USVs for coast guards and ports"), props={"color": "{color.on_hero}"})])]),
            N("lede_hero", t("s15.exit", "Perception improves with every hour at sea, and leads to fully autonomous boats. A strategic exit is expected in five to eight years.")),
            N("row", children=[N("chip_hero", t("s15.c1", "hello@korsar.ai")), N("chip_hero", t("s15.c2", "korsar.ai")), N("chip_hero", t("s15.c3", "Korsar d.o.o., Croatia"))])]),
        rail(15, True)]))
    return S


def example():
    assets = {
        "mark.svg": mark_svg(), "mark-hero.svg": mark_hero_svg(), "hero-radar.svg": hero_radar(),
        "icon-see.svg": icon("see"), "icon-think.svg": icon("think"), "icon-warn.svg": icon("warn"), "usv.svg": usv(),
        "chart-pain.svg": chart_pain(), "chart-f1.svg": chart_f1(), "chart-price.svg": chart_price(),
        "chart-market.svg": chart_market(), "chart-revenue.svg": chart_revenue(), "chart-margin.svg": chart_margin(),
        "chart-use.svg": chart_use(), "chart-funding.svg": chart_funding(),
    }
    for name, body in assets.items():
        put(os.path.join(EX, "assets", name), body)
    deck = slides()
    STR["meta"] = {"locale": "en"}
    put(os.path.join(EX, "spec.yaml"), js({
        "name": "korsar-pitch", "extends": ["korsar-deck"], "themes": ["light", "dark"], "page": "deck",
        "components": [], "screens": ["deck"]}))
    put(os.path.join(EX, "screens", "deck.yaml"), js({
        "title": t("meta.title", "Korsar investor deck"), "pages": 15,
        "body": [N("book", children=deck)]}))
    put(os.path.join(EX, "strings", "en.yaml"), js(STR))
    for theme in ("light", "dark"):
        put(os.path.join(EX, "tokens", theme + ".tokens.json"), "{}\n")


if __name__ == "__main__":
    design_system()
    example()
    print("generated")
