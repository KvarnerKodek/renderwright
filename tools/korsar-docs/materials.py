import re

from lib import *
import drawings as D
import pages as P
import alu as A
import hullgrp as G
import content as C

TILE_VALUES = {
    "grp": [("off", "2"), ("len", "{{hull.dim.loa | fixed:1}}"), ("beam", "{{hull.dim.beam | fixed:0}}"), ("depth", "{{hull.dim.depth | fixed:0}}"),
            ("max", "{{hull.mass.limit | fixed:1}}"), ("pred", "{{hull.mass.pred | fixed:1}}")],
    "alu": [("off", "2"), ("len", "{{hull.dim.loa | fixed:1}}"), ("beam", "{{hull.dim.beam | fixed:0}}"), ("depth", "{{hull.dim.depth | fixed:0}}"),
            ("max", "{{hull.mass.limit | fixed:1}}"), ("pred", "{{hull.mass.pred | fixed:1}}")],
}

GROUPS = [("BOT", "bot", "Bottom plates, 2 mm", "Ploče dna, 2 mm"), ("BIL", "bil", "Bilge plates, 2 mm", "Ploče pregiba, 2 mm"),
          ("SID", "sid", "Side plates, 2 mm", "Bočne ploče, 2 mm"), ("DEC", "dec", "Deck plates, 1.5 mm", "Ploče palube, 1,5 mm"),
          ("F", "fr", "Ring frames F1 to F4, 2 mm", "Prstenasta rebra R1 do R4, 2 mm"), ("TRN", "trn", "Transom, 4 mm", "Krmeno zrcalo, 4 mm"),
          ("KBR", "kbr", "Keel bar, 4 mm", "Letva kobilice, 4 mm"), ("STM", "stm", "Stem bar, 6 mm", "Pramčana letva, 6 mm"),
          ("TPD", "tpd", "Tube pad doublers, 4 mm", "Podložne ploče cijevi, 4 mm"), ("SPD", "spd", "Strut pad doubler, 6 mm", "Podložna ploča nosača, 6 mm"),
          ("HF", "hfr", "Hatch frame doublers (2), 4 mm", "Podložni okviri otvora (2), 4 mm"), ("RNG", "rng", "Bore ring, 4 mm", "Prsten provrta, 4 mm"),
          ("SP", "sp", "Sonar box, 4 mm", "Kutija sonara, 4 mm")]


TIMELINE = {
    "grp": ("Build timeline and price (estimate, not a quote): both hulls about EUR 14~000 to 26~000, 5 to 7 weeks",
            "Vremenski plan i cijena (procjena, nije ponuda): oba trupa oko 14~000 do 26~000 EUR, 5 do 7 tjedana"),
    "alu": ("Build timeline and price (estimate, not a quote): both hulls about EUR 12~000 to 21~000, 2.5 to 3.5 weeks, 4 if the yard is busy",
            "Vremenski plan i cijena (procjena, nije ponuda): oba trupa oko 12~000 do 21~000 EUR, 2,5 do 3,5 tjedna, 4 ako je brodogradilište zauzeto"),
}


def group_of(part):
    for key, name, *_ in GROUPS:
        if key == "F" and part in ("F1", "F2", "F3", "F4"):
            return name
        if key == "SP" and part in ("SPT", "SPL", "SPS"):
            return name
        if key not in ("F", "SP") and part.startswith(key):
            return name
    return None


def alu_masses(hull):
    out = {}
    qty = {}
    for r in A.rows("bom.csv"):
        if hull not in r["hulls"]:
            continue
        g = group_of(r["part"])
        n = int(r["qty_per_hull"])
        out[g] = out.get(g, 0) + float(r["mass_kg_each"]) * n
        qty[g] = qty.get(g, 0) + n
    return out, qty


def fixture(mat, geo):
    if mat == "alu":
        dev = json.load(open(A.ALU / "development.json"))
        m, q = alu_masses("stbd")
        m["bb"] = m["bot"] + m["bil"]
        m["bars"] = m["trn"] + m["kbr"] + m["stm"]
        m["dbl"] = m["tpd"] + m["spd"] + m["hfr"] + m["rng"] + m["sp"]
        return dict(mass=dict(m, pred=dev["mass_kg_per_hull_net_parts"]["stbd"], stbd=dev["mass_kg_per_hull_net_parts"]["stbd"],
                              port=dev["mass_kg_per_hull_net_parts"]["port"], limit=19.5), qty=q)
    d = G.data()
    q = d["quantities"]["one_hull"]
    o = d["quantities"]["order_with_15pct_waste"]
    pr = d["quantities"]["pair"]
    pred = q["predicted_hull_mass_kg_incl_fairing_and_paint"]
    return dict(mass=dict(pred=pred, limit=11.8, over=11.8 - pred, core=q["core_kg"], glass=q["glass_kg"], resin=q["resin_kg"],
                          finish=q["fairing_and_finish_kg_estimate"], lam=q["laminate_mass_kg_before_fairing"], lean=q["lean_infusion_case_hull_mass_kg"]),
                q=dict(q, glass_m2=q["glass_kg"] / 0.3), o=o, pair=pr,
                lam=[dict(area=r[1], plies=r[2], kg=r[3]) for r in d["laminate_rows"]],
                strips=[{k: (float(v) if k not in ("strip", "x_range_mm") else v) for k, v in r.items()} for r in G.rows("core_strips_cutlist.csv")],
                frames=d["frames"])


