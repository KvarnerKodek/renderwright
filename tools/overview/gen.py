#!/usr/bin/env python3
"""Generate examples/korsar-overview: the three-page Korsar overview (Sentinel, vessel, retrofit) for non-customer audiences.

python3 tools/overview/gen.py && python3 tools/brand/gen.py
"""
import json
import os
import shutil

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
EX = os.path.join(ROOT, "examples", "korsar-overview")
DS = os.path.join(ROOT, "design-systems", "korsar-brand")
BRAND = os.path.join(ROOT, "examples", "korsar-brand", "assets")
SRC = os.path.join(os.path.dirname(__file__), "assets")


def put(path, o):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(json.dumps(o, indent=2, ensure_ascii=False) + "\n")


def var(c):
    return "var(--rw-color\\.%s)" % c


def waves(y, x0=20, x1=900):
    d = " ".join(f"{'M' if i == 0 else 'L'}{x:.0f} {y + (3 if (x // 30) % 2 else -3):.0f}" for i, x in enumerate(range(x0, x1, 15)))
    return f'<path d="{d}" fill="none" stroke="{var("ink")}" stroke-opacity=".5" stroke-width="1.2" stroke-linecap="round"/>'


def arcs(cx, cy, radii):
    return "".join(f'<path d="M{cx + r * 0.848:.0f} {cy + r * 0.53:.0f} A{r} {r} 0 0 0 {cx + r * 0.848:.0f} {cy - r * 0.53:.0f}" fill="none" stroke="{var("signal")}" stroke-opacity="{.7 - i * .12:.2f}" stroke-width="1.6" stroke-linecap="round"/>' for i, r in enumerate(radii))


def target(x, y):
    return f'<circle cx="{x}" cy="{y}" r="9" fill="none" stroke="{var("signal")}" stroke-opacity=".45"/><circle cx="{x}" cy="{y}" r="3.6" fill="{var("signal")}"/>'


def box(x, y):
    return (f'<rect x="{x - 24}" y="{y}" width="48" height="26" rx="6" fill="var(--rw-color\\.metal)"/><rect x="{x - 12}" y="{y + 6}" width="24" height="13" rx="3" fill="var(--rw-color\\.ink)"/>'
            f'<circle cx="{x - 17}" cy="{y + 13}" r="3" fill="var(--rw-color\\.sea)"/><circle cx="{x + 17}" cy="{y + 13}" r="3" fill="var(--rw-color\\.sea)"/>')


def hull(x, y, w, d, op=1):
    return (f'<path d="M{x} {y} H{x + w * .9} C{x + w * .97} {y} {x + w} {y + d * .3} {x + w * 1.02} {y + d * .5} C{x + w * .86} {y + d * 1.4} {x + w * .6} {y + d * 1.7} {x + w * .4} {y + d * 1.7} '
            f'C{x + w * .12} {y + d * 1.7} {x + w * .02} {y + d * .9} {x} {y} Z" fill="var(--rw-color\\.paper)" stroke="{var("ink")}" stroke-width="1.6" fill-opacity="{op}" stroke-opacity="{op}"/>')


VESSEL = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 300" role="img">' + waves(236) + waves(250) + hull(150, 196, 400, 30, .45) + hull(120, 206, 420, 34)
          + f'<line x1="240" y1="206" x2="240" y2="78" stroke="{var("ink")}" stroke-width="3"/>' + box(240, 52) + arcs(240, 66, (80, 130, 180, 230))
          + '<path d="M400 210 C378 150 380 80 406 40 C432 80 436 150 420 210 Z" fill="var(--rw-color\\.paper)"/><rect x="424" y="110" width="18" height="70" rx="5" fill="' + var("signal") + '"/>'
          + target(620, 178) + target(790, 226) + '</svg>')
