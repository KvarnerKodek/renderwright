from lib import *


def common(mat):
    name = {"grp": ("GRP", "GRP"), "alu": ("aluminium", "aluminijskim")}[mat]
    return dict(name_en=name[0], name_hr=name[1])


TILE_LABELS = {
    "off": ("identical hulls", "identična trupa"),
    "len": ("length", "duljina"),
    "beam": ("beam", "širina"),
    "depth": ("depth", "visina"),
    "max": ("max mass each", "najveća masa po trupu"),
    "pred": ("predicted", "predviđena masa"),
}

FIT_COMMON = {
    "hatch": ("Battery hatch", "Otvor za bateriju", "x 430 to 830, y 0", "x 430 do 830, y 0"),
    "strut": ("Thruster strut pad", "Podloga nosača porivnika", "x 435 to 535, y 0", "x 435 do 535, y 0"),
    "tubes": ("Cross tube pads (2)", "Podloge poprečnih cijevi (2)", "x 990 and 1~650", "x 990 i 1~650"),
    "sonar": ("Sonar bore (stbd only)", "Provrt za sonar (samo desni trup)", "x 1~290, y 0", "x 1~290, y 0"),
    "cam": ("Camera bore (port only)", "Provrt za kameru (samo lijevi trup)", "x 1~290, y 0", "x 1~290, y 0"),
}

FITCOORDS = [
    ("hatch", "Hatch opening, through", "Otvor, prolazni", "630", "0", "deck", "370 × 192, R10 corners assumed", "370 × 192, kutovi R10 (pretpostavka)"),
    ("flange", "Hatch flange", "Prirubnica otvora", "630", "0", "deck", "400 × 222, landing 15", "400 × 222, naležna površina 15"),
    ("strut", "Strut slot and doubler", "Utor nosača i podložna ploča", "485", "0", "keel", "slot 100 × 50, doubler 200 × 100 × 6", "utor 100 × 50, ploča 200 × 100 × 6"),
    ("tubeA", "Tube pad aft", "Podloga cijevi, krma", "990", "0", "inside deck", "150 × 210, seat block 80 × 70", "150 × 210, naslon 80 × 70"),
    ("tubeF", "Tube pad forward", "Podloga cijevi, pramac", "1~650", "0", "inside deck", "150 × 210, seat block 80 × 70", "150 × 210, naslon 80 × 70"),
    ("axis", "Cross tube axes", "Osi poprečnih cijevi", "990, 1~650", "±575", "374.5", "tube Ø60", "cijev Ø60"),
    ("sonar", "Sonar bore, stbd", "Provrt za sonar, desni", "1~290", "0", "keel", "Ø76, pad 260 × 150 × 22", "Ø76, podloga 260 × 150 × 22"),
    ("cam", "Camera bore, port", "Provrt za kameru, lijevi", "1~290", "0", "keel", "Ø48, body Ø44, pad 120 × 100 × 16", "Ø48, tijelo Ø44, podloga 120 × 100 × 16"),
    ("batt", "Battery pack 330 × 172 × 215", "Baterija 330 × 172 × 215", "630", "0", "70", "base on the bay floor", "podnica u odjeljku"),
    ("fr", "Ring frames F1 to F4", "Prstenasta rebra R1 do R4", "330, 900, 1~450, 1~900", "0", "ring", "25 wide", "širina 25"),
    ("thr", "Thruster, in the strut", "Porivnik, u nosaču", "225", "0", "-110", "Ø100 × 113", "Ø100 × 113"),
]


ZW = {"deck": ("deck", "paluba"), "keel": ("keel", "kobilica"), "inside deck": ("inside deck", "unutar palube"), "ring": ("ring", "prsten")}


def fitcoords():
    return [(key, en, hr, x, y, ZW.get(z, z), se, sh) for key, en, hr, x, y, z, se, sh in FITCOORDS]
