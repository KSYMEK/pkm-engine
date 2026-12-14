"""Fetch Standard-legal card data from pokemon-tcg-data into data/cards.json.

Sets pokemon-tcg-data does not have yet (EXTRA_SETS) come from the TCGdex API instead. A card of
such a set that reprints a card already known keeps that card's data and only adds its printing."""
import json
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

SOURCE = "https://raw.githubusercontent.com/PokemonTCG/pokemon-tcg-data/master"
TCGDEX = "https://api.tcgdex.net/v2/en"
# Sets missing upstream, read from TCGdex: TCGdex set id -> printing code used by decklists.
EXTRA_SETS = {"mep": "MEP"}  # Mega Evolution Black Star Promos
MIN_REGULATION_MARK = "H"  # Rotation: change this one value and re-run.
MIN_RELEASE_DATE = "2023/01/01"
OUT = Path(__file__).resolve().parent.parent / "data" / "cards.json"


def get(path, missing_ok=False, base=SOURCE):
    """Fetch JSON; None on 404 if missing_ok, any other failure aborts with a clear error."""
    req = urllib.request.Request(f"{base}/{path}", headers={"User-Agent": "pkm-engine-fetch"})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        if e.code == 404 and missing_ok:
            return None
        sys.exit(f"error: HTTP {e.code} fetching {path}")
    except (urllib.error.URLError, TimeoutError) as e:
        sys.exit(f"error: could not fetch {path}: {e}")


def number_key(number):
    m = re.search(r"\d+", number)
    return int(m.group()) if m else 0


def parse_damage(s):
    m = re.fullmatch(r"(\d*)([+×x-]?)", s.strip())
    if not m:
        sys.exit(f"unexpected damage {s!r}")
    return int(m.group(1) or 0), m.group(2).replace("x", "×")


def is_basic_energy(c):
    return c["supertype"] == "Energy" and "Basic" in c.get("subtypes", [])


def energy_type(name):
    m = re.fullmatch(r"(?:Basic )?(\w+) Energy", name)
    assert m, name
    return m.group(1)


def norm(t):
    """Collapse whitespace and straighten curly quotes."""
    t = t.replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    t = t.replace("V_atk", "V")  # source typo in one printing
    return " ".join(t.split())


# Energy symbols TCGdex writes as {G} or [G]; pokemon-tcg-data spells them out.
SYMBOLS = {"G": "Grass", "R": "Fire", "W": "Water", "L": "Lightning", "P": "Psychic", "F": "Fighting",
           "D": "Darkness", "M": "Metal", "N": "Dragon", "C": "Colorless"}
STAGES = {"Basic": "Basic", "Stage1": "Stage 1", "Stage2": "Stage 2"}


def dex_text(t):
    t = re.sub(r"[{\[]([A-Z])[}\]]", lambda m: SYMBOLS[m.group(1)], t or "")
    return re.sub(r"</?em>", "", t)


def from_tcgdex(c):
    """A TCGdex card in pokemon-tcg-data's shape (only the fields this script reads). A card
    without art gets an empty `image`."""
    try:
        return convert_tcgdex(c)
    except KeyError as e:  # an unknown Energy symbol or stage, or a missing field
        sys.exit(f"error: TCGdex card {c['id']}: unknown or missing value {e}")


def convert_tcgdex(c):
    if c["category"] == "Trainer":
        sub = {"Tool": "Pokémon Tool"}.get(c["trainerType"], c["trainerType"])
        out = {"supertype": "Trainer", "subtypes": [sub], "rules": [dex_text(c["effect"])]}
    elif c["category"] == "Pokemon":
        sub = [STAGES[c["stage"]]]
        if c.get("suffix") == "ex":
            sub.append("ex")
            if c["name"].startswith("Mega "):
                sub.append("MEGA")
        out = {"supertype": "Pokémon", "subtypes": sub, "hp": str(c["hp"]), "types": c["types"],
               "attacks": [{"name": a["name"], "cost": a.get("cost", []),
                            "damage": str(a.get("damage", "")), "text": dex_text(a.get("effect"))}
                           for a in c.get("attacks") or []],
               "abilities": [{"name": a["name"], "text": dex_text(a["effect"]), "type": a["type"]}
                             for a in c.get("abilities") or []],
               "weaknesses": [{"type": w["type"], "value": w["value"].replace("x", "×")}
                              for w in c.get("weaknesses") or []],
               "resistances": c.get("resistances") or [],
               "convertedRetreatCost": c.get("retreat", 0)}
        if c.get("evolveFrom"):
            out["evolvesFrom"] = c["evolveFrom"]
        # Only for matching reprints: the rule a Mega ex prints (some upstream copies print both).
        if "MEGA" in sub:
            out["expected_rules"] = ["Mega Evolution ex Rule: When your Mega Evolution Pokémon ex "
                                     "is Knocked Out, your opponent takes 3 Prize cards."]
    else:
        sys.exit(f"error: TCGdex card {c['id']}: category {c['category']!r} not handled")
    num = str(int(c["localId"])) if c["localId"].isdigit() else c["localId"]
    out.update(name=c["name"], number=num, regulationMark=(c.get("regulationMark") or "").upper(),
               images={"small": f"{c['image']}/low.png" if c.get("image") else ""})
    return out


