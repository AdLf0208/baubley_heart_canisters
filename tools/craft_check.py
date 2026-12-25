#!/usr/bin/env python3
"""Craft the recipes Baubley Heart Canisters actually carries, in a real table.

Called by `tools/e2e.sh` with the open game's control socket. Uses the
harness's crafting grid (`ctl screen`: slots 100-108 row-major, result 200),
gives the ingredients and asserts, in this order, the result's **id and count**
and that the grid was **consumed**:

1. upstream's empty `canister` (`canister.json`: 4 iron ingots around 1 bone,
   `#c:ingots/iron` + `#c:bones`) -> exactly one `bhc:canister`;
2. the same ingredients in a pattern the recipe does not declare -> no result
   (the control: the grid is live, so an empty result is the recipe's answer);
3. 8 iron around a miniature heart -> no result, because the heart recipe needs
   the *melted* hearts, not iron;
4. the four heart recipes (`red_heart.json` ... `blue_heart.json`): eight of the
   colour's `bhc:<colour>_heart_melted` around **any** heart (`#c:hearts`, the
   tag the jar ships as `data/c/tags/item/hearts.json`) -> one miniature heart;
   each case puts a *different* colour in the middle, so the tag is what
   matched, not the result's own id;
5. the negative the recipe declares: seven melted hearts and a heart -> nothing
   (the pattern needs all eight);
6. the six tier-conversion recipes: nine lower melted hearts -> one higher
   (shaped) and one higher -> nine lower (shapeless), for red/yellow,
   yellow/green and green/blue;
7. the coloured-canister chain (0.2.4): both `relic_apple` patterns, `wither_bone`
   (3 bones + a wither skeleton skull -> 6) and `wither_bone_to_bonemeal`
   (1 -> 6 bone meal), then the four shapeless canister steps — empty canister +
   red heart + relic apple + wither bone (`#c:wither_bones`) -> red canister
   (the same three without the wither bone crafts nothing), red canister +
   yellow heart + enchanted golden apple -> yellow, yellow canister + green
   heart + nether star (`#c:nether_stars`) + shulker shell -> green, green
   canister + blue heart + netherite block (`#c:storage_blocks/netherite`) +
   amethyst shard (`#c:gems/amethyst`) -> blue;
8. `soul_heart_canister_smithing` in the smithing table (slots 600 template,
   601 base, 602 addition, 650 result): a `#c:hearts` heart template + blue
   canister + totem of undying -> one soul canister; a stick template -> nothing;
9. the four heart-patch recipes (0.2.8): wool + string around the tier's heart
   (`" W " / "SHS" / " W "`, `#minecraft:wool` + `#c:strings`) -> one patch.

The four smelting recipes are in a furnace, driven by `tools/e2e.sh` (the
100/200/300/400-tick cook times do not fit a grid probe). The table is replaced
before every case, so an untaken result cannot leak into the next grid. Exits 1
with the observed result on the first mismatch.
"""
import json
import subprocess
import sys

# `canister.json`'s pattern, row-major: " I " / "I#I" / " I ".
IRON_SLOTS = ["101", "103", "105", "107"]
BONE_SLOT = ["104"]
WRONG_IRON_SLOTS = ["100", "102", "103", "105"]
GRID = ["100", "101", "102", "103", "104", "105", "106", "107", "108"]
RING = [slot for slot in GRID if slot != "104"]
CENTRE = ["104"]

COLOURS = ["red", "yellow", "green", "blue"]
# The heart each heart recipe puts in the middle: deliberately not the colour it
# makes, so the `c:hearts` tag is what matched.
CENTRE_HEART = {"red": "blue", "yellow": "red", "green": "blue", "blue": "yellow"}


def chain_cases():
    """`red_heart.json` ... `blue_heart.json`: 8 melted + any heart -> 1 heart."""
    cases = []
    for colour in COLOURS:
        melted = f"bhc:{colour}_heart_melted"
        heart = f"bhc:{CENTRE_HEART[colour]}_heart"
        cases.append(
            {
                "label": f"{colour}_heart.json: 8 {melted} + 1 {heart} (#c:hearts)",
                "items": [(melted, 8), (heart, 1)],
                "place": [(melted, RING), (heart, CENTRE)],
                "want": (f"bhc:{colour}_heart", 1),
                "consume": [melted, heart],
            }
        )
    return cases