def lam_rows(mat):
    if mat == "grp":
        return [
            (("Shell, bottom, sides, deck", "Oplata, dno, bokovi, paluba"),
             ("Sandwich. Outer skin 2 plies 300 g/m² E-glass 0/90. Core 4 mm closed-cell PVC foam 60 kg/m³. Inner skin 1 ply 300 g/m² E-glass 0/90. Epoxy, vacuum infusion or bagging, post-cure to the resin maker.",
              "Sendvič laminat. Vanjska koža 2 sloja E-staklene tkanine 300 g/m² 0/90. Jezgra PVC pjena zatvorenih ćelija 4 mm, 60 kg/m³. Unutarnja koža 1 sloj E-staklene tkanine 300 g/m² 0/90. Epoksidna smola, vakuumska infuzija ili vakuumsko vrećanje, naknadno očvršćivanje prema proizvođaču smole.")),
            (("Keel and deck edge", "Kobilica i rub palube"),
             ("+1 ply 300 g/m² tape, 80 wide, inside along the keel. +2 plies 300 g/m² tape, 50 wide, inside along both deck edges.",
              "+1 sloj trake 300 g/m², širina 80, s unutarnje strane duž kobilice. +2 sloja trake 300 g/m², širina 50, s unutarnje strane duž oba ruba palube.")),
            (("Ring frames F1 to F4", "Prstenasta rebra R1 do R4"),
             ("x 100, 1~340, 1~790, 2~400. Open rings 25 deep, 4 mm PVC core, 1 ply 300 g/m² each side, taped to the shell with 2 plies, 50 wide. They clear the hatch frames (x 155 to 1~140), the tube pads, the strut pad and the sonar pad. There is no frame between F1 and F2: the hatch frames stiffen the deck. Builder may move them.",
              "x 100, 1~340, 1~790, 2~400. Otvoreni prstenovi dubine 25, PVC jezgra 4 mm, 1 sloj 300 g/m² sa svake strane, vezani na oplatu s 2 sloja širine 50. Ne diraju okvire otvora (x 155 do 1~140), podloge cijevi, podlogu nosača i podlogu sonara. Između R1 i R2 nema rebra: okviri otvora ukrućuju palubu. Graditelj ih smije pomaknuti.")),
            (("Solid pads, no core", "Puni dijelovi, bez jezgre"),
             ("Tube pads 150 × 210, 6 plies. Strut pad 200 × 100, 8 plies. Hatch frame 25 wide round each opening, 6 plies. Gland hole ring 20 wide, 6 plies. Bore ring 20 wide, 6 plies. Transom 6 plies solid (Korsar assumption). 300 g/m² E-glass 0/90, staggered.",
              "Podloge cijevi 150 × 210, 6 slojeva. Podloga nosača 200 × 100, 8 slojeva. Okvir otvora širine 25 oko svakog otvora, 6 slojeva. Prsten provodnice širine 20, 6 slojeva. Prsten provrta širine 20, 6 slojeva. Krmeno zrcalo 6 slojeva puno (pretpostavka Korsara). E-staklo 300 g/m² 0/90, pomaknuti spojevi.")),
            (("Finish", "Završna obrada"),
             ("Epoxy fairing, epoxy primer, white 2-pack PU. Fair to 1 mm under a 500 mm batten. Inside sealed, no loose fibre. Keep the fairing thin: the 11.8 kg limit leaves little margin.",
              "Epoksidno gletanje, epoksidni temeljni premaz, bijeli dvokomponentni PU. Gletati do 1 mm ispod letve od 500 mm. Unutrašnjost zatvorena, bez slobodnih vlakana. Gletanje neka bude tanko: granica od 11,8 kg ostavlja malu rezervu.")),
        ]
    return [
        (("Material", "Materijal"),
         ("Marine plate 5083-H111 (H321 acceptable) for plates, frames and bars. Filler 5183 or 5356. Pulse MIG or TIG. Masses are net plate at 2~660 kg/m³, without weld metal.",
          "Brodski lim 5083-H111 (H321 prihvatljiv) za ploče, rebra i letve. Dodatni materijal 5183 ili 5356. Pulsni MIG ili TIG. Mase su neto lim pri 2~660 kg/m³, bez zavara.")),
        (("Shell", "Oplata"),
         ("Hard-chine hull as the model: bottom, bilge and side plates 2 mm, deck plates 1.5 mm with the ridge on the centreline, each in three x segments (0 to 1~340, 1~340 to 2~150, 2~150 to 2~995.5). Every plate is a developed flat pattern, misfit at most 0.91 mm. Continuous watertight seams.",
          "Trup s dva brida (chine) kao u modelu: ploče dna, pregiba i boka 2 mm, ploče palube 1,5 mm s grebenom u osi, svaka u tri segmenta po x (0 do 1~340, 1~340 do 2~150, 2~150 do 2~995,5). Svaka ploča je razvijeni ravni krojni oblik, odstupanje najviše 0,91 mm. Neprekinuti vodonepropusni šavovi.")),
        (("Keel, transom, stem", "Kobilica, krmeno zrcalo, statva"),
         ("Keel bar 30 × 4, x 200 to 1~380, welded both sides on the keel seam. Transom 4 mm at x 0. Stem bar 25 × 6 × 140 at the bow.",
          "Letva kobilice 30 × 4, x 200 do 1~380, zavarena s obje strane na šavu kobilice. Krmeno zrcalo 4 mm na x 0. Pramčana letva 25 × 6 × 140 na pramcu.")),
        (("Ring frames F1 to F4", "Prstenasta rebra R1 do R4"),
         ("x 100, 1~340, 1~790, 2~400. Open rings 2 mm plate, 25 wide, offset 2 inside the shell, weld 40 on 120 pitch. They clear the hatch doublers (x 155 to 1~140), the tube doublers, the strut doubler (x 430 to 630) and the sonar pad. There is no frame between F1 and F2: the hatch doublers and the keel bar stiffen the deck. Builder may move them.",
          "x 100, 1~340, 1~790, 2~400. Otvoreni prstenovi od lima 2 mm, širina 25, pomaknuti 2 unutar oplate, zavar 40 na razmaku 120. Ne diraju podložne ploče otvora (x 155 do 1~140), podložne ploče cijevi, podložnu ploču nosača (x 430 do 630) i podlogu sonara. Između R1 i R2 nema rebra: podložne ploče otvora i letva kobilice ukrućuju palubu. Graditelj ih smije pomaknuti.")),
        (("Doublers and rings", "Podložne ploče i prstenovi"),
         ("Inside, 4 mm unless stated: tube pads 150 × 210, strut pad 200 × 100 × 6, hatch frames 400 × 222 and 580 × 222, bore rings 4, sonar box 260 × 150 × 22. Tapped holes are blind: none goes through the shell.",
          "S unutarnje strane, 4 mm ako nije drukčije navedeno: podloge cijevi 150 × 210, podloga nosača 200 × 100 × 6, okviri otvora 400 × 222 i 580 × 222, prsteni provrta 4, kutija sonara 260 × 150 × 22. Navojni provrti su slijepi: nijedan ne prolazi kroz oplatu.")),
        (("Finish", "Završna obrada"),
         ("Degrease, epoxy barrier primer, white 2-pack PU. No copper antifouling. Isolate stainless and bronze fixings with sleeves and washers. One zinc anode on the keel bar. Distortion 3 mm or less under a 500 mm batten.",
          "Odmastiti, epoksidni barijerni temeljni premaz, bijeli dvokomponentni PU. Bez bakrenog antivegetativnog premaza. Izolirati inox i brončane spojnice čahurama i podloškama. Jedna cinkova anoda na letvi kobilice. Deformacija do 3 mm ispod letve od 500 mm.")),
    ]