def reprint_key(c):
    """Loose identity of a card in pokemon-tcg-data's shape: a reprint whose wording differs keeps
    the name, HP and the names and damage of its attacks and Abilities."""
    return json.dumps([c["name"], c["supertype"], c.get("hp"),
                       [[a["name"], a.get("damage", "")] for a in c.get("attacks", [])],
                       [a["name"] for a in c.get("abilities", [])]], ensure_ascii=False)


def with_stage(c, upstream):
    """`c`, unless it is a Standard Pokémon printing upstream gives no stage: then the one card of
    `upstream` it reprints (equal but for its missing subtypes and rules), else `c` as a Basic when
    it evolves from nothing. Exits when neither fits."""
    stages = set(STAGES.values())
    st = set(c.get("subtypes", []))
    if c["supertype"] != "Pokémon" or st & stages or (c.get("regulationMark") or "") < MIN_REGULATION_MARK:
        return c
    found = {source_key(x): x for x in upstream
             if stages & set(x.get("subtypes", [])) and st <= set(x["subtypes"])
             and source_key(dict(c, subtypes=x["subtypes"], rules=x.get("rules", []))) == source_key(x)}
    if len(found) == 1:
        return found.popitem()[1]
    if not found and not c.get("evolvesFrom"):
        return dict(c, subtypes=["Basic", *c.get("subtypes", [])])
    sys.exit(f"error: {c['name']} ({c['id']}) has no stage upstream and matches {len(found)} cards")


def subtypes_of(c):
    """Sorted subtypes; a few Special Energy printings lack the key."""
    st = c.get("subtypes", [])
    if not st and c["supertype"] == "Energy":
        st = ["Special"]
    return sorted(st)


# Play reminders that only repeat what the subtype already says; dropped from rules.
REMINDER_PREFIXES = [
    "You may play any number of Item cards during your turn.",
    "You may play only 1 Supporter card during your turn.",
    "You may play only 1 Stadium card during your turn.",
    "You may attach any number of Pokémon Tools to your Pokémon during your turn.",
    "Attach a Pokémon Tool to 1 of your Pokémon that doesn't already have a Pokémon Tool",
    "ACE SPEC: You can't have more than 1 ACE SPEC card in your deck.",
    "You can't have more than 1 ACE SPEC card in your deck.",
]


def clean_rules(c):
    rules = [norm(r) for r in c.get("rules", [])]
    return [r for r in rules if not r.startswith(tuple(REMINDER_PREFIXES))]


def source_key(c):
    """Identity of a source card regardless of printing (groups printings)."""
    if is_basic_energy(c):
        return json.dumps(["Basic Energy", energy_type(c["name"])], ensure_ascii=False)
    f = ["name", "supertype", "hp", "types", "evolvesFrom", "attacks", "abilities",
         "rules", "weaknesses", "resistances", "convertedRetreatCost"]
    vals = [c.get(k) for k in f]
    vals[7] = clean_rules(c)
    vals[6] = [[a.get("name"), norm(a.get("text", "")), a.get("type")] for a in c.get("abilities", [])]
    vals.append(subtypes_of(c))
    # Attack fields that matter for gameplay only (drop flavor, ids).
    vals[5] = [[a.get("name"), a.get("cost"), a.get("damage"), norm(a.get("text", ""))] for a in c.get("attacks", [])]
    return json.dumps(vals, ensure_ascii=False)


