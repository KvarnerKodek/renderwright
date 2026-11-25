#!/usr/bin/env python3
"""Generate examples/korsar-brand: the Korsar brand guidelines as a 16:9 deck.

python3 tools/brand/gen.py
"""
import json
import os
import shutil

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
EX = os.path.join(ROOT, "examples", "korsar-brand")
DS = os.path.join(ROOT, "design-systems", "korsar-brand")
PALETTE = {"light": {"night": "#040b18", "navy": "#0a1c36", "sea": "#0f4a63", "stage": "#131b26", "stage_light": "#e9f1f8", "metal": "#8aa5bd", "ink_deck": "#080d15", "panel_dark": "#121a25", "glass": "#18212d", "glass_line": "#273241", "grey": "#a1adbd", "dim": "#6b778a", "mint": "#8fe3c6", "sky": "#abc8e6", "mist": "#f2f7f9", "slate": "#9fb4bf", "signal": "#1fa58a", "deep": "#080d15", "teal": "#0f4a63", "tealtext": "#0f4a63", "hero_teal": "#8fe3c6", "hero_amber": "#8fe3c6", "on_hero": "#f5f5f7", "hero_mute": "#a1adbd"}}
PALETTE["dark"] = PALETTE["light"]
PITCH = os.path.join(ROOT, "examples", "korsar-pitch", "assets")


def put(path, o):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(json.dumps(o, indent=2, ensure_ascii=False) + "\n")


def svg(name, body, w=48, h=48):
    os.makedirs(os.path.join(EX, "assets"), exist_ok=True)
    open(os.path.join(EX, "assets", name), "w").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img">{body}</svg>\n')


def mark(arc, dot):
    return (f'<g fill="none" stroke="var(--rw-color\\.{arc})" stroke-linecap="round"><circle cx="24" cy="24" r="19" stroke-width="3"/>'
            f'<path d="M5 24 C10 17,14 17,19 24 S28 31,33 24 S38 19,43 24" stroke-width="2.6"/></g>'
            f'<circle cx="37.4" cy="10.6" r="4.2" fill="var(--rw-color\\.{dot})"/>')


def lockup(arc, dot, ink):
    return (f'<g transform="translate(0 6) scale(.9)">{mark(arc, dot)}</g>'
            f'<text x="52" y="38" font-family="Space Grotesk" font-weight="600" font-size="38" letter-spacing="-1.2" fill="var(--rw-color\\.{ink})">korsar</text>')


def sw(name, bg, fg, label, hexv):
    return {"component": "sw_" + name, "children": [
        {"component": "label", "text": label, "props": {"color": "{color.%s}" % fg}},
        {"component": "small", "text": hexv, "props": {"color": "{color.%s}" % fg}}]}


def slide(kicker, head, kids, n, hero=False):
    h = "_hero" if hero else ""
    col = {"props": {"color": "{color.hero_mute}"}} if hero else {}
    mk = "assets/mark-hero.svg" if hero else "assets/mark.svg"
    return {"component": "slide" + h, "children": [
        {"component": "main", "props": {"gap": "{space.d4}"}, "children": [{"component": "kicker" + h, "text": kicker}, {"component": "headline" + ("_hero" if hero else ""), "text": head}, *kids]},
        {"component": "rail" + h, "children": [
            {"component": "brand", "children": [{"component": "mark", "props": {"src": mk, "alt": "{{t.alt.mark}}"}}, {"component": "label", "text": "{{t.brand}}", **col}]},
            {"component": "label", "text": "{{t.guide}} · %d / 5" % n, **col}]}]}