def fit_rows(mat):
    F = C.FIT_COMMON
    g = mat == "grp"
    hatch = (("Opening 370 × 192, R10 corners assumed. Flange 400 × 222, landing 15 wide, flat to 0.5. M5 threaded inserts at 60 pitch or closer in the frame. Lid and gasket by Korsar.",
              "Otvor 370 × 192, kutovi R10 (pretpostavka). Prirubnica 400 × 222, naležna površina 15, ravnina do 0,5. M5 navojni umetci na razmaku 60 ili manje u okviru. Poklopac i brtvu isporučuje Korsar.") if g else
             ("Opening 370 × 192, R10 corners. Hatch frame doubler 400 × 222 × 4 inside the deck, 22 M5 blind tapped holes on the landing mid-line at about 60 pitch. Landing 15 wide, flat to 0.5. Lid and gasket by Korsar.",
              "Otvor 370 × 192, kutovi R10. Podložni okvir otvora 400 × 222 × 4 s unutarnje strane palube, 22 M5 slijepa navojna provrta na sredini naleganja na razmaku oko 60. Naleganje 15, ravnina do 0,5. Poklopac i brtvu isporučuje Korsar."))
    hatch2 = (("Opening 550 × 192, R10 corners assumed, flange 580 × 222, landing 15 wide, flat to 0.5. M5 threaded inserts at 60 pitch or closer in the frame. Lid and gasket by Korsar. Houses the electronics: the layout is a proposal.",
               "Otvor 550 × 192, kutovi R10 (pretpostavka), prirubnica 580 × 222, naležna površina 15, ravnina do 0,5. M5 navojni umetci na razmaku 60 ili manje u okviru. Poklopac i brtvu isporučuje Korsar. Sadrži elektroniku: raspored je prijedlog.") if g else
              ("Opening 550 × 192, R10 corners. Hatch frame doubler 580 × 222 × 4 inside the deck, 28 M5 blind tapped holes on the landing mid-line at about 60 pitch. Landing 15 wide, flat to 0.5. Lid and gasket by Korsar. Houses the electronics: the layout is a proposal.",
               "Otvor 550 × 192, kutovi R10. Podložni okvir otvora 580 × 222 × 4 s unutarnje strane palube, 28 M5 slijepih navojnih provrta na sredini naleganja na razmaku oko 60. Naleganje 15, ravnina do 0,5. Poklopac i brtvu isporučuje Korsar. Sadrži elektroniku: raspored je prijedlog."))
    gland = (("Ø32 hole through the deck behind the aft tube end, one per hull, ring 20 wide solid laminate. Gland by Korsar. The cable route is a proposal.",
              "Provrt Ø32 kroz palubu iza kraja krmene cijevi, jedan po trupu, prsten od punog laminata širine 20. Provodnicu isporučuje Korsar. Trasa kabela je prijedlog.") if g else
             ("Ø32 hole in the deck plate behind the aft tube end, one per hull, edge deburred. Gland by Korsar. The cable route is a proposal.",
              "Provrt Ø32 u ploči palube iza kraja krmene cijevi, jedan po trupu, rub skinut od srha. Provodnicu isporučuje Korsar. Trasa kabela je prijedlog."))
    strut = (("Slot 100 × 50 in the keel, pad 200 × 100, 8 plies. Design load 200 N fore and aft, apply a factor of 3. Bond at least 25 wide all round.",
              "Utor 100 × 50 u kobilici, podloga 200 × 100, 8 slojeva. Projektno opterećenje 200 N naprijed i nazad, faktor 3. Ljepljenje najmanje 25 široko uokolo.") if g else
             ("Slot 100 × 50 in the keel, doubler 200 × 100 × 6 inside at x 430 to 630, M6 blind tapped holes, none through the shell. Design load 200 N fore and aft, apply a factor of 3.",
              "Utor 100 × 50 u kobilici, podložna ploča 200 × 100 × 6 iznutra na x 430 do 630, M6 slijepi navojni provrti, nijedan kroz oplatu. Projektno opterećenje 200 N naprijed i nazad, faktor 3."))
    tubes = (("Tube Ø60 rests on the deck, axis z 374.5. Pad 150 × 210, 6 plies. Seat block 80 × 70 from z 335. End-cap fixings per the model.",
              "Cijev Ø60 leži na palubi, os z 374,5. Podloga 150 × 210, 6 slojeva. Naslon 80 × 70 od z 335. Pričvršćenje čepova prema modelu.") if g else
             ("Tube Ø60 rests on the deck, axis z 374.5. Doubler 150 × 210 × 4 inside the deck, M6 blind tapped holes, none through the deck. Seat block 80 × 70 from z 335.",
              "Cijev Ø60 leži na palubi, os z 374,5. Podložna ploča 150 × 210 × 4 s unutarnje strane palube, M6 slijepi navojni provrti, nijedan kroz palubu. Naslon 80 × 70 od z 335."))
    sonar = (("Ø76 bore, pad 260 × 150 × 22 per the model, solid laminate round the bore, ring 20 wide. Seal the cut core edge with epoxy.",
              "Provrt Ø76, podloga 260 × 150 × 22 prema modelu, puni laminat oko provrta, prsten širine 20. Zabrtviti rez jezgre epoksidom.") if g else
             ("Ø76 bore on the keel seam, ring 116 × 116 × 4, box pad 260 × 150 × 22 of 4 mm plate. Weld the seam, then ream the bore.",
              "Provrt Ø76 na šavu kobilice, prsten 116 × 116 × 4, kutija 260 × 150 × 22 od lima 4 mm. Zavariti šav, zatim razvrtati provrt."))
    cam = (("Ø48 bore (camera body Ø44), pad 120 × 100 × 16 per the model, flush with the keel, edge sealed.",
            "Provrt Ø48 (tijelo kamere Ø44), podloga 120 × 100 × 16 prema modelu, u ravnini s kobilicom, rub zabrtvljen.") if g else
           ("Ø48 bore (camera body Ø44) on the keel seam, ring 88 × 88 × 4. Weld the seam, then ream the bore. No pad in this baseline.",
            "Provrt Ø48 (tijelo kamere Ø44) na šavu kobilice, prsten 88 × 88 × 4. Zavariti šav, zatim razvrtati provrt. Bez podloge u ovoj osnovnoj izvedbi."))
    return [F[k] + v for k, v in zip(("hatch", "hatch2", "strut", "tubes", "sonar", "cam", "gland"), (hatch, hatch2, strut, tubes, sonar, cam, gland))]


