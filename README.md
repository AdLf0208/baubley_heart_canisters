# Baubley Heart Canisters — Horizon port (SDK format, 0.2.12)

A clean-room Rust rewrite of
[Baubley Heart Canisters 1.21.1-1.4.3](https://github.com/Traverse-Joe/Baubley-Heart-Canisters)
(MIT) for Horizon, targeted at Minecraft 26.4.1. It is one flat SDK package (mod API `0.2`) at the
SDK build `ee172b7b26ebc080a62d0914363e5e3c4de68c84` / horizon-mixins
`4b21053b491513f3991272cca1898e39889de06c`.

Carried heart canisters raise the carrier's max health: **2 health points per canister**, with
each colour capped by `heart_stack_size` (default 10). The bonus is applied through the
`bhc:extra_health` max-health modifier and synced to the client. It is saved with the player, so
loading a world changes no health, and checked every player tick, so a respawn gets it back. `config/bhc.conf` holds the cap. The
optional starting-health tweak (off by default) sets the max-health base itself:
`allow_starting_health_tweaks` + `starting_health` (default 20) — canister bonuses then add
on top of that base.

The miniature hearts drop from mobs through `loot_drops` with upstream's default
entities/chances (red from hostile mobs at 15 %, yellow from bosses, green from the dragon, blue
from the warden), configurable per-colour chance, amount and an on/off switch; the world's
`/gamerule mob_drops` is honoured too, because the engine still dispatches the hook after it has
cleared the loot table; and they are
**eaten over 30 ticks** by one `ItemPart` on the four hearts, healing the tier's upstream amount
(red 20, yellow 40, green 60, blue 80 health points, clamped to max health), consuming one
unless the player is creative, and never granting permanent max health. `heart_eating` and the
four `*_heart_heal` keys tune it.

The melted-heart chain is carried too: smelting a miniature heart gives its melted heart (100/200/
300/400 ticks by tier, with the jar's experience), nine melted hearts of one tier craft one of the
next tier up and one higher crafts nine lower, and eight of a tier's melted hearts plus any heart
(`#c:hearts`) craft that tier's miniature heart again — so a heart can be remade instead of only
found. Every carried recipe is crafted, smelted or smithed in a real game by the e2e.

The coloured canisters are crafted too (0.2.4): an empty canister + a miniature heart + a relic
apple + a wither bone crafts the red canister, and each next tier builds on the previous canister
(yellow with an enchanted golden apple, green with a nether star and a shulker shell, blue with a
netherite block and an amethyst shard); a heart template, the blue canister and a totem of undying
smith into the soul canister. The relic apple carries its own recipes (both crosses of diamond and
emerald around an apple) and the wither bone crafts from three bones and a wither skeleton skull
(and back into six bone meal); eight gold blocks (`#c:storage_blocks/gold`) around an apple craft
the enchanted golden apple (0.2.11). The soul heart crystal (0.2.9) crafts from four echo shards, an
amethyst shard and the four miniature hearts; upstream spends it on the soul amulet and the
weapons, which stay unported. Heart patches (0.2.8) heal instantly per colour (2/6/10/20),
take one damage point and a 5/10/20/30-second cooldown per use, and break at their durability
(20/25/30/50 uses); they craft from wool, string and the tier's heart. Wither skeletons also
drop a wither bone and wardens an echo
shard at configurable rates (`bone_drop_rate` 0.18, `echo_shard_drop_rate` 0.5 by default,
0.2.7). Eating the relic apple is ported too (0.2.5): over a 32-tick food
chew it heals 20, consumes one unless creative, applies Resistance II, Strength II and Haste
II for 1200 ticks, and feeds (nutrition 20 at saturation modifier 0.8, 0.2.10).

The Heart Amulet and Soul Amulet are carried too (0.2.12): the plain amulet crafts from three
glass, two string and a heart, and the soul amulet from a heart amulet plus the soul heart crystal.
Each is a real four- or five-slot item container. A right click opens it, as upstream's does: a click
on a canister moves it into the slot of its colour or back. A native build also shows the slots on
the survival inventory through Horizon's mod inventory-slot surface
(`MenusRegistrar::inventory_slot`), in place of upstream's Curios slots. While an amulet is carried, its slots are the authority
for the health bonus; otherwise the main inventory (plus off-hand) stands in for them. Heartpulse
belts, the Vitality Blade and Vigor Bow remain deferred, and the dragon's green-heart group stays
blocked on the engine's death-drop dispatch. See
[notes.md](notes.md) for the upstream behaviour with `file:line`, the pin answers, gaps, the
migration recipe and verification evidence, and
[`../_shared/upstream/bhc/FINDINGS.md`](../_shared/upstream/bhc/FINDINGS.md) for the source
analysis.

**Local-only**: the licence (MIT, rank 0) allows derivatives, but the campaign publishes nothing
without the maintainer's approval (ARCHITECTURE.md §8).

## Layout

```text
horizon-mod.toml       the manifest and the only identity (id, version, api 0.2, [native] pins)
Cargo.toml             one crate; horizon-mod-api from .horizon/sdk/ and nothing else
src/lib.rs             the one impl mod_api::Hooks: config, per-player tick, heart finish, loot,
                       register; plus the MiniHeartPart ItemPart
src/runtime.rs         the pure health/drop/heart/config core + its 41 tests (the retired
                       bundle's rules; the type was renamed and two comments added, see notes.md)
assets/bhc/            item definitions, models, textures, lang
data/bhc/              item templates, creative tab, the canister recipe and the melted-heart chain
data/c/tags/           the common tags the recipes name (`bones`, `ingots/iron`, `hearts`,
                       `wither_bones`, `nether_stars`, `gems/diamond|emerald|amethyst`,
                       `storage_blocks/netherite|gold`)
tools/e2e.sh           in-game scenario (needs a launcher-built game; default + MODE=control)
tools/craft_check.py   every carried table recipe, in a real crafting table
notes.md               behaviour, design, gaps, migration, verification
```

The delivered package is `bhc.hmod` **in this directory**, with `LICENSE` and
`LICENSE-NOTICE.md` inside it; its size and SHA-256 are recorded in
[notes.md](notes.md). `target/` is disposable.

## Commands

```sh
# from the campaign root: the lease only; it does not cd into the port
ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step test \
    -- bash -c 'cd ports/bhc && CARGO_INCREMENTAL=0 cargo test --offline'
ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step lint \
    -- bash -c 'cd ports/bhc && cargo fmt --check &&
        CARGO_INCREMENTAL=0 cargo clippy --all-targets --offline -- -D warnings'
ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step build \
    -- bash -c 'cd ports/bhc && rm -f Cargo.lock && cargo horizon-mod build'
ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step check \
    -- bash -c 'cd ports/bhc && cargo horizon-mod check bhc.hmod &&
        cargo horizon-mod fits bhc.hmod --build nightly'
```

`cargo horizon-mod` fetches the pinned SDK into `.horizon/sdk/` (gitignored, never packed) and
packs the `.hmod`; it does not compile against the game — that is
`horizon-launcher native-build . --instance <instance> --trust-native-code`. `rm -f Cargo.lock`
before the build: a lock written by `cargo test` would be packed and change the bytes.

The in-game scenario is `tools/e2e.sh`, run with `GAME=<launcher-built horizon-client>`: the
default leg proves the canister health table (20→22→24→26→24→40→20), that 24 survives a respawn
and a relaunch, the mob-drop differential (a zombie drops the configured hearts, a cow none), the
furnace (a red heart becomes a melted heart at 100 ticks and not before, the other tiers at
200/300/400, a stick never smelts), every table recipe in `tools/craft_check.py` (the canister, the
four heart recipes with a different colour in the centre, the six tier conversions, both relic
apple patterns, the wither bone chain, the four coloured canister steps and the soul smithing,
and the negatives), and the eat table (a red heart heals exactly 20 and is consumed, a stick heals
nothing, creative keeps its heart, a full-health survival use still consumes one, max health never
rises from eating). `MODE=control` runs the same item and drop assertions on the unmodified game
of the same build and must fail; `SELFTEST=1` inverts the drop assertion and must fail too.