RETRO = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 300" role="img">' + waves(240) + waves(254) + hull(180, 188, 520, 40)
         + '<path d="M290 186 L335 142 L560 142 L610 186 Z" fill="var(--rw-color\\.panel)" stroke="' + var("ink") + '" stroke-width="1.4"/>'
         + "".join(f'<rect x="{352 + i * 52}" y="156" width="34" height="18" rx="4" fill="var(--rw-color\\.ink)"/>' for i in range(4))
         + f'<line x1="470" y1="142" x2="470" y2="58" stroke="{var("ink")}" stroke-width="3"/><line x1="440" y1="98" x2="500" y2="98" stroke="{var("ink")}" stroke-width="3"/>'
         + box(470, 30) + arcs(470, 44, (80, 130, 180, 230)) + target(800, 214)
         + f'<line x1="470" y1="44" x2="800" y2="214" stroke="{var("signal")}" stroke-opacity=".5" stroke-dasharray="4 6"/>' + '</svg>')


def t(key):
    return "{{t.%s}}" % key


def rail(n):
    c = {"props": {"color": "{color.hero_mute}"}}
    return {"component": "rail", "children": [{"component": "brand", "children": [{"component": "mark", "props": {"src": "assets/mark.svg", "alt": t("alt.mark")}}, {"component": "label", "text": t("brand")}]},
                                                  {"component": "label", "text": f"{t('page')}  ·  {n} / 3"}]}


def feat(k):
    return {"component": "col", "children": [{"component": "h3", "text": t(k + ".t")}, {"component": "small", "text": t(k + ".d")}]}


def card(k):
    return {"component": "tile", "children": [{"component": "h3", "text": t(k + ".t")}, {"component": "small", "text": t(k + ".d")}]}


def page(n, head_key, kids):
    return {"component": "slide", "children": [{"component": "main", "props": {"gap": "{space.d4}"}, "children": [
        {"component": "kicker", "text": t(f"p{n}.kicker")}, {"component": "headline", "text": t(f"p{n}.head")}, *kids]}, rail(n)]}