def build_card(c, printings, marks, image):
    cid = f"{printings[0][0]}-{printings[0][1]}"
    subtypes = subtypes_of(c)
    rules = clean_rules(c)
    prize = None
    for r in rules:
        m = re.search(r"Knocked Out, your opponent takes (\d+) Prize cards", r)
        if m:
            prize = int(m.group(1))
    if prize is None:  # rule text missing: derive from subtypes
        prize = 3 if "MEGA" in subtypes and "ex" in subtypes else 2 if "ex" in subtypes else 1
    weakness = None
    for w in c.get("weaknesses", []):
        assert w["value"] == "×2", (cid, w)
        weakness = w["type"]
    resistance = None
    for r in c.get("resistances", []):
        m = re.fullmatch(r"-(\d+)", r["value"])
        if m:
            resistance = {"energy_type": r["type"], "amount": int(m.group(1))}
        else:
            print(f"warning: {cid}: odd resistance {r['value']!r}, skipped", file=sys.stderr)
    attacks = []
    for a in c.get("attacks", []):
        dmg, suffix = parse_damage(a.get("damage", ""))
        cost = [e for e in a.get("cost", []) if e != "Free"]
        attacks.append({"name": a["name"], "cost": cost, "damage": dmg,
                        "damage_suffix": suffix, "text": norm(a.get("text", ""))})
    provides = []
    if is_basic_energy(c):
        provides = [energy_type(c["name"])]
    return {
        "id": 0, "name": f"Basic {provides[0]} Energy" if provides else c["name"],
        "supertype": "Pokemon" if c["supertype"] == "Pokémon" else c["supertype"],
        "subtypes": subtypes, "regulation_mark": max(marks),
        "printings": printings, "hp": int(c.get("hp") or 0),
        "types": c.get("types", []), "evolves_from": c.get("evolvesFrom"),
        "attacks": attacks,
        "abilities": [{"name": a["name"], "text": norm(a.get("text", "")), "type": a.get("type", "")}
                      for a in c.get("abilities", [])],
        "weakness": weakness, "resistance": resistance,
        "retreat": c.get("convertedRetreatCost") or 0, "prize_value": prize,
        "rules": rules, "provides": provides,
        "image": image,
    }


def gameplay_key(e):
    """Stable identity of an output entry (what makes two cards the same card)."""
    if "Basic" in e["subtypes"] and e["supertype"] == "Energy":
        return json.dumps(["Basic Energy", e["provides"][0]], ensure_ascii=False)
    f = ["name", "supertype", "subtypes", "hp", "types", "evolves_from", "attacks",
         "abilities", "rules", "weakness", "resistance", "retreat"]
    vals = [e[k] for k in f]
    if e.get("half"):  # the two halves of a Legendary Stadium are different cards
        vals.append(e["half"])
    return json.dumps(vals, ensure_ascii=False)


# Upstream spelling fixes, applied to `name` and `evolves_from` of every card (output form).
NAME_FIXES = {
    "Nidoran ♀": "Nidoran♀",  # most printings have no space: unify so evolutions resolve
    "Nidoran ♂": "Nidoran♂",
    "Antiuqe Plume Fossil": "Antique Plume Fossil",  # typo in Archen's evolvesFrom
}


# Stage 1 cards upstream gives no `evolvesFrom`, by (set code, number) of a printing.
EVOLVES_FROM_FIXES = {("30C", "96"): "Zorua"}  # Zoroark 30C 96
# Adventure Lantern is an Item; upstream lists it as a Pokémon Tool.
SUBTYPE_FIXES = {("DLR", "90"): ["Item"]}

# Two-half Legendary Stadiums (Delta Reign): each half is its own card, played together as one
# Stadium. Upstream prints the same text on both, so they merge into one entry: split by printing.
HALVES = {
    ("DLR", "94"): "left", ("DLR", "95"): "right",  # Legendary Pyroduct
    ("DLR", "96"): "left", ("DLR", "97"): "right",  # Legendary Summit
    ("DLR", "98"): "left", ("DLR", "99"): "right",  # Legendary Trench
}


def split_half(e):
    """A merged two-half Stadium: `e` keeps the left half's printings and the returned copy holds
    the right half's (`half` marks both). None when `e` is not such a card or is split already."""
    halves = {HALVES.get(tuple(p)) for p in e["printings"]}
    if e.get("half") or not {"left", "right"} <= halves:
        return None
    left = [p for p in e["printings"] if HALVES.get(tuple(p)) == "left"]
    right = [p for p in e["printings"] if HALVES.get(tuple(p)) == "right"]
    other = dict(e, printings=right, half="right")
    if e.get("image"):
        other["image"] = e["image"].replace(f"-{left[0][1]}/", f"-{right[0][1]}/")
    e["printings"], e["half"] = left, "left"
    return other


EXTRA_SUBTYPES = {"Tera"}  # Terapagos ex PRE 92 lacks it upstream