def mass_rows(mat):
    if mat == "grp":
        return [("core", "PVC core 4 mm", "PVC jezgra 4 mm", "{{hull.mass.core | fixed:2}}"),
                ("glass", "E-glass 300 g/m²", "E-staklo 300 g/m²", "{{hull.mass.glass | fixed:2}}"),
                ("resin", "Epoxy resin", "Epoksidna smola", "{{hull.mass.resin | fixed:2}}"),
                ("finish", "Fairing, primer, paint (estimate)", "Gletanje, temelj, boja (procjena)", "{{hull.mass.finish | fixed:2}}"),
                ("pred", "Predicted total", "Predviđena ukupna masa", "{{hull.mass.pred | fixed:2}}"),
                ("limit", "Limit per hull", "Granica po trupu", "{{hull.mass.limit | fixed:2}}"),
                ("over", "Margin below the limit", "Rezerva do granice", "{{hull.mass.over | fixed:2}}"),
                ("lean", "Lean infusion case (estimate)", "Štedljiv slučaj infuzije (procjena)", "{{hull.mass.lean | fixed:2}}")]
    rows = [("bb", "Bottom and bilge plates, 2 mm", "Ploče dna i pregiba, 2 mm", "{{hull.mass.bb | fixed:2}}"),
            ("sid", "Side plates, 2 mm", "Bočne ploče, 2 mm", "{{hull.mass.sid | fixed:2}}"),
            ("dec", "Deck plates, 1.5 mm", "Ploče palube, 1,5 mm", "{{hull.mass.dec | fixed:2}}"),
            ("fr", "Ring frames F1 to F4, 2 mm", "Prstenasta rebra R1 do R4, 2 mm", "{{hull.mass.fr | fixed:2}}"),
            ("bars", "Transom, keel bar, stem bar", "Krmeno zrcalo, letva kobilice, pramčana letva", "{{hull.mass.bars | fixed:2}}"),
            ("dbl", "Doublers, rings, sonar box", "Podložne ploče, prsteni, kutija sonara", "{{hull.mass.dbl | fixed:2}}"),
            ("pred", "Net plate, starboard hull", "Neto lim, desni trup", "{{hull.mass.stbd | fixed:2}}"),
            ("port", "Net plate, port hull", "Neto lim, lijevi trup", "{{hull.mass.port | fixed:2}}"),
            ("limit", "Limit, weld metal not included", "Granica, bez metala zavara", "{{hull.mass.limit | fixed:2}}")]
    return rows


def strip_rows(mat):
    if mat == "grp":
        return [("Plug, mould", "Model, kalup", 0, 3.5, "bar1"), ("Infusion", "Infuzija", 3.5, 5, "bar2"),
                ("Cure, frames", "Očvrš., rebra", 5, 6.3, "bar3"), ("Finish", "Obrada", 6.3, 7, "bar1")]
    return [("Order, cut", "Rezanje", 0, 0.7, "bar1"), ("Fit-up and weld", "Slaganje, zavarivanje", 0.7, 2.5, "bar2"),
            ("Test, doublers", "Ispit, ploče", 2.5, 3.1, "bar3"), ("Paint", "Boja", 3.1, 3.5, "bar1")]


def content(mat, geo):
    tiles = [(k, v, "", "") for k, v in TILE_VALUES[mat]]
    return dict(tiles=tiles, lam=lam_rows(mat),
                lam_title=(("Laminate schedule (GRP baseline)", "Plan laminata (osnovna GRP izvedba)") if mat == "grp" else
                           ("Construction schedule (welded aluminium baseline)", "Plan izrade (osnovna zavarena aluminijska izvedba)")),
                fit=fit_rows(mat),
                strip_alt=("Build timeline strip, estimate", "Traka vremenskog plana, procjena"),
                mass=mass_rows(mat), p3=lambda m: p3_nodes(m), timeline=TIMELINE[mat])


def drawings(mat, geo, loc, out):
    alt = {"en": "Build timeline, estimate", "hr": "Vremenski plan izrade, procjena"}[loc]
    (out / ("strip-%s-%s.svg" % (mat, loc))).write_text(D.gantt(strip_rows(mat), 7 if mat == "grp" else 4, loc, alt, True))
    if mat == "alu":
        sets = {"2.0": {"en": "2 mm sheet 1 of 2, 1250 × 2500, one hull", "hr": "Ploča 2 mm, 1. od 2, 1250 × 2500, jedan trup"}[loc],
                "1.5": {"en": "1.5 mm sheet, decks", "hr": "Ploča 1,5 mm, palube"}[loc]}
        (out / ("cut-alu-%s.svg" % loc)).write_text(A.cutting(loc, sets))
        (out / ("frames-alu-%s.svg" % loc)).write_text(A.frames_drawing(loc))
    else:
        (out / ("mould-grp-%s.svg" % loc)).write_text(G.mould(loc, geo))
        (out / ("core-grp-%s.svg" % loc)).write_text(G.core(loc))


def ident(text):
    return node("tcl", put("id." + re.sub(r"\W", "_", text), text, text), "mono")


