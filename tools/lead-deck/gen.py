#!/usr/bin/env python3
"""Render a Korsar pitch deck for one lead.

python3 tools/lead-deck/gen.py lead.json out_dir [--pdf]
lead.json: {org, trigger: {title}, deck: {slides: [{title, points}]}} as stored by Bearing.
"""
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
PITCH = os.path.join(ROOT, "examples", "korsar-pitch")


def js(o):
    return json.dumps(o, indent=2, ensure_ascii=False) + "\n"


def put(path, o):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(js(o))


def rail(n, hero):
    color = {"props": {"color": "{color.hero_mute}"}} if hero else {}
    mark = "assets/mark-hero.svg" if hero else "assets/mark.svg"
    return {"component": "rail_hero" if hero else "rail", "children": [
        {"component": "brand", "children": [{"component": "mark", "props": {"src": mark, "alt": "{{t.alt.mark}}"}},
                                             {"component": "label", "text": "{{t.rail.brand}}", **color}]},
        {"component": "label", "text": "{{t.rail.n%d}}" % n, **color}]}


def cover(lead):
    return {"component": "slide_hero", "children": [{"component": "main", "props": {"gap": "{space.d4}"}, "children": [
        {"component": "kicker_hero", "text": "{{t.s0.kicker}}"},
        {"component": "headline_hero", "text": "{{t.s0.head}}"},
        {"component": "lede_hero", "text": "{{t.s0.lede}}"}]}, rail(0, True)]}


def content(i, slide):
    tiles = [{"component": "tile", "children": [{"component": "num", "text": "%02d" % (j + 1), "variant": "sm"}, {"component": "bodyl", "text": "{{t.s%d.p%d}}" % (i, j)}]} for j in range(len(slide["points"]))]
    grid = {"component": "g3" if len(tiles) == 3 else "g2", "children": tiles} if tiles else None
    return {"component": "slide", "children": [{"component": "main", "props": {"gap": "{space.d4}"}, "children": [
        {"component": "accent"}, {"component": "kicker", "text": "{{t.s%d.kicker}}" % i},
        {"component": "headline", "text": "{{t.s%d.head}}" % i}, *([grid] if grid else [])]}, rail(i, False)]}


def closing(i, slide):
    return {"component": "slide_hero", "children": [{"component": "main", "props": {"gap": "{space.d4}"}, "children": [
        {"component": "kicker_hero", "text": "{{t.s%d.kicker}}" % i},
        {"component": "headline_hero2", "text": "{{t.s%d.head}}" % i},
        *[{"component": "lede_hero", "text": "{{t.s%d.p%d}}" % (i, j)} for j in range(len(slide["points"]))]]}, rail(i, True)]}


def build(lead, out):
    slides = lead["deck"]["slides"]
    n = len(slides)
    org = lead["org"]
    for sub in ("assets",):
        os.makedirs(os.path.join(out, sub), exist_ok=True)
    for f in ("mark.svg", "mark-hero.svg"):
        shutil.copy(os.path.join(PITCH, "assets", f), os.path.join(out, "assets", f))
    for theme in ("light", "dark"):
        put(os.path.join(out, "tokens", theme + ".tokens.json"), {})
    put(os.path.join(out, "spec.yaml"), {"name": "korsar-lead-deck", "extends": ["korsar-brand"], "themes": ["light", "dark"], "page": "deck", "components": [], "screens": ["deck"]})
    strings = {"meta": {"title": "Korsar for " + org, "locale": "en"}, "alt": {"mark": "Korsar mark"}, "rail": {"brand": "Korsar"},
               "s0": {"kicker": "Prepared for " + org, "head": lead["deck"].get("cover") or slides[0]["title"],
                      "lede": (lead.get("trigger") or {}).get("title", "")}}
    pages = [cover(lead)]
    for k, s in enumerate(slides[1:], 1):
        last = k == n - 1
        strings["s%d" % k] = {"kicker": "%02d / %02d" % (k + 1, n), "head": s["title"], **{"p%d" % j: p for j, p in enumerate(s.get("points", []))}}
        pages.append((closing if last else content)(k, s))
    for k in range(n):
        strings["rail"]["n%d" % k] = "%s · %d / %d" % (org, k + 1, n)
    put(os.path.join(out, "strings", "en.yaml"), strings)
    put(os.path.join(out, "screens", "deck.yaml"), {"title": "{{t.meta.title}}", "pages": n, "body": [{"component": "book", "children": pages}]})
    return n


if __name__ == "__main__":
    lead, out = json.load(open(sys.argv[1])), sys.argv[2]
    build(lead, out)
    if "--pdf" in sys.argv:
        env = {**os.environ, "RENDERWRIGHT_DESIGN_SYSTEMS": os.path.join(ROOT, "design-systems")}
        subprocess.run([os.path.join(ROOT, "target", "release", "renderwright"), "pdf", out, "deck", "--breakpoint", "slide", "-o", os.path.join(out, "deck.pdf")], check=True, env=env)