def normalize(cards):
    """Fix upstream data quirks in place. Offline-safe and idempotent: never adds, drops or
    reorders cards, never touches ids.
    1. NAME_FIXES on `name` and `evolves_from`.
    2. EVOLVES_FROM_FIXES for a card whose `evolves_from` is missing.
    3. Subtypes: printings of one card (same gameplay except the subtype list) must agree. When
       one printing has exactly one more subtype than the others, and that subtype is in
       EXTRA_SUBTYPES (a mark upstream sometimes omits), the others get it too.
    4. SUBTYPE_FIXES replaces the subtypes of a card with one of those printings."""
    for c in cards:
        c["name"] = NAME_FIXES.get(c["name"], c["name"])
        if c["evolves_from"]:
            c["evolves_from"] = NAME_FIXES.get(c["evolves_from"], c["evolves_from"])
    for c in cards:
        for code, num in c["printings"]:
            if not c["evolves_from"] and (code, num) in EVOLVES_FROM_FIXES:
                c["evolves_from"] = EVOLVES_FROM_FIXES[(code, num)]
    groups = {}
    for c in cards:
        if c["supertype"] == "Pokemon":
            k = json.dumps([c[f] for f in ("name", "hp", "types", "evolves_from", "attacks",
                                           "abilities", "weakness", "resistance", "retreat")],
                           ensure_ascii=False)
            groups.setdefault(k, []).append(c)
    for group in groups.values():
        most = max(group, key=lambda c: len(c["subtypes"]))["subtypes"]
        for c in group:
            missing = set(most) - set(c["subtypes"])
            if missing and missing <= EXTRA_SUBTYPES and set(c["subtypes"]) <= set(most):
                c["subtypes"] = sorted(c["subtypes"] + sorted(missing))
    for c in cards:
        for printing in c["printings"]:
            if tuple(printing) in SUBTYPE_FIXES:
                c["subtypes"] = list(SUBTYPE_FIXES[tuple(printing)])


def check(cards):
    """Print warnings about suspicious source data."""
    names = {c["name"] for c in cards}
    seen = {}
    for c in cards:
        for code, num in c["printings"]:
            if (code, num) in seen:
                print(f"warning: {code} {num} maps to more than one id: {seen[(code, num)]} and {c['id']} ({c['name']!r})",
                      file=sys.stderr)
            seen[(code, num)] = c["id"]
        if c["legal"] and c["supertype"] == "Pokemon" and not {"Basic", "Stage 1", "Stage 2"} & set(c["subtypes"]):
            print(f"warning: {c['name']} {c['printings'][:1]} has no stage", file=sys.stderr)
        if c["evolves_from"] and c["evolves_from"] not in names:
            print(f"warning: {c['name']} evolves from unknown {c['evolves_from']!r}", file=sys.stderr)


def renormalize():
    """Offline: apply normalize() to the existing data/cards.json (no download). Ids stay; a split
    two-half Stadium keeps its id for the left half, the right half gets the next free id."""
    with open(OUT, encoding="utf-8") as f:
        data = json.load(f)
    cards = data["cards"]
    normalize(cards)
    next_id = max(c["id"] for c in cards) + 1
    for c in list(cards):
        other = split_half(c)
        if other:
            other["id"] = next_id
            next_id += 1
            cards.append(other)
    save(cards)


def save(cards):
    OUT.parent.mkdir(exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"version": 2, "min_regulation_mark": MIN_REGULATION_MARK, "cards": cards},
                  f, ensure_ascii=False, indent=1)
    print(f"wrote {len(cards)} cards to {OUT}")