def steps(prefix, items):
    return [node("check", put("%s.%d" % (prefix, i), en, hr)) for i, (en, hr) in enumerate(items)]


def checklist(mat):
    if mat == "grp":
        first = ("Mass 11.8 kg or less per hull as delivered. The model predicts 11.61 kg with fairing, primer and paint (lean case 9.71 kg): report the actual mass.",
                 "Masa 11,8 kg ili manje po trupu kako se isporučuje. Model predviđa 11,61 kg s gletanjem, temeljem i bojom (štedljiv slučaj 9,71 kg): javite stvarnu masu.")
        last = ("Mark port or starboard and a serial on the stern. Supply the laminate record: materials, batches, cure.",
                "Označite lijevi ili desni trup i serijski broj na krmi. Dostavite zapis o laminatu: materijali, šarže, očvršćivanje.")
    else:
        first = ("Mass 19.5 kg or less per hull as delivered. Net plate is 17.54 kg (starboard) and 17.01 kg (port) before weld metal: weigh and report.",
                 "Masa 19,5 kg ili manje po trupu kako se isporučuje. Neto lim je 17,54 kg (desni trup) i 17,01 kg (lijevi trup) bez metala zavara: izvažite i javite.")
        last = ("Mark port or starboard and a serial on the stern. Supply plate certificates and welder qualifications.",
                "Označite lijevi ili desni trup i serijski broj na krmi. Dostavite certifikate lima i kvalifikacije zavarivača.")
    mid = [
        ("Outer surface within ±2 mm of the model offsets (proposal). Hulls identical. Pad stations x 1~188 and 1~980 within ±2 mm.",
         "Vanjska ploha unutar ±2 mm od ordinata modela (prijedlog). Trupovi identični. Položaj podloga x 1~188 i 1~980 unutar ±2 mm."),
        ("Leak test 5 kPa for 10 minutes with both hatches fitted and the gland hole plugged, no loss. Battery bay clear of the 330 × 172 × 215 pack by 8 or more.",
         "Ispitivanje nepropusnosti 5 kPa tijekom 10 minuta s oba ugrađena poklopca i začepljenim provrtom provodnice, bez pada tlaka. Odjeljak baterije slobodan 8 ili više oko baterije 330 × 172 × 215."),
        ("Bore gauge Ø76 (starboard) and Ø48 (port) passes. Both hatch landings flat to 0.5." + (" No tapped hole shows daylight through the shell." if mat == "alu" else ""),
         "Mjerilo provrta Ø76 (desni trup) i Ø48 (lijevi trup) prolazi. Naleganje oba otvora ravno do 0,5." + (" Nijedan navojni provrt ne propušta svjetlo kroz oplatu." if mat == "alu" else "")),
    ]
    return [first] + mid + [last]


def block(key, en, hr, kids):
    return node("doc", children=[P.title(key, en, hr)] + kids)


def check_block(mat):
    return block("inspect", "Inspection checklist", "Kontrolna lista", [node("checks", children=steps("chk." + mat, checklist(mat)))])


def hdrs(*cols):
    return [P.ch(k, key, en, hr, *([v] if v else [])) for k, key, en, hr, v in cols]


def p3_nodes(mat):
    return alu_p3() if mat == "alu" else grp_p3()