def conversion_cases():
    """The six tier recipes: nine up (shaped), one down (shapeless, -> 9)."""
    cases = []
    for low, high in zip(COLOURS, COLOURS[1:]):
        cases.append(
            {
                "label": f"{high}_heart_melted_from_{low}_heart_melted.json: 9 {low} -> 1 {high}",
                "items": [(f"bhc:{low}_heart_melted", 9)],
                "place": [(f"bhc:{low}_heart_melted", GRID)],
                "want": (f"bhc:{high}_heart_melted", 1),
                "consume": [f"bhc:{low}_heart_melted"],
            }
        )
        cases.append(
            {
                "label": f"{low}_heart_melted_from_{high}_heart_melted.json: 1 {high} -> 9 {low}",
                "items": [(f"bhc:{high}_heart_melted", 1)],
                "place": [(f"bhc:{high}_heart_melted", CENTRE)],
                "want": (f"bhc:{low}_heart_melted", 9),
                "consume": [f"bhc:{high}_heart_melted"],
            }
        )
    return cases


def coloured_cases():
    """0.2.4: relic_apple x2, wither_bone chain, the four canister steps."""
    cases = [
        {
            "label": "relic_apple.json: apple + 2 diamond (#c:gems/diamond) + 2 emerald (#c:gems/emerald)",
            "items": [("minecraft:apple", 1), ("minecraft:diamond", 2), ("minecraft:emerald", 2)],
            "place": [("minecraft:diamond", ["101", "107"]), ("minecraft:emerald", ["103", "105"]), ("minecraft:apple", CENTRE)],
            "want": ("bhc:relic_apple", 1),
            "consume": ["minecraft:apple", "minecraft:diamond", "minecraft:emerald"],
        },
        {
            "label": "relic_apple_rotated.json: apple + 2 emerald + 2 diamond (rotated cross)",
            "items": [("minecraft:apple", 1), ("minecraft:diamond", 2), ("minecraft:emerald", 2)],
            "place": [("minecraft:emerald", ["101", "107"]), ("minecraft:diamond", ["103", "105"]), ("minecraft:apple", CENTRE)],
            "want": ("bhc:relic_apple", 1),
            "consume": ["minecraft:apple", "minecraft:diamond", "minecraft:emerald"],
        },
        {
            "label": "wither_bone.json: 3 bone (#c:bones) + wither skeleton skull -> 6",
            "items": [("minecraft:bone", 3), ("minecraft:wither_skeleton_skull", 1)],
            "place": [("minecraft:bone", ["100", "101", "102"]), ("minecraft:wither_skeleton_skull", ["103"])],
            "want": ("bhc:wither_bone", 6),
            "consume": ["minecraft:bone", "minecraft:wither_skeleton_skull"],
        },
        {
            "label": "wither_bone_to_bonemeal.json: 1 wither bone -> 6 bone meal",
            "items": [("bhc:wither_bone", 1)],
            "place": [("bhc:wither_bone", ["100"])],
            "want": ("minecraft:bone_meal", 6),
            "consume": ["bhc:wither_bone"],
        },
        {
            "label": "red_heart_canister.json: canister + red heart + relic apple + wither bone (#c:wither_bones)",
            "items": [("bhc:canister", 1), ("bhc:red_heart", 1), ("bhc:relic_apple", 1), ("bhc:wither_bone", 1)],
            "place": [("bhc:canister", ["100"]), ("bhc:red_heart", ["101"]), ("bhc:relic_apple", ["102"]), ("bhc:wither_bone", ["103"])],
            "want": ("bhc:red_heart_canister", 1),
            "consume": ["bhc:canister", "bhc:red_heart", "bhc:relic_apple", "bhc:wither_bone"],
        },
        {
            "label": "yellow_heart_canister.json: red canister + yellow heart + enchanted golden apple",
            "items": [("bhc:red_heart_canister", 1), ("bhc:yellow_heart", 1), ("minecraft:enchanted_golden_apple", 1)],
            "place": [("bhc:red_heart_canister", ["100"]), ("bhc:yellow_heart", ["101"]), ("minecraft:enchanted_golden_apple", ["102"])],
            "want": ("bhc:yellow_heart_canister", 1),
            "consume": ["bhc:red_heart_canister", "bhc:yellow_heart", "minecraft:enchanted_golden_apple"],
        },
        {
            "label": "green_heart_canister.json: yellow canister + green heart + nether star (#c:nether_stars) + shulker shell",
            "items": [("bhc:yellow_heart_canister", 1), ("bhc:green_heart", 1), ("minecraft:nether_star", 1), ("minecraft:shulker_shell", 1)],
            "place": [("bhc:yellow_heart_canister", ["100"]), ("bhc:green_heart", ["101"]), ("minecraft:nether_star", ["102"]), ("minecraft:shulker_shell", ["103"])],
            "want": ("bhc:green_heart_canister", 1),
            "consume": ["bhc:yellow_heart_canister", "bhc:green_heart", "minecraft:nether_star", "minecraft:shulker_shell"],
        },
        {
            "label": "blue_heart_canister.json: green canister + blue heart + netherite block (#c:storage_blocks/netherite) + amethyst shard (#c:gems/amethyst)",
            "items": [("bhc:green_heart_canister", 1), ("bhc:blue_heart", 1), ("minecraft:netherite_block", 1), ("minecraft:amethyst_shard", 1)],
            "place": [("bhc:green_heart_canister", ["100"]), ("bhc:blue_heart", ["101"]), ("minecraft:netherite_block", ["102"]), ("minecraft:amethyst_shard", ["103"])],
            "want": ("bhc:blue_heart_canister", 1),
            "consume": ["bhc:green_heart_canister", "bhc:blue_heart", "minecraft:netherite_block", "minecraft:amethyst_shard"],
        },
    ]
    return cases


