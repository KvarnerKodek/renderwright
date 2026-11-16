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
    "hatch": ("Battery hatch", "Otvor za bateriju", "x 755 to 1~125, y 0", "x 755 do 1~125, y 0"),
    "hatch2": ("Electronics hatch (proposal)", "Otvor za elektroniku (prijedlog)", "x 170 to 720, y 0", "x 170 do 720, y 0"),
    "strut": ("Thruster strut pad", "Podloga nosača porivnika", "x 480 to 580, y 0", "x 480 do 580, y 0"),
    "tubes": ("Cross tube pads (2)", "Podloge poprečnih cijevi (2)", "x 1~188 and 1~980", "x 1~188 i 1~980"),
    "sonar": ("Sonar bore (stbd only)", "Provrt za sonar (samo desni trup)", "x 1~548, y 0", "x 1~548, y 0"),
    "cam": ("Camera bore (port only)", "Provrt za kameru (samo lijevi trup)", "x 1~548, y 0", "x 1~548, y 0"),
    "gland": ("Cable gland hole (proposal)", "Provrt za provodnicu kabela (prijedlog)", "x 1~288, y 45 inboard", "x 1~288, y 45 prema sredini"),
}

FITCOORDS = [
    ("hatch", "Battery hatch opening, through", "Otvor za bateriju, prolazni", "940", "0", "deck", "370 × 192, R10 corners assumed, flange 400 × 222, landing 15", "370 × 192, kutovi R10 (pretpostavka), prirubnica 400 × 222, naleganje 15"),
    ("hatch2", "Electronics hatch opening, through (proposal)", "Otvor za elektroniku, prolazni (prijedlog)", "445", "0", "deck", "550 × 192, R10 corners assumed, flange 580 × 222, landing 15", "550 × 192, kutovi R10 (pretpostavka), prirubnica 580 × 222, naleganje 15"),
    ("gland", "Cable gland hole (proposal)", "Provrt za provodnicu kabela (prijedlog)", "1~288", "45", "deck", "Ø32, one per hull", "Ø32, jedan po trupu"),
    ("strut", "Strut slot and doubler", "Utor nosača i podložna ploča", "530", "0", "keel", "slot 100 × 50, doubler 200 × 100 × 6", "utor 100 × 50, ploča 200 × 100 × 6"),
    ("tubeA", "Tube pad aft", "Podloga cijevi, krma", "1~188", "0", "inside deck", "150 × 210, seat block 80 × 70", "150 × 210, naslon 80 × 70"),
    ("tubeF", "Tube pad forward", "Podloga cijevi, pramac", "1~980", "0", "inside deck", "150 × 210, seat block 80 × 70", "150 × 210, naslon 80 × 70"),
    ("axis", "Cross tube axes", "Osi poprečnih cijevi", "1~188, 1~980", "±575", "374.5", "tube Ø60", "cijev Ø60"),
    ("sonar", "Sonar bore, stbd", "Provrt za sonar, desni", "1~548", "0", "keel", "Ø76, pad 260 × 150 × 22", "Ø76, podloga 260 × 150 × 22"),
    ("cam", "Camera bore, port", "Provrt za kameru, lijevi", "1~548", "0", "keel", "Ø48, body Ø44, pad 120 × 100 × 16", "Ø48, tijelo Ø44, podloga 120 × 100 × 16"),
    ("batt", "Battery pack 330 × 172 × 215", "Baterija 330 × 172 × 215", "940", "0", "70", "base on the bay floor", "podnica u odjeljku"),
    ("fr", "Ring frames F1 to F4", "Prstenasta rebra R1 do R4", "100, 1~340, 1~790, 2~400", "0", "ring", "25 wide", "širina 25"),
    ("thr", "Thruster, in the strut", "Porivnik, u nosaču", "270", "0", "-110", "Ø100 × 113", "Ø100 × 113"),
]


ZW = {"deck": ("deck", "paluba"), "keel": ("keel", "kobilica"), "inside deck": ("inside deck", "unutar palube"), "ring": ("ring", "prsten")}


def fitcoords():
    return [(key, en, hr, x, y, ZW.get(z, z), se, sh) for key, en, hr, x, y, z, se, sh in FITCOORDS]