def alu_p3():
    cut = block("cut", "Cutting plan, one hull, 5083 plate on standard 1~250 × 2~500 sheets. DXF of every sheet and part supplied",
                "Plan rezanja, jedan trup, lim 5083 na standardnim pločama 1~250 × 2~500. DXF svake ploče i dijela isporučuje se",
                [node("sheet", children=[P.fig("assets/drawings/cut-alu-{{t.meta.locale}}.svg", "cut", "Cutting plan, one hull, 5083 plate", "Plan rezanja, jedan trup, lim 5083")]),
                 tx("note", "p3.cut", "One hull on 1~250 × 2~500 sheets: one 1.5 mm sheet (17 % used), two 2 mm sheets (36 %, sheet 1 shown), one 4 mm sheet and one 6 mm sheet (or remnants). Two hulls need three 2 mm sheets. On 1~500 × 3~000, one hull fits one 2 mm sheet (51 %) and two hulls two. Part gap 6 mm.",
                   "Jedan trup na pločama 1~250 × 2~500: jedna ploča 1,5 mm (17 % iskorišteno), dvije ploče 2 mm (36 %, prikazana 1. ploča), jedna ploča 4 mm i jedna 6 mm (ili ostaci). Dva trupa trebaju tri ploče od 2 mm. Na 1~500 × 3~000 jedan trup staje na jednu ploču 2 mm (51 %), dva trupa na dvije. Razmak među dijelovima 6 mm.")])
    frames = block("frames", "Frames, doublers and rings with the holes drawn: red outline is a through hole, dashed is a blind tapped hole (not through)",
                   "Rebra, podložne ploče i prstenovi s ucrtanim provrtima: crveni obris je prolazni provrt, isprekidani je slijepi navojni provrt (nije prolazni)",
                   [node("sheet", children=[P.fig("assets/drawings/frames-alu-{{t.meta.locale}}.svg", "frames", "Ring frames, doublers and rings with holes", "Prstenasta rebra, podložne ploče i prstenovi s provrtima")])])
    th_ = hdrs(("l", "id", "ID", "ID", None), ("l", "feat", "Through hole", "Prolazni provrt", "long"), ("l", "parts", "Parts", "Dijelovi", "after"),
               ("l", "where", "Position and note", "Položaj i napomena", "after"))
    trows = [
        ("A", "Battery hatch opening 370 × 192, R10", "Otvor za bateriju 370 × 192, R10", "DEC_A, HFR", "hull x 940, y 0, deck. One per hull", "trup x 940, y 0, paluba. Jedan po trupu"),
        ("B", "Electronics hatch opening 550 × 192, R10 (proposal)", "Otvor za elektroniku 550 × 192, R10 (prijedlog)", "DEC_A, HF2", "hull x 445, y 0, deck. One per hull", "trup x 445, y 0, paluba. Jedan po trupu"),
        ("C", "Cable gland hole Ø32 (proposal)", "Provrt provodnice kabela Ø32 (prijedlog)", "DEC_A", "x 1~288, y 45 inboard, deck. One per hull", "x 1~288, y 45 prema sredini, paluba. Jedan po trupu"),
        ("D", "Sonar bore Ø76, starboard only", "Provrt za sonar Ø76, samo desni trup", "RNG_S, SPT, BOT_B", "x 1~548, y 0, on the keel seam. Weld the seam, then ream", "x 1~548, y 0, na šavu kobilice. Zavariti šav, zatim razvrtati"),
        ("E", "Camera bore Ø48, port only", "Provrt za kameru Ø48, samo lijevi trup", "RNG_C, BOT_B", "x 1~548, y 0, on the keel seam. Weld the seam, then ream", "x 1~548, y 0, na šavu kobilice. Zavariti šav, zatim razvrtati"),
        ("F", "Limber hole Ø12, 2 per hull", "Odvodni otvor Ø12, 2 po trupu", "F2", "y ±18, z 19.5, both in F2", "y ±18, z 19,5, oba u R2"),
        ("G", "Limber notch R8 (Ø16), 3 per hull", "Odvodni urez R8 (Ø16), 3 po trupu", "F1, F3, F4", "keel centreline, one per frame", "u osi kobilice, jedan po rebru"),
        ("H", "Keel bar slot 5 × 32, 1 per hull", "Utor za letvu kobilice 5 × 32, 1 po trupu", "F2", "keel centreline", "u osi kobilice"),
        ("I", "Weld drain Ø6, 8 per hull", "Odvod zavara Ø6, 8 po trupu", "F1 to F4", "y ±45, two per frame", "y ±45, dva po rebru"),
        ("J", "Cable passage Ø14, 8 per hull", "Prolaz za kabele Ø14, 8 po trupu", "F1 to F4", "near the deck edge, two per frame, DXF coordinates", "blizu ruba palube, dva po rebru, koordinate u DXF-u"),
    ]
    tr = [P.row(ident(t[0]), P.cl("th." + t[0], t[1], t[2], "long"), node("tcl", put("thp." + t[0], t[3], t[3].replace(" to ", " do ")), "after"),
                node("tcl", put("thw." + t[0], t[4], t[5]), "after")) for t in trows]
    holes = block("holes", "Through-hole schedule, per hull. The flat coordinates of every hole are in through_holes.csv and the DXF files",
                  "Raspored prolaznih provrta, po trupu. Ravne koordinate svakog provrta su u through_holes.csv i DXF datotekama",
                  [P.tbl("fittings", th_, tr)])
    blind = [("TPD_aft, TPD_fwd", "M6", "D5", "4 each, pitch 100 × 160", "po 4, razmak 100 × 160"),
             ("SPD", "M6", "D5", "4, pitch 80 × 30", "4, razmak 80 × 30"),
             ("HFR", "M5", "D4.2", "22, on the landing mid-line, about 60 pitch", "22, na sredini naleganja, razmak oko 60"),
             ("HF2", "M5", "D4.2", "28, on the landing mid-line, about 60 pitch", "28, na sredini naleganja, razmak oko 60")]
    br = [P.row(ident(t[0]), ident(t[1]), node("tcl", put("tapd." + t[0][:3], t[2], t[2].replace(".", ",")), "mono"),
                P.cl("tapn." + t[0][:3], t[3], t[4], "after")) for t in blind]
    bl = block("blind", "Blind tapped holes, NOT through, per hull", "Slijepi navojni provrti, NISU prolazni, po trupu",
               [P.tbl("fittings", hdrs(("l", "tpart", "Part", "Dio", None), ("l", "thr", "Thread", "Navoj", None), ("l", "drill", "Drill", "Svrdlo", None), ("l", "tpat", "Count and pitch", "Broj i razmak", "after")), br)])
    hr_row = holes
    bom_rows = [P.row(P.cl("bom." + name, en, hr, "long"), node("tcn", "{{hull.qty.%s}}" % name), node("tcn", "{{hull.mass.%s | fixed:2}}" % name)) for key, name, en, hr in GROUPS]
    bom = node("c5", children=[P.title("bom", "Bill of materials, starboard hull, net plate", "Popis materijala, desni trup, neto lim"),
                               P.tbl("fittings", hdrs(("l", "part", "Part", "Dio", "long"), ("n", "qty", "Qty", "Kom", None), ("n", "kg", "kg", "kg", None)), bom_rows)])
    weld = node("c7", children=[P.title("weld", "Weld sequence and distortion control (Korsar proposal)", "Redoslijed zavarivanja i kontrola deformacija (prijedlog Korsara)"),
                                node("steps", children=steps("weld", [
        ("Set the keel line and the four ring frames on a flat jig, stations every 100 mm from the offsets.",
         "Postavite liniju kobilice i četiri prstenasta rebra na ravnu šablonu, presjeci svakih 100 mm prema ordinatama."),
        ("Tack the bottom, bilge and side plates to the frames and to each other, 50 mm tacks every 150 mm, edge gap 0 to 1 mm.",
         "Točkasto zavarite donje, pregibne i bočne ploče za rebra i međusobno, točke od 50 mm svakih 150 mm, zazor ruba 0 do 1 mm."),
        ("Weld the chine seams and the keel seam by pulse MIG in 150 mm back-steps, port and starboard in turn to balance the heat.",
         "Zavarite bridove (chine) i šav kobilice pulsnim MIG postupkom u koracima unatrag od 150 mm, naizmjenično lijevu i desnu stranu radi uravnoteženja topline."),
        ("Weld the keel bar and the frames, 40 on 120 pitch, staggered. Fit the deck plates, ridge on the centreline, and weld the deck edge from the middle outwards.",
         "Zavarite letvu kobilice i rebra, 40 na razmaku 120, naizmjenično. Postavite ploče palube, greben u osi, i zavarite rub palube od sredine prema van."),
        ("Weld the transom and the stem bar. Ring-weld the bore rings and the sonar box. Ream the bores and cut the hatch openings and the gland hole after welding, fit the doublers last.",
         "Zavarite krmeno zrcalo i pramčanu letvu. Obodno zavarite prstenove provrta i kutiju sonara. Provrte razvrtajte, otvore i provrt provodnice izrežite nakon zavarivanja, podložne ploče postavite zadnje."),
        ("Keep the hull within 3 mm under a 500 mm batten. Straighten locally with heat or a press, never with weld.",
         "Trup držite unutar 3 mm ispod letve od 500 mm. Ispravljajte lokalno toplinom ili prešom, nikada zavarom.")]))])
    weld["children"].append(bl)
    r4 = node("split", children=[weld, bom])
    return [cut, frames, hr_row, r4, check_block("alu")]