def build():
    shutil.rmtree(EX, ignore_errors=True)
    os.makedirs(os.path.join(EX, "assets"), exist_ok=True)
    for f in ("mark.svg", "mark.svg"):
        shutil.copy(os.path.join(BRAND, f), os.path.join(EX, "assets", f))
    shutil.copy(os.path.join(SRC, "unit.jpg"), os.path.join(EX, "assets", "unit.jpg"))
    shutil.copy(os.path.join(SRC, "usv.jpg"), os.path.join(EX, "assets", "usv.jpg"))
    put(os.path.join(DS, "components", "showcase_light.yaml"), {"primitive": "card", "props": {"background": "{color.stage_light}", "radius": "{radius.tile}", "padding": "{space.d4}", "align": "center", "justify": "center"}})
    put(os.path.join(DS, "components", "showcase.yaml"), {"primitive": "card", "props": {"background": "{color.stage}", "radius": "{radius.tile}", "padding": "{space.d4}", "align": "center", "justify": "center"}})
    open(os.path.join(EX, "assets", "vessel.svg"), "w").write(VESSEL + "\n")
    open(os.path.join(EX, "assets", "retrofit.svg"), "w").write(RETRO + "\n")
    for theme in ("light", "dark"):
        put(os.path.join(EX, "tokens", theme + ".tokens.json"), {})
    put(os.path.join(DS, "components", "art.yaml"), {"primitive": "figure", "props": {"width": "{size.hero_art}"}})
    put(os.path.join(DS, "components", "vessel.yaml"), {"primitive": "media", "props": {"width": "{size.vessel}"}})
    put(os.path.join(DS, "components", "product.yaml"), {"primitive": "media", "props": {"width": "{size.hero_art}"}})
    spec = json.load(open(os.path.join(DS, "spec.yaml")))
    for name in ("product", "art", "showcase", "showcase_light", "vessel"):
        if name not in spec["components"]:
            spec["components"].append(name)
    put(os.path.join(DS, "spec.yaml"), spec)
    put(os.path.join(EX, "spec.yaml"), {"name": "korsar-overview", "extends": ["korsar-brand"], "themes": ["light", "dark"], "page": "deck", "components": [], "screens": ["overview"]})
    s = {"meta": {"title": "Korsar: autonomy for every boat", "locale": "en"}, "alt": {"mark": "Korsar mark", "unit": "The Sentinel perception unit", "vessel": "The Telltale vessel with a Sentinel mast and tracked targets", "retro": "A boat retrofitted with Sentinel"}, "brand": "Korsar", "page": "Overview",
         "p1": {"kicker": "SENTINEL", "head": "Eyes for every boat.", "lede": "Sentinel is Korsar's perception system for the sea. It watches the water in every light and warns the crew before a close call becomes a collision."},
         "p2": {"kicker": "TELLTALE", "head": "Let the wind take the watch.", "lede": "An autonomous, wind-assisted surface vessel that patrols, watches and reports. Perception built for boats, turned into a vessel that does not need a crew."},
         "p3": {"kicker": "RETROFIT", "head": "Autonomy for boats already afloat.", "lede": "Most of the world's boats will never be replaced. Retrofit adds perception, then assistance, then autonomy to the vessels already in service."},
         "f1": {"t": "Sees in any light", "d": "Radar, thermal and low-light vision fused into one picture."}, "f2": {"t": "Thinks on the boat", "d": "Detection and tracking on an NVIDIA Jetson, even without a link to shore."},
         "f3": {"t": "Warns in time", "d": "Boats, buoys and swimmers flagged early."}, "f4": {"t": "Learns from the sea", "d": "Every voyage improves the models for every boat."},
         "c1": {"t": "Radar", "d": "Range and bearing through haze and rain"}, "c2": {"t": "Thermal", "d": "Warm targets and swimmers after dark"}, "c3": {"t": "Low-light vision", "d": "Colour detail at dusk and dawn"}, "c4": {"t": "Edge AI", "d": "Fusion and tracking on Jetson"},
         "u1": {"t": "Wind and electric", "d": "A wingsail does the work and electric thrusters cover the rest."}, "u2": {"t": "Self-steering", "d": "Plans its route, keeps clear of traffic and holds station."},
         "u3": {"t": "Sentinel inside", "d": "The same perception stack is the sensor payload."}, "u4": {"t": "A data engine", "d": "Every mission collects sea data that improves the models."},
         "l1": {"t": "Level 1: Awareness", "d": "Sentinel on the mast warns the crew early."}, "l2": {"t": "Level 2: Assisted helming", "d": "Collision avoidance advises the helm."}, "l3": {"t": "Level 3: Supervised autonomy", "d": "The boat drives legs of a passage with the crew in command."}}
    put(os.path.join(EX, "strings", "en.yaml"), s)
    p1 = page(1, "p1", [{"component": "g12", "props": {"align": "center"}, "children": [
        {"component": "col", "props": {"span": 6, "gap": "{space.d3}"}, "children": [{"component": "bodyl", "text": t("p1.lede")}, {"component": "g2", "children": [feat(k) for k in ("f1", "f2")]}]},
        {"component": "showcase", "props": {"span": 6}, "children": [{"component": "product", "props": {"src": "assets/unit.jpg", "alt": t("alt.unit")}}]}]},
        {"component": "g4", "children": [card(k) for k in ("c1", "c2", "c3", "c4")]}])

    def side(n, art, alt, keys, grid):
        right = ({"component": "art", "props": {"span": 6, "src": art, "alt": t(alt)}} if art.endswith(".svg")
                 else {"component": "showcase_light", "props": {"span": 6}, "children": [{"component": "vessel", "props": {"src": art, "alt": t(alt)}}]})
        return page(n, f"p{n}", [{"component": "g12", "props": {"align": "center"}, "children": [
            {"component": "bodyl", "text": t(f"p{n}.lede"), "props": {"span": 6}}, right]},
            {"component": grid, "children": [card(k) for k in keys]}])
    p2 = side(2, "assets/usv.jpg", "alt.vessel", ("u1", "u2", "u3", "u4"), "g4")
    p3 = side(3, "assets/retrofit.svg", "alt.retro", ("l1", "l2", "l3"), "g3")
    put(os.path.join(EX, "screens", "overview.yaml"), {"title": "{{t.meta.title}}", "pages": 3, "body": [{"component": "book", "children": [p1, p2, p3]}]})


if __name__ == "__main__":
    build()