def patch_cases():
    """0.2.8: the four heart-patch recipes: ' W /SHS/ W ' -> 1 patch."""
    cases = []
    for colour in COLOURS:
        heart = f"bhc:{colour}_heart"
        cases.append(
            {
                "label": f"{colour}_heart_patch.json: 2 wool (#minecraft:wool) + 2 string (#c:strings) + {heart}",
                "items": [("minecraft:white_wool", 2), ("minecraft:string", 2), (heart, 1)],
                "place": [
                    ("minecraft:white_wool", ["101", "107"]),
                    ("minecraft:string", ["103", "105"]),
                    (heart, CENTRE),
                ],
                "want": (f"bhc:{colour}_heart_patch", 1),
                "consume": ["minecraft:white_wool", "minecraft:string", heart],
            }
        )
    return cases


def main():
    sock, ctl, x, y, z = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]

    def run(*args):
        # A bounded reply: a `ctl` call with no timeout blocks forever, and the
        # kill then looks like a pass (ports/_shared/launcher-e2e.md, trap 8).
        out = subprocess.run(
            [ctl, "--socket", sock, "--timeout", "30", *args],
            text=True,
            capture_output=True,
        )
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=4):
        run("wait", str(ticks))

    def slots():
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"no menu is open: {screen}")
        return screen["slots"]

    def find(item):
        for slot in slots():
            if slot.get("item") == item:
                return slot["slot"]
        raise SystemExit(f"missing ingredient {item} in the inventory")

    def result():
        """The result slot's stack, or None: an empty slot has `item: null`."""
        stack = [s for s in slots() if s["slot"] == 200]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def place(item, targets):
        slot = find(item)
        run("click-slot", str(slot))
        wait(1)
        for target in targets:
            run("click-slot", str(target), "right")
            wait(1)
        run("click-slot", str(slot))
        wait(2)

    def setup(items):
        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        # Replace the table so its block entity, and therefore the crafting
        # grid, is fresh for this case.
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        # The caller's teleport can be swallowed while the inventory screen is
        # still closing; a server `/tp` moves the player even then.
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, count in items:
            run("give", item, str(count))
        wait(3)
        reply = run("interact", x, y, z)
        print("debug interact:", reply)
        wait(5)
        # A menu is a client screen, so it can take a tick to appear; poll the
        # screen rather than assuming the first reply has slots.
        screen = {}
        for _ in range(10):
            screen = run("screen")
            if "slots" in screen:
                return
            wait(2)
        raise SystemExit(f"the crafting table did not open a menu: {screen}")

    def counts():
        return run("inventory").get("counts", {})

    failures = []

    def expect(label, items, placements, want_item, want_count, consume=None):
        setup(items)
        for item, targets in placements:
            place(item, targets)
        got = result()
        print(f"{label} ->", json.dumps(got))
        if not got or got.get("item") != want_item or got.get("count") != want_count:
            failures.append(f"{label}: expected {want_count} {want_item}, got {got}")
            return
        run("click-slot", "200", "shift")
        wait(3)
        run("close")
        wait(3)
        got_counts = counts()
        print("  inventory after taking it ->", json.dumps(got_counts))
        if got_counts.get(want_item, 0) != want_count:
            failures.append(
                f"{label}: the inventory holds {got_counts.get(want_item, 0)} {want_item}, "
                f"expected {want_count}"
            )
        for item in consume or []:
            if got_counts.get(item, 0) != 0:
                failures.append(
                    f"{label}: {got_counts.get(item, 0)} {item} left, so the grid was not consumed"
                )

    def expect_empty(label, items, placements):
        setup(items)
        for item, targets in placements:
            place(item, targets)
        got = result()
        print(f"{label} ->", json.dumps(got))
        if got is not None:
            failures.append(f"{label}: control crafted {got.get('count')} {got.get('item')}")

    def smith_setup(items):
        try:
            run("close")
        except SystemExit:
            pass
        wait(5)
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:smithing_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, count in items:
            run("give", item, str(count))
        wait(3)
        run("interact", x, y, z)
        wait(5)
        for _ in range(10):
            if "slots" in run("screen"):
                return
            wait(2)
        raise SystemExit("the smithing table did not open a menu")

    def smith_result():
        stack = [s for s in slots() if s["slot"] == 650]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def smith_recipe(label, template, base, addition, want):
        smith_setup([(template, 1), (base, 1), (addition, 1)])
        place(template, ["600"])
        place(base, ["601"])
        place(addition, ["602"])
        got = smith_result()
        print(f"{label} ->", json.dumps(got))
        if want is None:
            if got is not None:
                failures.append(f"{label}: control crafted {got.get('count')} {got.get('item')}")
            return
        if not got or got.get("item") != want[0] or got.get("count") != want[1]:
            failures.append(f"{label}: expected {want[1]} {want[0]}, got {got}")
            return
        run("click-slot", "650")
        wait(3)
        run("close")
        wait(3)
        got_counts = counts()
        print("  inventory after taking it ->", json.dumps(got_counts))
        if got_counts.get(want[0], 0) != want[1]:
            failures.append(f"{label}: the inventory holds {got_counts.get(want[0], 0)} {want[0]}, expected {want[1]}")
        for item in (template, base, addition):
            if got_counts.get(item, 0) != 0:
                failures.append(f"{label}: {got_counts.get(item, 0)} {item} left, so the smithing inputs were not consumed")

    def smith_expect(label, template, want):
        smith_recipe(label, template, "bhc:blue_heart_canister", "minecraft:totem_of_undying", want)

    expect(
        "4 iron + 1 bone (canister.json)",
        [("minecraft:iron_ingot", 4), ("minecraft:bone", 1)],
        [("minecraft:iron_ingot", IRON_SLOTS), ("minecraft:bone", BONE_SLOT)],
        "bhc:canister",
        1,
        consume=["minecraft:iron_ingot", "minecraft:bone"],
    )
    expect_empty(
        "the same ingredients in a pattern the recipe does not declare",
        [("minecraft:iron_ingot", 4), ("minecraft:bone", 1)],
        [("minecraft:iron_ingot", WRONG_IRON_SLOTS), ("minecraft:bone", BONE_SLOT)],
    )
    expect_empty(
        "8 iron around a miniature heart (the recipe needs melted hearts)",
        [("minecraft:iron_ingot", 8), ("bhc:red_heart", 1)],
        [("minecraft:iron_ingot", RING), ("bhc:red_heart", CENTRE)],
    )

    for case in chain_cases():
        expect(
            case["label"],
            case["items"],
            case["place"],
            case["want"][0],
            case["want"][1],
            consume=case["consume"],
        )

    expect_empty(
        "7 melted hearts + 1 heart (the recipe needs all eight)",
        [("bhc:red_heart_melted", 7), ("bhc:red_heart", 1)],
        [("bhc:red_heart_melted", RING[:7]), ("bhc:red_heart", CENTRE)],
    )

    for case in conversion_cases():
        expect(
            case["label"],
            case["items"],
            case["place"],
            case["want"][0],
            case["want"][1],
            consume=case["consume"],
        )

    for case in coloured_cases():
        expect(
            case["label"],
            case["items"],
            case["place"],
            case["want"][0],
            case["want"][1],
            consume=case["consume"],
        )

    for case in patch_cases():
        expect(
            case["label"],
            case["items"],
            case["place"],
            case["want"][0],
            case["want"][1],
            consume=case["consume"],
        )

    expect(
        "soul_heart_crystal.json: 4 echo shard + amethyst shard + blue/green/red/yellow hearts (#R#/YAG/#B#)",
        [
            ("minecraft:echo_shard", 4),
            ("minecraft:amethyst_shard", 1),
            ("bhc:blue_heart", 1),
            ("bhc:green_heart", 1),
            ("bhc:red_heart", 1),
            ("bhc:yellow_heart", 1),
        ],
        [
            ("minecraft:echo_shard", ["100", "102", "106", "108"]),
            ("bhc:red_heart", ["101"]),
            ("bhc:yellow_heart", ["103"]),
            ("minecraft:amethyst_shard", CENTRE),
            ("bhc:green_heart", ["105"]),
            ("bhc:blue_heart", ["107"]),
        ],
        "bhc:soul_heart_crystal",
        1,
        consume=[
            "minecraft:echo_shard",
            "minecraft:amethyst_shard",
            "bhc:blue_heart",
            "bhc:green_heart",
            "bhc:red_heart",
            "bhc:yellow_heart",
        ],
    )

    expect(
        "enchanted_golden_apple.json: 8 gold blocks (#c:storage_blocks/gold) around an apple",
        [("minecraft:gold_block", 8), ("minecraft:apple", 1)],
        [("minecraft:gold_block", RING), ("minecraft:apple", CENTRE)],
        "minecraft:enchanted_golden_apple",
        1,
        consume=["minecraft:gold_block", "minecraft:apple"],
    )

    expect_empty(
        "red canister without its wither bone (canister + red heart + relic apple)",
        [("bhc:canister", 1), ("bhc:red_heart", 1), ("bhc:relic_apple", 1)],
        [("bhc:canister", ["100"]), ("bhc:red_heart", ["101"]), ("bhc:relic_apple", ["102"])],
    )

    smith_expect(
        "soul_heart_canister_smithing: red heart template (#c:hearts) + blue canister + totem",
        "bhc:red_heart",
        ("bhc:soul_heart_canister", 1),
    )
    smith_expect(
        "soul smithing with a stick template (the template must be a #c:hearts heart)",
        "minecraft:stick",
        None,
    )

    # The two amulet recipes (0.2.12): the plain amulet uses the jar's shaped
    # pattern with #c:glass_blocks/colorless, #c:hearts and #c:strings; the soul
    # amulet is shapeless (heart_amulet + soul_heart_crystal).
    expect(
        "heart_amulet.json: 3 glass (#c:glass_blocks/colorless), 2 string (#c:strings) and a heart (#c:hearts)",
        [
            ("minecraft:glass", 3),
            ("minecraft:string", 2),
            ("bhc:red_heart", 1),
        ],
        [
            ("minecraft:glass", ["103", "105", "107"]),
            ("minecraft:string", ["100", "102"]),
            ("bhc:red_heart", ["104"]),
        ],
        "bhc:heart_amulet",
        1,
        consume=["minecraft:glass", "minecraft:string", "bhc:red_heart"],
    )
    expect(
        "soul_heart_amulet.json: heart_amulet + soul_heart_crystal (shapeless)",
        [("bhc:heart_amulet", 1), ("bhc:soul_heart_crystal", 1)],
        [("bhc:heart_amulet", ["100"]), ("bhc:soul_heart_crystal", ["101"])],
        "bhc:soul_heart_amulet",
        1,
        consume=["bhc:heart_amulet", "bhc:soul_heart_crystal"],
    )
    expect_empty(
        "a lone heart_amulet has no soul amulet recipe",
        [("bhc:heart_amulet", 1)],
        [("bhc:heart_amulet", ["100"])],
    )

    # Heartpulse belts (0.2.13): the red belt is the jar's shaped
    # LLL/SRS/LLL recipe (L = #c:leathers, supplied by the port as
    # minecraft:leather; S = #c:strings; R = bhc:red_heart_canister); the
    # other three are the jar's smithing_transform recipes (template = the
    # previous belt, base = the previous colour's canister, addition = the
    # next colour's canister).
    BELT_LEATHER_SLOTS = ["100", "101", "102", "106", "107", "108"]
    expect(
        "red_heartpulse_belt.json: 6 leather (#c:leathers), 2 string (#c:strings) and a red heart canister",
        [
            ("minecraft:leather", 6),
            ("minecraft:string", 2),
            ("bhc:red_heart_canister", 1),
        ],
        [
            ("minecraft:leather", BELT_LEATHER_SLOTS),
            ("minecraft:string", ["103", "105"]),
            ("bhc:red_heart_canister", ["104"]),
        ],
        "bhc:red_heartpulse_belt",
        1,
        consume=["minecraft:leather", "minecraft:string", "bhc:red_heart_canister"],
    )
    expect_empty(
        "red belt pattern with a stick in place of the red heart canister",
        [("minecraft:leather", 6), ("minecraft:string", 2), ("minecraft:stick", 1)],
        [
            ("minecraft:leather", BELT_LEATHER_SLOTS),
            ("minecraft:string", ["103", "105"]),
            ("minecraft:stick", ["104"]),
        ],
    )
    smith_recipe(
        "yellow_heartpulse_belt_smithing: red belt template + red canister + yellow canister",
        "bhc:red_heartpulse_belt",
        "bhc:red_heart_canister",
        "bhc:yellow_heart_canister",
        ("bhc:yellow_heartpulse_belt", 1),
    )
    smith_recipe(
        "green_heartpulse_belt_smithing: yellow belt template + yellow canister + green canister",
        "bhc:yellow_heartpulse_belt",
        "bhc:yellow_heart_canister",
        "bhc:green_heart_canister",
        ("bhc:green_heartpulse_belt", 1),
    )
    smith_recipe(
        "blue_heartpulse_belt_smithing: green belt template + green canister + blue canister",
        "bhc:green_heartpulse_belt",
        "bhc:green_heart_canister",
        "bhc:blue_heart_canister",
        ("bhc:blue_heartpulse_belt", 1),
    )
    smith_recipe(
        "belt smithing with a stick template crafts nothing",
        "minecraft:stick",
        "bhc:red_heart_canister",
        "bhc:yellow_heart_canister",
        None,
    )

    # Leave one crafted canister in the inventory: every case above starts with
    # `clear @s`, and the caller asserts that the *crafted* item raises max
    # health, so the last grid must be the real recipe again.
    expect(
        "4 iron + 1 bone again, left in the inventory",
        [("minecraft:iron_ingot", 4), ("minecraft:bone", 1)],
        [("minecraft:iron_ingot", IRON_SLOTS), ("minecraft:bone", BONE_SLOT)],
        "bhc:canister",
        1,
        consume=["minecraft:iron_ingot", "minecraft:bone"],
    )

    run("close")
    wait(3)
    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        raise SystemExit(1)
    print(
        "recipe PASS: the carried canister recipe crafts exactly one bhc:canister "
        "from 4 iron + 1 bone and consumes them, the same ingredients in another "
        "pattern craft nothing, 8 iron around a heart craft nothing, all four heart "
        "recipes craft one heart of their colour from eight of their melted hearts "
        "plus any #c:hearts heart (and seven melteds craft nothing), and all six "
        "tier recipes trade nine lower melted hearts for one higher and one higher "
        "for nine lower, both relic_apple patterns, the wither_bone chain and "
        "the four coloured canister steps (red without its wither bone crafts "
        "nothing), and the soul smithing from a blue canister + totem with a "
        "heart template (a stick template crafts nothing), and all four heart-patch "
        "recipes (wool + string + heart), the soul heart crystal, and the "
        "enchanted golden apple (8 gold blocks around an apple), "
        "and the red heartpulse belt (6 leather + 2 string + a red canister, a "
        "stick in place of the canister crafting nothing) plus the three belt "
        "smithing upgrades (red->yellow, yellow->green, green->blue; a stick "
        "template crafting nothing) "
        "(echo shards + amethyst + the four hearts) — every case "
        "consuming its grid/inputs"
    )


if __name__ == "__main__":
    main()