def grp_p3():
    d = G.data()
    mould = block("mould", "Mould and plug plan", "Plan kalupa i modela (plug)",
                  [node("sheet", children=[P.fig("assets/drawings/mould-grp-{{t.meta.locale}}.svg", "mould", "Mould split plan with the 60 mm release flange", "Plan podjele kalupa sa 60 mm prirubnice za odvajanje")]),
                   tx("note", "p3.mould", "Female mould in two parts: the hull shell mould (bottom, bilge, side) split at the deck edge, z 330, with a 60 mm release flange all round, and a flat-table deck mould. Sides are vertical, so the mould has 0° draft there. Every waterline above z 60 is single-peaked, so the part pulls upward, but 0° draft on 3.0 m of wall is the main sticking risk. 1° draft moves the deck edge out 5.7 mm and is not in the model. Male plug: tooling foam from sections every 50 mm (plug_stations_50mm.csv) or CNC from hull_outer_envelope_port.step.",
                      "Ženski kalup u dva dijela: kalup oplate trupa (dno, pregib, bok) podijeljen na rubu palube, z 330, sa 60 mm prirubnice za odvajanje uokolo, i ravni kalup palube. Bokovi su okomiti, pa kalup tamo ima nagib 0°. Sve vodne linije iznad z 60 imaju jedan vrh, pa se dio vadi prema gore, ali 0° nagiba na 3,0 m stijenke je glavni rizik zaglavljivanja. Nagib 1° pomiče rub palube prema van za 5,7 mm i nije u modelu. Muški model (plug) je alatna pjena rezana prema presjecima svakih 50 mm (plug_stations_50mm.csv, plug_sections_50mm.dxf) ili CNC iz hull_outer_envelope_port.step.")])
    core_head = hdrs(("l", "strip", "Core strip", "Traka jezgre", "long"), ("n", "len", "Length", "Duljina", None), ("n", "wmax", "Width max", "Širina najv.", None),
                     ("n", "wmin", "Width min", "Širina najm.", None), ("n", "carea", "cm² each", "cm² svaka", None), ("n", "strain", "Strain mm", "Naprezanje mm", None), ("n", "qty", "Qty", "Kom", None))
    names = {"CORE_A": ("Core strip A, x 0 to 1~340", "Traka jezgre A, x 0 do 1~340"), "CORE_B": ("Core strip B, x 1~340 to 2~150", "Traka jezgre B, x 1~340 do 2~150"),
             "CORE_C": ("Core strip C, x 2~150 to 2~995", "Traka jezgre C, x 2~150 do 2~995")}
    crow = []
    for i, k in enumerate(("CORE_A", "CORE_B", "CORE_C")):
        crow.append(P.row(P.cl("core." + k, *names[k], "long"), *[node("tcn", "{{hull.strips.%d.%s | fixed:1}}" % (i, f)) for f in
                                                                ("length_mm", "max_width_mm", "min_width_mm", "area_cm2_each", "conformance_strain_mm_max")],
                          node("tcn", "{{hull.strips.%d.qty_per_hull_port_and_starboard_mirror | fixed:0}}" % i)))
    corec = node("c9", children=[P.title("core", "Core cut list, 4 mm PVC foam 60 kg/m³, kerf-scored, mm, port and starboard mirrored",
                                         "Popis rezanja jezgre, PVC pjena 4 mm 60 kg/m³, zarezana, mm, lijeva i desna zrcalno"),
                                 P.tbl("fittings", core_head, crow),
                                 tx("note", "p3.core", "Strain is the largest edge length mismatch a strip must take up on the hull. Strip C has the largest strain (35 mm at the bow): split strips B and C further so they lay flat. Solid areas have no core: pads, strut, hatch frames, gland ring, bore ring, transom. Frame ring cores F1 to F4: 4 mm, 25 wide, perimeters 1~107, 1~177, 1~048 and 748 mm.",
                                    "Naprezanje je najveće odstupanje duljine ruba koje traka mora preuzeti na trupu. Traka C ima najveće naprezanje (35 mm na pramcu): trake B i C podijelite dalje da legnu ravno. Puna područja nemaju jezgru: podloge, nosač, okviri otvora, prsten provodnice, prsten provrta, krmeno zrcalo. Jezgre prstenova rebara R1 do R4: 4 mm, širina 25, opsezi 1~107, 1~177, 1~048 i 748 mm.")])
    corefig = node("c3", children=[P.title("corefig", "Core strips", "Trake jezgre"), P.fig("assets/drawings/core-grp-{{t.meta.locale}}.svg", "core", "Core strips laid flat", "Trake jezgre položene ravno")])
    r1 = node("split", children=[corec, corefig])
    zones = {"bottom outer skin": ("Bottom outer skin", "Vanjska koža dna"), "bilge outer skin": ("Bilge outer skin", "Vanjska koža pregiba"),
             "side outer skin": ("Side outer skin", "Vanjska koža boka"), "deck outer skin": ("Deck outer skin", "Vanjska koža palube"),
             "bottom inner skin": ("Bottom inner skin", "Unutarnja koža dna"), "bilge inner skin": ("Bilge inner skin", "Unutarnja koža pregiba"),
             "side inner skin": ("Side inner skin", "Unutarnja koža boka"), "deck inner skin": ("Deck inner skin", "Unutarnja koža palube"),
             "keel tape inside": ("Keel tape inside", "Traka kobilice, unutra"), "deck edge tape inside": ("Deck edge tape inside", "Traka ruba palube, unutra"),
             "frame cloth both faces": ("Frame cloth, both faces", "Tkanina rebara, obje strane"), "frame tape to shell": ("Frame tape to the shell", "Traka rebara na oplatu"),
             "tube pads solid": ("Tube pads, solid", "Podloge cijevi, puno"), "strut pad solid": ("Strut pad, solid", "Podloga nosača, puno"),
             "hatch frame solid, battery hatch": ("Hatch frame, battery, solid", "Okvir otvora, baterija, puno"),
             "hatch frame solid, electronics hatch": ("Hatch frame, electronics, solid", "Okvir otvora, elektronika, puno"),
             "cable gland pad solid": ("Gland pad, solid", "Podloga provodnice, puno"), "bore ring solid": ("Bore ring, solid", "Prsten provrta, puno"),
             "transom solid": ("Transom, solid", "Krmeno zrcalo, puno")}
    lh = hdrs(("l", "zone", "Zone", "Zona", "long"), ("n", "area", "m²", "m²", None), ("n", "plies", "Plies", "Slojeva", None), ("n", "glass", "Glass kg", "Staklo kg", None))

    def lamblock(lo, hi):
        rows_ = []
        for i in range(lo, hi):
            z = d["laminate_rows"][i][0]
            rows_.append(P.row(P.cl("zone.%d" % i, *zones[z], "long"), node("tcn", "{{hull.lam.%d.area | fixed:3}}" % i), node("tcn", "{{hull.lam.%d.plies | fixed:0}}" % i),
                               node("tcn", "{{hull.lam.%d.kg | fixed:3}}" % i)))
        return node("c6", children=[P.tbl("fittings", lh, rows_)])

    lam = block("lams", "Laminate schedule by zone, one hull. 300 g/m² E-glass 0/90, epoxy, resin to glass 1:1 by weight (assumption)",
                "Plan laminata po zonama, jedan trup. E-staklo 300 g/m² 0/90, epoksid, omjer smole i stakla 1:1 po masi (pretpostavka)",
                [node("split", children=[lamblock(0, 10), lamblock(10, 19)])])
    seq = node("c6", children=[P.title("layup", "Lay-up sequence (Korsar baseline)", "Redoslijed laminiranja (osnovna izvedba Korsara)"),
                               node("steps", children=steps("lay", [
        ("Clean and seal the mould, apply release agent, mark the 60 mm flange.", "Očistite i zabrtvite kalup, nanesite sredstvo za odvajanje, označite prirubnicu od 60 mm."),
        ("Lay the 2 outer plies, staggered joints, then the core strips A, B, C butted with a gap of 1 to 2 mm.", "Položite 2 vanjska sloja, pomaknuti spojevi, zatim trake jezgre A, B, C s razmakom 1 do 2 mm."),
        ("Lay the inner ply, the keel tape and the deck edge tape, solid areas without core.", "Položite unutarnji sloj, traku kobilice i traku ruba palube, puna područja bez jezgre."),
        ("Peel ply, flow mesh, bag, infuse the epoxy under vacuum.", "Odvojna tkanina, mreža za protok, vrećanje, infuzija epoksida pod vakuumom."),
        ("Build the 4 mm core rings F1 to F4 with 1 ply each side and bond them with 2 plies of 50 wide tape.", "Izradite prstenove jezgre 4 mm R1 do R4 s 1 slojem sa svake strane i zalijepite ih trakom širine 50 u 2 sloja."),
        ("Bond the deck to the shell flange, cut the hatch openings, the gland hole and the bores after the pads are cured.", "Zalijepite palubu na prirubnicu oplate, izrežite otvore, provrt provodnice i provrte nakon što se podloge stvrdnu.")]))])
    cure = node("c6", children=[P.title("cure", "Cure and release", "Očvršćivanje i vađenje iz kalupa"),
                                node("steps", children=steps("cure", [
        ("Cure and post-cure to the resin maker's schedule before demoulding.", "Očvršćivanje i naknadno očvršćivanje prema uputi proizvođača smole prije vađenja."),
        ("Release the part upward with air at the flange. Never lever against the laminate.", "Dio izvadite prema gore zrakom na prirubnici. Nikada ne podižite polugom o laminat."),
        ("Trim the flange at the deck edge, z 330, and break the sharp edges.", "Obrežite prirubnicu na rubu palube, z 330, i skinite oštre bridove."),
        ("Fair, prime and paint last. Weigh the hull before and after fairing.", "Gletajte, temeljite i bojite zadnje. Izvažite trup prije i nakon gletanja.")]))])
    qh = hdrs(("l", "q", "Quantity", "Količina", "mid"), ("n", "one", "One hull", "Jedan trup", None), ("n", "ord", "Order +15 %", "Narudžba +15 %", None), ("n", "pair", "Pair", "Par", None))
    qrows = [("skin", "Outer skin area, m²", "Površina vanjske kože, m²", "q.outer_skin_area_m2", None, "pair.outer_skin_area_m2"),
             ("glass", "E-glass 300 g/m², m²", "E-staklo 300 g/m², m²", "q.glass_m2", "o.glass_m2_300gsm", None),
             ("glasskg", "E-glass, kg", "E-staklo, kg", "q.glass_kg", "o.glass_kg", "pair.glass_kg"),
             ("resin", "Epoxy resin, kg", "Epoksidna smola, kg", "q.resin_kg", "o.resin_kg", "pair.resin_kg"),
             ("corem", "PVC core 4 mm, m²", "PVC jezgra 4 mm, m²", "q.core_area_m2", "o.core_m2", "pair.core_area_m2"),
             ("corek", "PVC core, kg", "PVC jezgra, kg", "q.core_kg", "o.core_kg", "pair.core_kg")]
    qr = []
    for key, en, hr, one, o, pr in qrows:
        cells = [node("tcn", "{{hull.%s | fixed:2}}" % one), node("tcn", "{{hull.%s | fixed:2}}" % o) if o else node("tcn", "-"),
                 node("tcn", "{{hull.%s | fixed:2}}" % pr) if pr else node("tcn", "-")]
        qr.append(P.row(P.cl("qty." + key, en, hr, "mid"), *cells))
    cure["children"].append(P.title("qtyt", "Quantities. The order column is one hull with 15 % waste", "Količine. Stupac narudžbe je jedan trup s 15 % otpada"))
    cure["children"].append(P.tbl("fittings", qh, qr))
    r3 = node("split", children=[seq, cure])
    return [mould, r1, lam, r3, check_block("grp")]