def design_system():
    shutil.rmtree(DS, ignore_errors=True)
    put(os.path.join(DS, "components", "glass.yaml"), {"primitive": "card", "props": {"padding": "{space.d4}", "gap": "{space.d2}", "background": "{color.glass}", "border": "{border.d_line}", "radius": "{radius.tile}"}})
    for theme, colors in PALETTE.items():
        put(os.path.join(DS, "tokens", theme + ".tokens.json"), {"color": {"$type": "color", **{k: {"$value": v} for k, v in colors.items()}}, "size": {"$type": "dimension", "vessel": {"$value": {"value": 250, "unit": "px"}}}})
    put(os.path.join(DS, "spec.yaml"), {"name": "korsar-brand", "extends": ["korsar-deck"], "themes": ["light", "dark"], "page": "deck", "components": ["glass"], "screens": []})


def build():
    design_system()
    shutil.rmtree(EX, ignore_errors=True)
    svg("mark.svg", mark("tealtext", "signal"))
    svg("mark-hero.svg", mark("on_hero", "hero_amber"))
    svg("lockup-light.svg", lockup("tealtext", "signal", "ink"), 190, 48)
    svg("lockup-dark.svg", lockup("on_hero", "hero_amber", "on_hero"), 190, 48)
    svg("mark-light.svg", mark("tealtext", "signal"))
    svg("mark-dark.svg", mark("on_hero", "hero_amber"))
    for theme in ("light", "dark"):
        put(os.path.join(EX, "tokens", theme + ".tokens.json"), {})
    swatches = {"deep": "night", "teal": "navy", "amber": "sea", "ink": "mint", "panel": "mist"}
    for name, bg in swatches.items():
        put(os.path.join(EX, "components", "sw_%s.yaml" % name), {"primitive": "stack", "props": {"background": "{color.%s}" % bg, "padding": "{space.d5}", "radius": "{radius.tile}", "border": "{border.d_line}", "justify": "between", "gap": "{space.d7}"}})
    put(os.path.join(EX, "components", "stage_light.yaml"), {"primitive": "card", "props": {"padding": "{space.d6}", "background": "{color.panel}", "border": "{border.d_line}", "radius": "{radius.tile}", "align": "center", "justify": "center"}})
    put(os.path.join(EX, "components", "stage_night.yaml"), {"primitive": "card", "props": {"padding": "{space.d6}", "background": "{color.navy}", "radius": "{radius.tile}", "align": "center", "justify": "center"}})
    names = list(swatches)
    put(os.path.join(EX, "spec.yaml"), {"name": "korsar-brand", "extends": ["korsar-brand"], "themes": ["light", "dark"], "page": "deck",
                                        "overrides": {"components": []}, "components": ["sw_" + n for n in names] + ["stage_light", "stage_night"], "screens": ["brand"]})
    t = {"alt": {"mark": "Korsar mark", "l1": "Korsar lockup on light", "l2": "Korsar lockup on dark"}, "brand": "Korsar", "guide": "Brand guidelines",
         "s1": {"kicker": "Brand guidelines, November 2026", "head": "Autonomy\nat sea.", "lede": "What if a boat could stand its own watch? The brand should look like the answer: calm, exact and easy to read at a glance."},
         "s2": {"kicker": "01 / The mark", "head": "A rising signal over the water", "a": "Two arcs and a point: the radar return that finds a target. Use the lockup first, the mark alone only where the name already appears.", "b": "Keep clear space of one arc height on every side. Never rotate, outline, stretch or add effects."},
         "s3": {"kicker": "02 / Colour", "head": "Deep water, pale sky, one point of mint", "r1": "Night", "r2": "Navy", "r3": "Sea", "r4": "Mint", "r5": "Mist", "h1": "#040B18", "h2": "#0A1C36", "h3": "#0F4A63", "h4": "#8FE3C6", "h5": "#F2F7F9", "note": "Night, Navy and Sea blend into the water gradient of korsar.ai. Mist is the paper. Sky blue marks what matters. Mint appears once per view, as the point that is being tracked."},
         "s4": {"kicker": "03 / Type", "head": "Three typefaces, each with one job", "a": "Space Grotesk", "ad": "Headlines and the wordmark. Tight and confident.", "b": "Inter", "bd": "Everything people read. Plain and neutral.", "c": "JetBrains Mono", "cd": "Numbers, labels and units. Exact."},
         "s5": {"kicker": "04 / Voice and use", "head": "Say less. Show the number.", "a": "Short sentences, concrete numbers, no superlatives.", "b": "Mist pages for documents, Night and Navy for covers, film and the closing slide.", "c": "Contact is hello@korsar.ai. Never put sky blue on mint, or mint on sky blue. Never place the mark on a busy photo."}}
    put(os.path.join(EX, "strings", "en.yaml"), {"meta": {"title": "Korsar brand guidelines", "locale": "en"}, **t})

    def tile(*kids, span=None):
        return {"component": "tile", **({"props": {"span": span}} if span else {}), "children": list(kids)}

    def fig(src, alt):
        return {"component": "fig", "props": {"src": src, "alt": alt}}
    b = lambda k: {"component": "body", "text": "{{t.%s}}" % k}
    s2 = slide("{{t.s2.kicker}}", "{{t.s2.head}}", [{"component": "g2", "children": [{"component": "stage_light", "children": [fig("assets/lockup-light.svg", "{{t.alt.l1}}")]}, {"component": "stage_night", "children": [fig("assets/lockup-dark.svg", "{{t.alt.l2}}")]}]}, {"component": "g2", "children": [b("s2.a"), b("s2.b")]}], 2)
    s3 = slide("{{t.s3.kicker}}", "{{t.s3.head}}", [{"component": "g12", "children": [{"component": "g12", "props": {"span": 12}, "children": [
        {**sw("deep", "night", "on_hero", "{{t.s3.r1}}", "{{t.s3.h1}}"), "props": {"span": 3}}, {**sw("teal", "navy", "on_hero", "{{t.s3.r2}}", "{{t.s3.h2}}"), "props": {"span": 3}},
        {**sw("amber", "sea", "on_hero", "{{t.s3.r3}}", "{{t.s3.h3}}"), "props": {"span": 2}}, {**sw("ink", "mint", "night", "{{t.s3.r4}}", "{{t.s3.h4}}"), "props": {"span": 2}}, {**sw("panel", "mist", "night", "{{t.s3.r5}}", "{{t.s3.h5}}"), "props": {"span": 2}}]}]}, b("s3.note")], 3)
    s4 = slide("{{t.s4.kicker}}", "{{t.s4.head}}", [{"component": "g3", "children": [tile({"component": "h2", "text": "{{t.s4.a}}"}, b("s4.ad")), tile({"component": "body", "text": "{{t.s4.b}}", "variant": "strong"}, b("s4.bd")), tile({"component": "label", "text": "{{t.s4.c}}"}, b("s4.cd"))]}], 4)
    s5 = slide("{{t.s5.kicker}}", "{{t.s5.head}}", [{"component": "g3", "children": [tile(b("s5.a")), tile(b("s5.b")), tile(b("s5.c"))]}], 5)
    s1 = {"component": "slide_hero", "children": [{"component": "main", "props": {"gap": "{space.d4}"}, "children": [
        {"component": "mark", "props": {"src": "assets/mark-hero.svg", "alt": "{{t.alt.mark}}", "width": "{size.mark}"}}, {"component": "kicker_hero", "text": "{{t.s1.kicker}}"}, {"component": "headline_hero", "text": "{{t.s1.head}}"}, {"component": "lede_hero", "text": "{{t.s1.lede}}"}]},
        {"component": "rail_hero", "children": [{"component": "brand", "children": [{"component": "mark", "props": {"src": "assets/mark-hero.svg", "alt": "{{t.alt.mark}}"}}, {"component": "label", "text": "{{t.brand}}", "props": {"color": "{color.hero_mute}"}}]}, {"component": "label", "text": "{{t.guide}} · 1 / 5", "props": {"color": "{color.hero_mute}"}}]}]}
    put(os.path.join(EX, "screens", "brand.yaml"), {"title": "{{t.meta.title}}", "pages": 5, "body": [{"component": "book", "children": [s1, s2, s3, s4, s5]}]})


if __name__ == "__main__":
    build()