def main():
    if "--renormalize" in sys.argv:
        return renormalize()
    old = []
    if OUT.exists():
        with open(OUT, encoding="utf-8") as f:
            old = json.load(f)["cards"]
    old_ids = {}  # key -> ids still unclaimed (a list, in case two old cards share a key)
    for c in old:
        old_ids.setdefault(gameplay_key(c), []).append(c["id"])

    sets = [s for s in get("sets/en.json") if s["releaseDate"] >= MIN_RELEASE_DATE]
    printed = []  # (set, printing code, card) of every upstream card
    for s in sets:
        cards = get(f"cards/en/{s['id']}.json", missing_ok=True)
        if cards is None:
            print(f"warning: no card file for set {s['id']} (404)", file=sys.stderr)
            continue
        printed += [(s, s.get("ptcgoCode") or s["id"].upper(), c) for c in cards]
    upstream = [c for _, _, c in printed]
    groups = {}  # key -> {"card": first card, "pr": [(date, setid, num, code, number)], "marks": []}
    for s, code, c in printed:
        card = with_stage(c, upstream)
        g = groups.setdefault(source_key(card), {"card": card, "pr": [], "marks": []})
        g["pr"].append((s["releaseDate"], s["id"], number_key(c["number"]), code, c["number"],
                        c.get("images", {}).get("small", "")))
        g["marks"].append(c.get("regulationMark", ""))
    known = {s["id"] for s in sets}
    reprints = {}  # reprint_key -> every group of a pokemon-tcg-data card with that key
    for g in groups.values():
        reprints.setdefault(reprint_key(g["card"]), []).append(g)
    for set_id, code in EXTRA_SETS.items():
        if set_id in known:
            print(f"warning: {set_id} is upstream now: drop it from EXTRA_SETS", file=sys.stderr)
            continue
        s = get(f"sets/{set_id}", base=TCGDEX)
        date = "9999/12/31"  # after every upstream printing: a promo set's date is its first card's
        for brief in s["cards"]:
            c = from_tcgdex(get(f"cards/{brief['id']}", base=TCGDEX))
            found = reprints.get(reprint_key(c), [])
            if len(found) > 1:  # e.g. the 2-Prize and 3-Prize Mega ex: the subtypes tell them apart
                found = [x for x in found if subtypes_of(x["card"]) == subtypes_of(c)]
                if len(found) > 1 and "expected_rules" in c:  # copies differing in the printed rules
                    found = [x for x in found
                             if [norm(r) for r in x["card"].get("rules", [])] == c["expected_rules"]]
                if len(found) != 1:
                    sys.exit(f"error: TCGdex card {c['name']} ({code} {c['number']}) matches "
                             f"{len(found)} known cards by subtypes; make reprint_key stricter")
            g = found[0] if found else None
            if g is None:
                g = groups.setdefault(source_key(c), {"card": c, "pr": [], "marks": []})
            g["pr"].append((date, set_id, number_key(c["number"]), code, c["number"], c["images"]["small"]))
            g["marks"].append(c["regulationMark"])
    built = []  # (order, entry, legal)
    for g in groups.values():
        c = g["card"]
        legal = is_basic_energy(c) or max(g["marks"]) >= MIN_REGULATION_MARK
        pr = sorted(g["pr"])
        try:
            e = build_card(c, [[p[3], p[4]] for p in pr], g["marks"], pr[0][5])
        except (AssertionError, SystemExit):
            if legal:
                raise
            continue  # old, never-legal card with unparseable data: irrelevant
        e["legal"] = legal
        built.append((pr[0][:3], e, legal))
    normalize([e for _, e, _ in built])
    for order, e, legal in list(built):
        other = split_half(e)
        if other:
            built.append((order, other, legal))
    fresh = []  # (order, entry); entries keep an old id when their key is known
    for order, e, legal in built:
        ids = old_ids.get(gameplay_key(e))
        e["id"] = ids.pop(0) if ids else None
        fresh.append((order, e, legal))
    # Key missed (errata, edited norm()): reuse the old id of the same name sharing a printing.
    taken = {e["id"] for _, e, _ in fresh if e["id"] is not None}
    for _, e, _ in fresh:
        if e["id"] is not None:
            continue
        prints = {tuple(p) for p in e["printings"]}
        for o in old:
            if o["id"] not in taken and o["name"] == e["name"] and prints & {tuple(p) for p in o["printings"]}:
                print(f"re-keyed: {e['name']} id {o['id']}")
                e["id"] = o["id"]
                taken.add(o["id"])
                break
    fresh = [(k, e) for k, e, legal in sorted(fresh, key=lambda t: t[0]) if e["id"] is not None or legal]
    kept = {e["id"] for _, e in fresh if e["id"] is not None}
    next_id = max((c["id"] for c in old), default=-1) + 1
    cards = []
    for _, e in fresh:
        if e["id"] is None:
            e["id"] = next_id
            next_id += 1
        cards.append(e)
    claimed = {tuple(p) for e in cards for p in e["printings"]}
    for c in old:  # gone from the source: keep the id, mark illegal, give up printings a live card owns
        if c["id"] not in kept:
            c["legal"] = False
            c.setdefault("image", "")
            c["printings"] = [p for p in c["printings"] if tuple(p) not in claimed]
            cards.append(c)
    cards.sort(key=lambda c: c["id"])
    check(cards)
    OUT.parent.mkdir(exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"version": 2, "min_regulation_mark": MIN_REGULATION_MARK, "cards": cards},
                  f, ensure_ascii=False, indent=1)
    print(f"wrote {len(cards)} cards to {OUT}")


if __name__ == "__main__":
    main()
