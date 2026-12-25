# Baubley Heart Canisters — port notes

> **Format (2026-11-18): the port is now a flat SDK `.hmod`.** Horizon retired `.hnmod` in the
> mod-API merge (#16941, launcher ≥ 0.2.70); the bundle this file described below (PR #792,
> closed by the 2026-11-18 format purge) was migrated to `horizon-mod.toml` + `Cargo.toml` +
> `src/lib.rs` (`impl mod_api::Hooks`) + `src/runtime.rs` + `assets/`/`data/` at the SDK build
> **`0a875da91dbb0fdcb7ba8c42c11341aa229af51a`** / horizon-mixins
> **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`** (the campaign pin since 2026-11-21; the
> migration itself was made at `0b14f8a`), mod API `0.2`, port version **0.2.2**. Read
> **`## Review round 3 (PR #1443, 2026-11-21)`** at the very end first — it is the current state —
> then `## Migration to the SDK format (2026-11-18, SDK 0b14f8a)`. Everything above the migration
> section is the history of the retired bundle (old pins, `mixins/`, `horizon-mixin.toml`, the
> staging ladder) and is kept as the record, not as instructions — `compatibility.json`,
> `mixins/<id>/`, `tools/horizon.py` and the `.hnmod` no longer exist.

Ported from **Baubley Heart Canisters 1.21.1-1.4.3**
(`Traverse-Joe/Baubley-Heart-Canisters`, **MIT**) for Minecraft Java 1.21.1
NeoForge. Upstream read at commit
`f71dd3e06cb6c7cdf9741725103226f6d454c5bb` (branch `1.21-neoforge`,
2026-09-30); the full extraction with `file:line` evidence is in
[`../_shared/upstream/bhc/FINDINGS.md`](../_shared/upstream/bhc/FINDINGS.md).

**LOCAL-ONLY** until the maintainer approves publishing (ARCHITECTURE.md §8).
The licence is MIT, so derivatives are allowed; publication still needs the
maintainer's approval.

Status: **slices 1–4 verified in game at the campaign pin (`0.2.3`)** — the five canister items,
the four edible miniature hearts and their mob drops, the melted-heart chain (four melted items,
four smelting recipes, six tier conversions, four heart recipes and the `c:hearts` tag), a pure
41-test core, a flat `.hmod` that the launcher compiles into `nightly-2026-11-20-0a875da`, and a
fail-capable e2e that proves every family in a real game through `horizon-ctl`: all fourteen item
ids giveable and an unknown one refused, the zombie/cow/warden drop differential, the world's
`mob_drops` rule honoured both ways, each smelting recipe at its own cooking time, every carried
table recipe crafted with its ingredients consumed (plus its negatives), the canister health table
(22/24/26/24/40/20, respawn, relaunch) and the heart heal/consume table (default `PASS` + `EXIT:0`,
control `EXIT:1`, selftest `EXIT:1`).
The green heart's dragon group is `blocked` on the engine (see `## Slice 2 in game at 0b14f8a`);
the earlier slices' retired-format record is below.

## Behaviour (slice 3): edible miniature hearts

The four miniature hearts are **consumable heals, not permanent hearts**.
`HeartType` gives each tier a `healAmount` (`HeartType.java:3-24`: red 20,
yellow 40, green 60, blue 80; soul 0) and `ItemHeart` uses `UseAnim.EAT` with
`getUseDuration` 30 ticks (`ItemHeart.java:38-52`). `finishUsingItem` calls
`entityLiving.heal(this.type.healAmount)`, shrinks the stack by one unless the
player is creative, and calls `ServerPlayer.resetSentInfo()` to force the
health sync (`ItemHeart.java:54-69`). It never touches
`Attributes.MAX_HEALTH`: the mod's only permanent-heart behaviour is the
canister/amulet formula (`HealthModifier.java:149-206`), which slice 1 already
carries. The hearts are also canister ingredients and smelt into melted hearts
(`BHCRecipeProvider.java:28-31,34-37,40`); the melted-heart chain itself is slice 4
(`## Slice 4 (0.2.3)`), and the relic apple it also needs stays deferred.

The port models the whole decision in `runtime.rs`:

| Piece | Port rule | Upstream |
|---|---|---|
| Heal amount | `Config::heart_heal(tier)`, defaults 20/40/60/80, clamped 0–1000 | `HeartType.java:4-8`, `ItemHeart.java:57` |
| Cap | `heal_health` adds the amount and clamps to the live max health | `LivingEntity.heal` |
| Consumption | one item unless the game mode is creative | `ItemHeart.java:59-61` |
| Permanent max health | never changed; `HeartUse` has no max-health field | `ItemHeart.java:55-68` (no attribute write) |
| Toggle | `heart_eating` (port addition, default true) | upstream has no switch |

The glue hooks `use_item` (API 13) and claims the click; it reads the acting
player's live max health and health (the hook swaps the acting player's state
in, guest or host, the same way the canister scan does), calls `use_heart`,
writes the new health through `PlayerMotion::set_health` (the pin's synced
health float), and shrinks the acting hand unless creative.
`MiniHeart::from_item` recognises exactly the four ids; canisters and
`bhc:canister` are not edible. When the acting player is a guest (the headless
local player included), the `server_tick` End hook resends that player's
inventory because the hub's per-tick slot diff misses an in-use decrement
(the akashictome finding at this pin).

**Deviation — instant use, not a 30-tick chew.** Upstream's effect runs in
`finishUsingItem` after a 30-tick `EAT` use (`ItemHeart.java:38-52,55-69`).
The pin's hook catalog (108 hooks at `c9d474d`) has neither `use_duration` nor
`living_entity_use_item_finish` (API 90 is later); the same gap is recorded for
solcarrot in [`../_shared/hook-feasibility.md`](../_shared/hook-feasibility.md).
The port therefore applies the heal on the `use_item` start and claims the
swing. The amount, the creative rule and the consumption are upstream's, but
there is no 1.5 s eating animation. Because the effect is immediate, the
solcarrot `player_tick` completion sampler (and its 0-tick blind spot) is not
used.

## Behaviour (slice 2): mob-drop miniature hearts

Upstream adds miniature hearts in `LivingDropsEvent` through
`DropHandler.onEntityDrop` and `getEntityDrops`: for each of red, yellow,
green and blue it rolls every entry of the `drops.json` map whose entity name
or category matches the dead mob, and adds one `new ItemStack(heart)` per
successful roll (`DropHandler.java:32-52,58-65,67-112,114-119`). The shipped
`drops.json` defaults are red from `hostile` at 15 %, yellow from `boss` at
100 %, green from `dragon` at 100 % and blue from `minecraft:warden` at 100 %
(`BaubleyHeartCanisters.java:52-82`, defaults `:75-78`).

The port reproduces those four default entries through the `loot_drops` hook
(`API 75`). The pin names the dead mob by kind, so the glue reads its entity
type's category (`monster`, `creature`, ...) and the pure core maps:

| Heart | Upstream entry | Port rule | Default chance |
|---|---|---|---|
| `bhc:red_heart` | `"hostile"` 0.15 | category `monster`, except the wither and the dragon; the warden still counts | 0.15 |
| `bhc:yellow_heart` | `"boss"` 1.0 | the boss set minus the dragon: wither and warden | 1.0 |
| `bhc:green_heart` | `"dragon"` 1.0 | `minecraft:ender_dragon` | 1.0 |
| `bhc:blue_heart` | `"minecraft:warden"` 1.0 | `minecraft:warden` | 1.0 |

The warden therefore matches red, yellow and blue, exactly as upstream's
separate entries do (`DropHandler.java:85-109`). Upstream's chance test is
`(int)(chance * 100)` and `random.nextInt(100) < percent`
(`DropHandler.java:114-119`); the port's `roll` takes the 0..100 draw as an
argument, so unit tests inject it. One successful entry adds one stack of
`heart_drop_amount` (upstream's `new ItemStack(heart)` is count 1).

The hook is filtered to a real mob death: `entity` names the mob, `used` is
false (shearing/brushing excluded) and `table` is non-empty (a block break
names no entity; a leashed mob's lead drop has no table). Block loot is never
touched. A missing entity-type entry yields an empty category and therefore
no configured group.

## Behaviour (slice 1)

- **Items**: `bhc:red_heart_canister`, `bhc:yellow_heart_canister`,
  `bhc:green_heart_canister`, `bhc:blue_heart_canister`,
  `bhc:soul_heart_canister`, plus the empty `bhc:canister`.
- **Carried count**: every canister stack in the player's main inventory and
  off hand is counted, per colour.
- **Bonus**: `2 × Σ min(count(colour), heart_stack_size)` health points, added
  through the `bhc:extra_health` `minecraft:max_health` modifier. All five
  colours count, including soul (upstream's soul amulet has a soul slot and
  `getHeartCount` sums every slot).
- **Health on change**: current health keeps its gap below max, exactly as
  upstream's `updatePlayerHealth`: a gain heals by the max-health delta, a loss
  hurts by it, clamped to `0..new_max`.
- **Reapply**: the modifier is refreshed on every player tick, so a respawn or
  dimension change re-applies it; the inventory is authoritative, so no file is
  needed.
- **Sync**: `PlayerMotion::set_modifier` feeds the pin's dirty-attribute sync
  (`take_dirty`/`lan/attributes`), and `set_health` writes the synced health
  float.

## Upstream semantics (`1.21.1-1.4.3`)

| Behaviour | Evidence |
|---|---|
| Five canister items, one per `HeartType` | `RegistryHandler.java:40-44` |
| Canister stack size = `heartStackSize` (default 10, range 0–99) | `BaseHeartCanister.java:10-13`, `ConfigHandler.java:27-29` |
| Plain amulet stores 4 colours; soul amulet stores 5 | `HeartAmuletContainer.java:11,17-21`, `SoulHeartAmuletContainer.java:11,17-21` |
| Canisters live in the amulet's `bhc:hearts` component | `RegistryHandler.java:87`, `InventoryUtil.java:10-12` |
| Bonus = `getHeartCount × 2` health points | `HealthModifier.java:161,184-206` |
| Modifier id `bhc:extra_health`, `ADD_VALUE` | `HealthModifier.java:19,171` |
| Health keeps the gap below max; ≤ 0 kills | `HealthModifier.java:155,172-181` |
| Sync forced with `resetSentInfo()` | `HealthModifier.java:175-177` |
| Equip/unequip path is Curios, not inventory | `ItemHeartAmulet.java:61-81`, `ItemSoulHeartAmulet.java:59-77` |
| Tier `healAmount`/`multiplier` are for eating hearts/belts, not canisters | `HeartType.java:3-24`, `ItemHeart.java:55-68` |
| Edible miniature hearts heal 20/40/60/80 by tier | `HeartType.java:4-8`, `ItemHeart.java:57` |
| Eating consumes one unless creative; no max-health write | `ItemHeart.java:57-65` |
| A heart's use is `EAT` for 30 ticks | `ItemHeart.java:38-52` |
| Heart recipes need the deferred melted hearts | `BHCRecipeProvider.java:28-31,40` |
| Optional starting-health base tweak (default off) | `ConfigHandler.java:73-86`, `StartingHealthHandler.java:16-22` |
| Empty `canister` recipe: iron + bones | `BHCRecipeProvider.java:62-63` |
| Creative tab `itemGroup.bhcTab` | `RegistryHandler.java:85`, `en_us.json` |
| Item names/textures/models are the MIT repository's own | `assets/bhc/lang/en_us.json`, `assets/bhc/textures/item/*_heart_canister.png`, `*_heart.png` |
| Four miniature heart items | `RegistryHandler.java:32-35` |
| Mobs drop hearts in `LivingDropsEvent` | `DropHandler.java:32-52` |
| Drop types are red/yellow/green/blue | `DropHandler.java:58-65` |
| Entity-name/category matching (`passive`, `hostile`, `boss`, `dragon`) | `DropHandler.java:67-112` |
| Default `drops.json` entries: red hostile 0.15, yellow boss 1.0, green dragon 1.0, blue warden 1.0 | `BaubleyHeartCanisters.java:52-82` (`:75-78`) |
| Chance is a truncated percent roll, one heart per hit | `DropHandler.java:114-119` |
| `drops.json` lives at `config/bhc/drops.json` | `BaubleyHeartCanisters.java:54-60` |

## Config (`config/bhc.conf`)

A missing file is written with the defaults:

```
# Baubley Heart Canisters (Horizon) — server settings.
# Maximum canisters of one colour that count, and the canister stack size upstream used.
heart_stack_size = 10
# Miniature hearts mobs drop (upstream's drops.json defaults).
# The world's /gamerule mob_drops must be on as well.
mob_drops = true
heart_drop_amount = 1
red_heart_drop_chance = 0.15
yellow_heart_drop_chance = 1
green_heart_drop_chance = 1
blue_heart_drop_chance = 1
# Miniature hearts: eating heals these health points (upstream's HeartType).
heart_eating = true
red_heart_heal = 20
yellow_heart_heal = 40
green_heart_heal = 60
blue_heart_heal = 80
```

`heart_stack_size` is upstream's stack size and per-colour cap (clamped
0–99). `mob_drops` enables/disables slice 2's drop table; upstream has no such
switch (it is a port addition so a server can turn the table off, and the
control run uses it). It is **one of two switches**: the world's
`/gamerule mob_drops` (on by default) is applied by the engine and is read by
the hook as well, because the engine still dispatches `loot_drops` when the rule
is off (see `## Review round 3`). `heart_drop_amount` is clamped 0–64 (upstream always
drops one). The four chances are clamped 0–1 and default to upstream's
`drops.json` values (`BaubleyHeartCanisters.java:75-78`); a missing or invalid
value keeps the default. `heart_eating` is a port switch; the four
`*_heart_heal` values default to `HeartType`'s 20/40/60/80 and are clamped
0–1000. Everything is read at `server_about_to_start`.

The item's declared stack size is the upstream default 10 (content is static);
a config value above 10 raises the health cap but not the item's stack limit
(recorded deviation). The full `drops.json` entity/category table is not
exposed: slice 2 carries upstream's shipped default entries, with config
chances and amount (documented subset).

## Hooks (pin `c9d474d`)

| Hook | Helper | What it does |
|---|---|---|
| `server_about_to_start` (v1, API 44) | `about.rs` | Read/create `config/bhc.conf`. |
| `player_tick` (v1, API 31) | `player.rs` | Scan the acting player's inventory/off hand, apply the modifier, keep health's gap. |
| `use_item` (v1, API 13) | `use_item.rs` | A right click with a miniature heart heals the acting player by its tier amount and consumes one unless creative. |
| `server_tick` (v1, API 4) | `server_tick.rs` | End of a running server tick: resend a guest's inventory after a heart use decremented the acting hand. |
| `loot_drops` (v1, API 75) | `loot.rs` | On a mob death's rolled loot, add the configured miniature hearts that match its drop group. |

The acting player comes from `native_acting_player()`. A LAN guest's inventory
is read from the hub's guest record (`game.lan`); the host's is `game.inventory`
plus `game.offhand`. Embedded tests run as `game::bhc::tests`.

## Content (`.hmod`)

No ATM10 jar was carried; everything comes from the **MIT upstream repository**:

- `data/bhc/horizon/item/*.json`: five canisters on the `minecraft:stick`
  template with `max_stack_size: 10`, the four miniature hearts and `canister`
  on the stick template.
- `assets/bhc/items/*.json` + `models/item/*.json` (parent
  `minecraft:item/generated`) and the real 16×16 upstream textures, including
  `*_heart.png`. Nothing was invented.
- `assets/bhc/lang/en_us.json`: the ten item names and `itemGroup.bhcTab`.
- `data/bhc/horizon/creative_tab/canisters.json`: the ten items.
- `data/bhc/recipe/canister.json`: upstream's vanilla-only empty-canister
  recipe (` I / I#I / I `, `#c:bones`, `#c:ingots/iron`), with
  `data/c/tags/item/bones.json` and `.../ingots/iron.json` supplied (26.3 ships
  no `c:` tags).

The four miniature hearts stay plain stick-template items (no
`food`/`consumable` component): the native `use_item` hook owns the heal, so
the vanilla food path never runs and a full-hunger player can still use one.
Upstream's heart recipes are carried since 0.2.3 together with the four
`*_heart_melted` items (`BHCRecipeProvider.java:28-31,40`; see `## Slice 4`).

## Deviations and gaps

1. **Inventory scan instead of Curios.** Upstream grants the bonus only while a
   Heart Amulet is equipped (`ItemHeartAmulet.java:61-81`). With Curios and the
   amulet deferred, the port's main-inventory/off-hand scan stands in for the
   amulet's colour slots. A player can therefore carry all five colours at once
   (the soul amulet's five slots) rather than needing an amulet.
2. **Soul canisters count.** `getHeartCount` sums every stored canister,
   including the soul slot, so soul contributes 2 health each. `HeartType`'s
   `SOUL(0,0)` values describe the edible soul heart/belt, not the canister.
3. **No explicit kill on a lethal removal.** Upstream calls `player.kill()`
   when the new health would be ≤ 0 (`HealthModifier.java:178-181`); the port
   clamps to 0 and lets the game's health/death path handle it. Not exercised
   by the e2e.
4. **Config stack size is static in content.** `heart_stack_size` above 10
   raises the health cap but cannot raise the item's content-declared
   `max_stack_size`.
5. **Deferred**: Curios slots, Heart Amulet/Soul Amulet and their GUI,
   heart patches, Heartpulse belts, Vitality Blade/Vigor Bow, the relic
   apple/wither bone items and the coloured canister recipes that need them,
   and the starting-health base tweak. The empty `canister` recipe is carried.
   (The melted-heart chain was deferred here through 0.2.2 and is ported in
   0.2.3 — see `## Slice 4`.)
6. **No persistence file.** The inventory is the source of truth; unlike
   solcarrot's history, nothing needs a world file. The modifier is transient
   and re-applied every tick.
7. **No client tooltip** for the canister's contribution; upstream shows the
   amulet's total on shift (`ItemHeartAmulet.java:54-58`).
8. **Mob-drop table is a documented subset.** Upstream's
   `config/bhc/drops.json` is a free-form heart-type → entity/category → chance
   map (`BHCConfig.java:8-22`, `DropHandler.java:67-112`). Slice 2 fixes the
   four shipped default entries (red `hostile`, yellow `boss`, green `dragon`,
   blue `minecraft:warden`) and exposes their chances plus a shared amount and
   an on/off switch. A pack cannot add a new mob to an entry without a code
   change. Upstream's extra wither-bone/echo-shard drops
   (`DropHandler.java:37-47`) are separate items and stay out of this slice.
9. **Category via the entity-type table.** Upstream uses `instanceof Monster`
   and the `c:bosses` entity tag. The pin's hook names only the kind, so the
   glue reads the 26.3 entity type's `category` and the pure core treats the
   wither/warden as bosses and the ender dragon separately. This matches the
   `c:bosses` set at 1.21.1 and the `Monster` hierarchy at the pin; a modded
   mob outside `monster` is treated as passive, as upstream's `instanceof
   Monster` would.
10. **Instant heart use, not a 30-tick chew.** Upstream's hearts are `EAT`
    uses of 30 ticks and heal in `finishUsingItem`
    (`ItemHeart.java:38-52,55-69`). The pin has no `use_duration` and no
    finished-use hook in its 108-hook catalog (`living_entity_use_item_finish`
    is API 90, later; see [`../_shared/hook-feasibility.md`](../_shared/hook-feasibility.md)),
    so the port heals on the `use_item` start and claims the swing. The amount,
    the creative rule and the consumption are upstream's; the eating animation
    and its 1.5 s duration are not reproduced. Because the effect is
    immediate, the solcarrot-style `player_tick` completion sampler is not
    used, and its 0-tick blind spot does not apply.

## Verification

Commands run in `ports/bhc` on 2026-11-04/05 (pin `c9d474dd…`, mixins
`d9c83d7`). `HORIZON_MIXINS=<campaign>/horizon-mixins` and
`--horizon <campaign>/horizon` are passed because the template defaults point
inside `ports/`, where the checkouts are not.

| Command | Evidence |
|---|---|
| `cargo fmt --all --check` | exit 0 (`target/bhc-slice3-fmt.log`) |
| `cargo test --locked --offline` | exit 0; `test result: ok. 39 passed; 0 failed` (`target/bhc-slice3-cargo-test.log`) |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0, **0 warnings** (`target/bhc-slice3-clippy.log`) |
| `python3 tools/horizon.py stage --horizon …` | exit 0; 2 modules, **5 injections**: `server_about_to_start`, `server_tick`, `player_tick`, `use_item`, `loot_drops` (confirmed in `target/mixins/plan.json` before cleanup; the staged tree is in `target/bhc-slice3-stage-final.log`) |
| `python3 tools/horizon.py check --horizon …` | `cargo_exit: 0`; `grep -c warning: target/horizon-check.log` → **0** (`target/bhc-slice3-check-final.log`) |
| `python3 tools/horizon.py test --horizon …` | `cargo_exit: 0`; `test result: ok. 39 passed; 0 failed; 0 ignored; 531 filtered out`; **0 warnings** (`target/bhc-slice3-test-final.log`) |
| `python3 tools/horizon.py build --horizon …` | the fast client the e2e ran is the slice-3 build at 01:12 (`target/horizon-cargo/fast/horizon-client`, 81,639,888 B); after the warning-only `Config::default` refactor (same 20/40/60/80 values) the final fast rebuild was attempted repeatedly but killed by the saturated machine (load ~42, 15 rustc; `target/bhc-slice3-build-final.log`), while the final source's `check` is **0 warnings** and `test` **39 passed** |
| `horizon-ctl` fast build | existing `target/horizon-cargo/fast/horizon-ctl` (4,812,176 B, slice-2 build; the control tool does not carry the port code) |
| `tools/e2e.sh` (default) | **exit 0, `PASS`** (`target/bhc-slice3-e2e-default.log`) |
| `MODE=control tools/e2e.sh` | **exit 0, `CONTROL PASS`** (`target/bhc-slice3-e2e-control.log`) |
| `horizon-mod build` / `check` | exit 0; delivered `content/bhc.hmod`, **13,844 B**, SHA-256 `f82f21da110a03e848e8131268075295733d007795bb990561cc6ad0ee15c2bb`, 46 files, unsigned, `"kind":"mod"` (`target/bhc-slice3-hmod-build.log`, `...-check.log`) |
| `ports/tools/clean-targets.sh` | exit 0; staged sources / incremental caches removed, **70 G free**; sources, notes, the `.hmod` and the fast binary kept (`target/bhc-slice3-clean.log`) |

The default in-game run printed (from `target/bhc-slice3-e2e-default.log`):

```
default: mob_drops=true, heart_eating=true, chance=1.0, amount=2
max health 20 (baseline)
zombie dropped 2 red hearts (configured amount 2)
cow dropped 0 hearts (no configured group)
giveable: bhc:canister
giveable: bhc:red_heart
giveable: bhc:yellow_heart
giveable: bhc:green_heart
giveable: bhc:blue_heart
giveable: bhc:red_heart_canister
giveable: bhc:yellow_heart_canister
giveable: bhc:green_heart_canister
giveable: bhc:blue_heart_canister
giveable: bhc:soul_heart_canister
max health 20 (all items cleared again)
max health 20 (64 sticks change nothing)
max health 22 (one red canister (+1 heart))
max health 24 (two red canisters (+2 hearts))
max health 26 (two red + one blue (+3 hearts))
max health 24 (blue removed (+2 hearts left))
max health 40 (12 red capped at 10 canisters (+20 hearts))
max health 20 (all canisters removed)
max health 24 (two red again)
max health 24 (bonus re-applied after respawn)
max health 24 (bonus re-applied after relaunch)
health 24 (creative baseline at full health)
health 24 (creative full health unchanged)
creative: heart count stayed 2
max health 40 (12 red capped at 10 (+20 hearts))
health 40 (canisters filled the new health)
health 16 (damaged to 16)
health 36 (red heart heals 20 (16 -> 36))
max health 40 (max health unchanged by eating)
health 24 (damaged to 24 again)
health 24 (a stick heals nothing)
health 40 (a red heart caps at 40)
health 40 (full health heals nothing)
full-health: the last red heart was consumed at 40/40
PASS: a zombie dropped 2 configured red hearts and a cow dropped none, 1 red 22, 2 red 24, +blue 26, -blue 24, 12 red capped at 40, clear 20, 24 survived respawn + relaunch, a red heart healed exactly 20 (16 -> 36) and was consumed, a stick healed nothing, creative kept its heart, and a full-health survival use still consumed one; max health never rose from eating
```

The control run (`heart_stack_size = 0`, `mob_drops = false`,
`heart_eating = false`) printed:

```
control: heart_stack_size=0, mob_drops=false, heart_eating=false, chance=1.0, amount=2
max health 20 (baseline)
control: the same zombie dropped 0 red hearts
cow dropped 0 hearts (no configured group)
giveable: bhc:canister
giveable: bhc:red_heart
giveable: bhc:yellow_heart
giveable: bhc:green_heart
giveable: bhc:blue_heart
giveable: bhc:red_heart_canister
giveable: bhc:yellow_heart_canister
giveable: bhc:green_heart_canister
giveable: bhc:blue_heart_canister
giveable: bhc:soul_heart_canister
max health 20 (all items cleared again)
max health 20 (64 sticks change nothing)
max health 20 (control: one red canister is off)
max health 20 (control: two red canisters are off)
max health 20 (control: a blue canister is off)
max health 20 (control: removing blue keeps 20)
health 20 (control: survival baseline)
health 2 (control: damaged to 2)
health 2 (control: a heart heals nothing)
control: heart count stayed 1
CONTROL PASS: canisters stayed at 20 max health with heart_stack_size=0, the zombie dropped no hearts with mob_drops=false, and a red heart neither healed nor was consumed with heart_eating=false
```

That is the differential: the identical canister sequence reaches 22/24/26
with the default cap and stays at 20 with the cap off, so an implementation
that ignored the config or the inventory would fail one of the two runs. The
same zombie drops 2 red hearts with chances at 100 % and `mob_drops = true`,
but 0 with `mob_drops = false`; the cow (passive, no configured group) drops
none in either run. A heart at 2/20 in survival does nothing with
`heart_eating = false` (health 2, count 1) but heals and is consumed with the
default. The 64-stick stack is the non-canister control and all ten content
item ids were `/give`-able before the health sequence.

Slice-2 drop table from the e2e:

| Scenario | Config | Observed |
|---|---|---|
| zombie (hostile) killed | `mob_drops=true`, red chance 1.0, amount 2 | 2 × `bhc:red_heart` |
| cow (passive, non-configured) killed | same | 0 hearts |
| zombie (hostile) killed | `mob_drops=false`, red chance 1.0, amount 2 | 0 hearts |

Client sync: the `ctl state` dump from the relaunched world reported
`"player":{"health":24.0,"max_health":24.0,...}`, i.e. the attribute modifier
reached the client copy (`take_dirty`/`lan/attributes`), not only the server
body.

Harness note: 26.3 renamed the gamerule to **`keep_inventory`**; the old
`keepInventory` spelling is rejected by the command, and without it the death
test drops the canisters (the first run failed exactly there and confirmed a
`bhc:red_heart_canister` item entity on the ground).

The in-game health table (default run) is recorded below:

| Action | Expected max health | Observed |
|---|---|---|
| baseline | 20 | 20 |
| 64 sticks (control) | 20 | 20 |
| 1 red canister | 22 | 22 |
| 2 red canisters | 24 | 24 |
| + 1 blue canister | 26 | 26 |
| − blue | 24 | 24 |
| 12 red (cap 10) | 40 | 40 |
| clear red | 20 | 20 |
| 2 red, death + respawn | 24 | 24 |
| quit + relaunch | 24 | 24 |

The slice-3 heart table (default run):

| Action | Expected | Observed |
|---|---|---|
| creative at 24/24, use a red heart | health 24, count stays 2 | 24, 2 |
| 12 red canisters (2 + 10) | max 40, health 40 | 40, 40 |
| 4 × instant damage (6 each) | health 16 | 16 |
| use a red heart (survival) | health 36, count 2 | 36, 2 |
| max health after eating | 40 (no permanent grant) | 40 |
| 2 × instant damage | health 24 | 24 |
| use a stick | health 24 | 24 |
| use a red heart at 24/40 | health 40, count 1 | 40, 1 |
| use a red heart at 40/40 | health 40, count 0 | 40, 0 |

## Skills used

- superpowers `test-driven-development` (slice 1's 16 tests written first;
  slice 2's 14 drop/config/classification tests written first; slice 3's 9
  heart-use/config tests written first and the red run failed on the missing
  types before implementation), `systematic-debugging` (slice 2's
  `next_int_bound` i32→u32 check; slice 3's `&mut` borrow on
  `PlayerMotion::attribute`, the headless guest's `lan_acting` guard, the
  dragon's win screen blocking `use-item`, and the `dead_code` warning on
  `MiniHeart::heal_amount`), `verification-before-completion` (every claim
  above comes from recorded command output).
- Beautiful Rust `rust-best-practices` (read from
  `ports/_shared/skills/BeautifulRust/skills/rust-best-practices/SKILL.md`):
  fmt/clippy `-D warnings`/tests clean, typed `Tier`/`Config`/`Carried`/
  `PlayerMode`/`HeartUse`, `Option` for tier lookup and the disabled switch,
  no bool parameters, `#[must_use]` on pure functions, no unused API.

## Re-pin `83ad384f` — 30-tick heart chew (2026-11-06)

Migrated to Horizon `83ad384f48d0742746d518737511882680aab5b7` / mixins
`e8cd0aa38cffef49cb2e088ef716baa107148c02` (`mixin_schema` 6, `game.rs`
`996432b9…`). This supersedes gap 10 above: the pin has API 90, so the
miniature hearts are a real 30-tick chew instead of an instant `use_item`.

- Hooks: `use_duration` (30 ticks when `heart_eating`), `use_animation` (Eat),
  `living_entity_use_item_finish` (heal + one-item `result` remainder unless
  creative). The old `use_item` injection/helper is removed, so the click is
  not claimed and the use starts.
- New-pin fix: the transient `max_health` modifier is re-applied from
  `player_respawned` as well as `player_tick`; at this pin the integrated
  server's respawn body can arrive without an acting-player record, and the
  per-tick hook alone left the player at 20 while the canisters remained.
- Tests: 41 passed (runtime, `game::bhc::tests`). `cargo check` and the client
  build are warning-free with the new hooks.
- E2E: default PASS (including 30-tick eat, creative keep, full-health
  consume) and `MODE=control` CONTROL PASS. Logs:
  `/tmp/opencode/bhc-e2e-default4.log`, `/tmp/opencode/bhc-e2e-control4.log`.
- The amulet (`native_item_container` + off-hand equipment) remains the next
  slice; this change does not implement it.

## Re-pin to Horizon `1d63e0a` and artifact rebuild (2026-11-09)

Mode A migration: the port pinned `83ad384f` and shipped only the `.hmod`; the
`.hnmod` half is new. The stamped hook catalog is byte-identical between the two
pins, so every injection, module and binding is unchanged; only the pin identity
moved.

| | Before | After |
|---|---|---|
| Horizon | `83ad384f48d0742746d518737511882680aab5b7` | **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`** |
| horizon-mixins | `e8cd0aa38cffef49cb2e088ef716baa107148c02` | **`5a64af938ec86b00d53d16a408aabc0038fb3e57`** |
| `game.rs` SHA-256 | `996432b9f7f9461fa69c90ff798daf6b89fe3795f379d7c6f401916633296463` | `64813cf4db0b9c3983d42908609bb633b9fbbc705f0c890396f940a6c7cef80f` |

### Ladder (through `ports/tools/build-slot.sh`, `CARGO_INCREMENTAL=0`)

| Step | Result |
|---|---|
| `cargo fmt` + `--check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** |
| `cargo test --locked --offline` | **41 passed**, 0 failed |
| `horizon.py stage` | exit 0 at `1d63e0a` |
| `horizon.py check` | `cargo_exit: 0`, **0 warnings** (64 s) |
| `horizon.py test` | **41 passed**, 1240 filtered |
| `horizon.py build` (fast) | `cargo_exit: 0` (449 s) |

### Delivered artifacts (reproducible)

| File | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `content/bhc.hmod` | 13,844 B | `f82f21da110a03e848e8131268075295733d007795bb990561cc6ad0ee15c2bb` | 46 |
| `bhc.hnmod` | 17,180 B | `2ea7d63d4a9b82ce68d6071568cdab9a3c4766f9a005bdf05160348bcc460146` | 12 |

The `.hmod` is built and checked by the pin's own `cargo-horizon-mod`
(`no code: content only`); the `.hnmod` is `tools/package.py`'s deterministic
archive. A second `tools/package.sh` run reproduced both hashes.

### In-game e2e (fast build, shared `horizon-ctl`)

First run at this pin (`e2e.log`): the default leg failed at *"a red heart
caps at 40: expected health 40, got 38"*. A diagnostic run with the same
scenario plus dumps of health, the `max_health` attribute and the canister/heart
counts showed the port is correct (`health=40.0`, `max=40.0`, `red_canisters=12`
right after the eat) and the failure was the harness: the heal lands a tick
after the use, and a stray hostile hit in the End moved health by 6 between a
heal and its read. The harness now polls each health/attribute assertion for up
to ~2 s for the exact value (`condition-based waiting`, no weakened value) and
runs the health scenes at `difficulty peaceful` with hostiles cleared. The
`SELFTEST=1` counterfactual leg still fails by design (it asserts the first
canister adds nothing).

Skills: superpowers/using-superpowers,verification-before-completion,systematic-debugging; BeautifulRust/rust-best-practices

> **2026-11-10 (after this record).** A parallel campaign session converged this
> port to the registry's one-file rule by embedding the carried content in the
> `.hnmod` (`mixins/<id>/embedded_content.rs` + `mixins/<id>/data/<id>-content.hmod`).
> The `.hnmod` size/SHA-256 above is therefore from this job's split build and is
> **superseded** by that port's own later record; the pin migration, the ladder
> results and the e2e findings in this section describe the code that was tested
> here and remain the basis for the harness fixes listed.

> **2026-11-10 — embedded content; one `.hnmod` is the deliverable.**
> The built content mod (`content/bhc.hmod`) now travels inside the bundle at
> `mixins/bhc/data/bhc-content.hmod`, is compiled in with
> `horizon_client::native_data!("bhc", "bhc-content.hmod")`, written once to
> `.horizon-cache/bhc-embedded-content.hmod` and appended to the dev-mod list by
> the `embedded-content` `content_root` injection (HEAD, cancellable; the AE2
> pattern, proved first on `charginggadgets`). `tools/package.py` packs `data/`
> and refuses an embedded file that differs from `content/bhc.hmod`. One
> installed `.hnmod` therefore installs the canisters, the hearts and the code;
> the split pair is no longer a registry blocker.
>
> Artifact: `bhc.hnmod` 25,427 B, SHA-256
> `6ac84ee53bb17882b5bb15791d3580006b1a05ef3f2dc03167510e820b514ee0`,
> 14 entries (including `mixins/bhc/data/bhc-content.hmod`, 13,844 B);
> `cargo horizon-mod check bhc.hnmod --kind native-mod` passes.
> `content/bhc.hmod` stays in the port as the input of that copy, not as a
> second deliverable.
>
> In-game proof with no `--dev-mod`:
> `ports/_shared/evidence/bhc/e2e-embedded.log` first runs the control (a plain
> `.horizon-cache` file: no canister item, no heart entity, so the content
> provably comes from the bundle), then the full scenario plus a byte-compare of
> the written file against `content/bhc.hmod`; it ends `PASS` + `EXIT:0`.
> `e2e-embedded-selftest.log` ends `FAIL` + `EXIT:1`. `check-e2e-logs.py bhc
> --strict` and `upstream_ready.py bhc` are both green. Harness fix this leg
> needed: `use_held` (and the end of `launch`) closes a leftover screen — the
> End's win screen blocked `use-item` after the quit/relaunch. No assertion was
> changed.

## Reviewer repairs (2026-11-11) — PR review items and what changed


Each item below is quoted from `ports/_shared/horizon-mods/reviews/pr-*-bhc.md` (the review is the specification), with what this repair did about it.

- **Reviewer:** description truncated at 'the mod's only permanent-heart behaviour is the'
  **Repair:** Rewritten: the canister bonus is named, the inventory-scan and soul-canister limitations are stated, and the entry links the absolute upstream URL with Traverse-Joe credited.
- **Reviewer:** licence notice
  **Repair:** `LICENSE` + `LICENSE-NOTICE.md` in the `.hnmod`, `data/bhc/license/` in the carried `.hmod`.
- **Reviewer:** stale audit fixtures: `test_stage.py`/`test_template.py` assert one injection/one module, and `tools/audit/src/main.rs` rejects cancellable injections
  **Repair:** Fixed: `test_stage.py` takes the expected injection/module counts from the bundle's own manifest; `test_template.py` now checks the real pinned plan against that manifest instead of a one-function fixture game it could never stage; the audit reconstructs a cancellable HEAD's `ControlFlow::Break` guard instead of rejecting it.
- **Reviewer:** registry artifact delivery
  **Repair:** **Staging (orchestrator, not ours)**: the artifact is not in registry release/staging as `<sha256>.<ext>`; the orchestrator answers it with `horizon-mods#686` (no write access to the registry's releases). Every repackaged artifact below has a fresh sha256 for that re-push, and the author release must be re-uploaded from the port repository.

Skills: superpowers/using-superpowers,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Migration to the SDK format (2026-11-18, SDK `0b14f8a`)

Horizon's mod-API merge (#16941, launcher ≥ 0.2.70, PR #17992) retired the `.hnmod` container
and the registry closed every `.hnmod` submission on 2026-11-18 with one reason; this port's
submission (**PR #792**) was one of them. The port is now one flat package, the shape the
**verified reference** `ports/imfast/notes.md` → `## Migration to the SDK format` records (its
12 steps and 15 traps, all followed) plus the Part-based variant `ports/repeatable_trial_vaults`
records for item parts and configs.

- **Pins:** SDK build **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (nightly 2026-11-18),
  horizon-mixins **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`**, mod API **`0.2`**, package
  format **6**, launcher 0.2.78.
- **Version:** the port's own **0.2.0** (the retired bundle was 0.1.0; a resubmission is always
  a new version).
- **Class + tier unchanged:** class **content**, tier **logic** (`ports/ledger.csv`;
  `horizon/docs/modpacks.md` §Tiers). One global hook family for the health and drops, one
  `ItemPart` on four of the carried items, the config through the API's config service. No
  machine/deep feature is added.

### Files created

| Path | What it holds |
|---|---|
| `horizon-mod.toml` | the only manifest: `id = "bhc"`, `version = "0.2.0"`, `api = "0.2"`, `side = "both"`, the required `capabilities`, `[native]` with the exact `game`/`horizon`/`mixins` |
| `Cargo.toml` | one crate; `horizon-mod-api` from `.horizon/sdk/` and nothing else |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks` (`register`, `register_configs`, `config_loading`, `config_reloading`, `player_tick_post`, `living_entity_use_item_finish`, `loot_drops`), the `MiniHeartPart` `ItemPart`, the SDK↔runtime conversions and 2 glue tests |
| `src/runtime.rs` | the retired `mixins/bhc/runtime.rs`, **byte-identical** (SHA-256 `0757718f6adf4428dd907052d2cb142e278a18e29b99946820723550a7991b62`, `cmp` clean; identical inside the package too), 41 tests |
| `assets/bhc/…`, `data/bhc/…`, `data/c/…` | the carried content, moved out of `content/` to the package root, **byte for byte** (10 item definitions, 10 item models, 10 textures, lang, the creative tab, the empty-canister recipe and the two `c:` tag files it needs) |
| `.gitignore` | `/target`, `/.horizon`, `/Cargo.lock` |
| `LICENSE`, `LICENSE-NOTICE.md` | the licence travels **inside** the package |
| `bhc.hmod` | the delivered package, in the port root |

### Files deleted (and where the evidence went)

Everything the retired format used is under
[`ports/_shared/evidence/bhc/retired-hnmod-0.1.0/`](../../_shared/evidence/bhc/retired-hnmod-0.1.0/),
moved **before** the first build (a leftover `mixins/` path refuses the package with
`unexpected package path`):

| Deleted | Why | Kept as evidence |
|---|---|---|
| `mixins/bhc/` (`horizon-mixin.toml`, `support.rs`, `about.rs`, `player.rs`, `duration.rs`, `animation.rs`, `finish.rs`, `respawned.rs`, `server_tick.rs`, `loot.rs`, `embedded_content.rs`, `data/bhc-content.hmod`) | the plan/injection schema and per-hook helpers are not part of any SDK package; the embedded-content workaround is unnecessary because content ships in the same `.hmod` | `runtime.rs` copied to `src/` first; the rest under `retired-hnmod-0.1.0/mixins/` |
| `content/` (`horizon-mod.toml`, `assets/`, `data/`, `bhc.hmod`) | a second package; the flat package carries `assets/` and `data/` itself | `retired-hnmod-0.1.0/content/` |
| `bhc.hnmod` (28,068 B, SHA-256 `41fa01693959956ef2e165415f9708e131660ccf60a91f7ec0a96d410a0bdf30`) | unloadable on launcher ≥ 0.2.70 | `retired-hnmod-0.1.0/` |
| `compatibility.json` | the pin is `[native]` in `horizon-mod.toml` | `retired-hnmod-0.1.0/` |
| `rust-toolchain.toml` (1.95.0) | "not part of any new package"; the crate builds on the box's stable against the SDK's API | `retired-hnmod-0.1.0/` |
| `tools/horizon.py`, `tools/package.py`, `tools/package.sh`, `tools/test_stage.py`, `tools/test_template.py`, `tools/stamp_license.py`, `tools/audit/`, `tools/__pycache__` | staging, planning, the old packaging and the stale audit fixtures are gone | `retired-hnmod-0.1.0/tools/` |
| `.github/workflows/ci.yml` | the upstream template's fixture workflow: it clones `horizon-mixins`, reads `compatibility.json` and runs `tools/test_template.py`, none of which exist any more | `retired-hnmod-0.1.0/.github/` |
| `Cargo.lock` (3,704 B, SHA-256 `3aa8feb4e04b204e7e369ecd42b2721ae56b53da27b998e722e9fceaa9c7736f`) | without registry deps it is not needed, and packing one changes the artifact (trap 4 below) | not kept (recorded here) |

**Kept on purpose:** `tools/e2e.sh` (the scenario and its assertions are format-independent; it
needs a launcher-built game and is the next slice), `notes.md`, `README.md` (rewritten for the
flat layout), `VALIDATION.md`, `REPIN-AUDIT.md`, `LICENSE`, `LICENSE-NOTICE.md`.

### Helper → hook table

| Retired injection / helper | SDK (0.2) | Mapping notes |
|---|---|---|
| `server_about_to_start` (`about.rs`) reading/writing `config/bhc.conf` with `Game::native_config_dir()` | **`register_configs`** + **`config_loading`** / **`config_reloading`** | the game writes the registered default text when the file is missing, reads it and hands the text back; `Config::new("bhc", ConfigKind::Server, &default_text).file("bhc.conf")` keeps upstream's path (`BaubleyHeartCanisters.java:54-60`) and the e2e's harness |
| `player_tick` HEAD (`player.rs`) over the acting player, the host's `game.inventory`/`offhand` or the hub's guest record | **`player_tick_post(player: PlayerRef)`** | once per player on the server: `PlayerRef::inventory_slots` names the host's and every guest's slots, so the LAN special case is gone; slots 0–35 + 40 keep the retired count exactly |
| `player_respawned` (`respawned.rs`) re-applying the modifier | — (dropped) | `player_tick_post` names every player and runs after a respawn; the modifier is replaced by id every tick |
| `use_duration` HEAD (`duration.rs`) | **`ItemPart::use_duration`** on the four miniature hearts | 30 ticks while `heart_eating`; with it off no use starts at all |
| `use_animation` HEAD (`animation.rs`) | **`ItemPart::use_animation`** on the same Part | `UseAnimation::Eat` |
| `living_entity_use_item_finish` (`finish.rs`) via the acting player's body and hand | **`living_entity_use_item_finish`** (global) | `LivingRef::{health, max_health, set_health}`, `PlayerRef::game_mode`, and the consumed stack through `*event.result` (the engine puts it in the hand and syncs it) |
| `server_tick` (`server_tick.rs`) resending a guest's inventory | — (dropped) | `event.result` is the engine's own hand write, so the hub's slot-diff workaround is unnecessary |
| `loot_drops` (`loot.rs`) reading `game.res.mob_types()` for the category and `game.world.random` | **`loot_drops`** (global) | `EntityRef::classification` gives `MobCategory` (mapped to the core's `monster`/`other` string), `LevelRef::with_random` draws upstream's `nextInt(100)` from the drop's own level |
| `PlayerMotion::set_modifier` (`bhc:extra_health`, add-value, transient) | **`LivingRef::replace_attribute_modifier(…, ModifierLifetime::Transient)`** | `AttributeModifier::new(Identifier::parse("bhc:extra_health"), bonus, AttributeOperation::AddValue)`, replaced by id every tick |
| `embedded_content.rs` (`content_root` injection writing `data/bhc-content.hmod`) | — (dropped) | the flat package carries `assets/` and `data/` itself; the whole AE2 workaround is gone |

`runtime.rs` is untouched and called exactly as before: `Config`/`parse_config`/`format_config`,
`Carried`, `MiniHeart`, `class_of`, `heart_drops`, `heart_use_duration`, `next_health`,
`use_heart`, `PlayerMode`. `src/lib.rs` only converts between the SDK's types and the runtime's.

### Build and check (verbatim)

The new tool runs **directly in the port**: `build-slot.sh` still speaks the retired
`tools/horizon.py` ladder, so it is used only as the campaign's lease (it does **not** `cd` into
the port, so every command is wrapped) with `CARGO_INCREMENTAL=0` and no `--target-dir`.

```sh
ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step test \
    -- bash -c 'cd ports/bhc && CARGO_INCREMENTAL=0 cargo test --offline'
# → test result: ok. 43 passed; 0 failed   (41 runtime + 2 glue)
# the runtime alone, before any glue existed / reproducibly:
# → cargo test --offline runtime::   → 41 passed; 0 failed; 2 filtered out

ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step lint \
    -- bash -c 'cd ports/bhc && cargo fmt --check &&
        CARGO_INCREMENTAL=0 cargo clippy --all-targets --offline -- -D warnings'
# → clean (no output from fmt; clippy "Finished" with no warning)

ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step build \
    -- bash -c 'cd ports/bhc && rm -f Cargo.lock && cargo horizon-mod build'
# → SDK 0b14f8a (build 0b14f8acfd97fa2c750e42795249dcc981178ca4) in ./.horizon/sdk
# → Built ./target/horizon-mod/bhc.hmod

ports/tools/build-slot.sh run --job sdk-bhc --port ports/bhc --step check \
    -- bash -c 'cd ports/bhc && cargo horizon-mod check bhc.hmod'
# → bhc 0.2.0 (native-mod, format native-1/0b14f8ac…/e59da909…, for 26.3)
#   37466 bytes, SHA-256 b33bd4b1…, unsigned
```

`cargo horizon-mod fits bhc.hmod --build nightly` → `Baubley Heart Canisters: / 0b14f8a  made for`,
exit 0. The package's own `uses.json` (204 entries) names exactly the surfaces the glue uses:
`hook:register_configs`, `hook:config_loading`, `hook:config_reloading`, `hook:player_tick_post`,
`hook:living_entity_use_item_finish`, `hook:loot_drops`, the `ItemPart::use_duration`/
`use_animation` pair, and the handle calls (`LivingRef::replace_attribute_modifier`,
`PlayerRef::inventory_slots`, `EntityRef::classification`, `LevelRef::with_random` …).

### Package

`bhc.hmod`, **37,466 B**, SHA-256
`b33bd4b13114f268c580a7c270627dbdcb516721d990cc071e2505e8ad6d5fb1`, **53 entries**: the two
manifests, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, the ten item definitions
(`assets/bhc/items/`) and their ten `data/bhc/horizon/item/` templates, ten models, ten textures,
lang, the creative tab, the empty-canister recipe, the two `c:` tag files, `src/lib.rs`,
`src/runtime.rs` and `uses.json`. No `Cargo.lock` (trap 4). Built twice with the final sources; the two packages are byte-identical (`build-repeat-1.txt`/`build-repeat-2.txt`).

### Traps this migration cost

1. **`build-slot.sh` does not `cd` into the port.** `--port` is a label and the cache-link
   target; wrap every command as `bash -c 'cd ports/bhc && …'`.
2. **The retired paths must go before the first build** — `unexpected package path:
   mixins/bhc/runtime.rs`. Move `mixins/`, the `.hnmod`, `compatibility.json`,
   `rust-toolchain.toml`, `.github/` and the old tools into the evidence folder first.
3. **`use_duration` and `use_animation` are `ItemPart` methods now**, not global `Hooks`
   methods, and **one item takes one `ItemPart`**, so both live on the same part. The impl needs
   `#[mod_api::horizon_part]`. `ItemPart::use_animation` takes `&dyn ClientHost` (it is asked on
   the client only) while `use_duration` takes `&dyn Host`.
4. **`Cargo.lock` is packed and changes the sha256.** Any `cargo test`/`cargo clippy` writes one;
   `rm -f Cargo.lock` immediately before `cargo horizon-mod build`, and keep `/Cargo.lock` in
   `.gitignore`.
5. **`AttributeModifier` is `#[non_exhaustive]` and has no public fields for construction.**
   Use `AttributeModifier::new(Identifier, f64, AttributeOperation)`; its `id` is an
   `Identifier`, so parse the runtime's `&str` (and keep the parse fallible in glue — no
   `unwrap`).
6. **`ItemStack`/`ItemKey` are not constructible.** A drop stack is
   `host.item_key(&Identifier::parse(id)?)` then `ItemStack::new(key, count)`; the count of a
   simple stack is `ItemStack::of(key)`.
7. **The default config name is `<id>-server.toml`.** `Config::new("bhc", ConfigKind::Server, …)`
   gives it; `.file("bhc.conf")` keeps upstream's path and the existing e2e harness, and
   `config_loading` hands back `mod_id`/`file`/`text` so the mod parses its own format.
8. **`LivingEntityUseItemFinishEvent.result` is `&mut Option<ItemStack>`** — assign
   `*event.result = …`; `UseDurationEvent.duration` is a plain `i32` field the dispatcher copies
   back (`event.duration = ticks`).
9. **`csv`-style `Hooks` signature drift is silent no more:** every method name was taken from
   the generated trait (`cargo horizon-mod hooks <text>`, `surface.json`), never guessed.
10. **`src/runtime.rs` must be `pub mod runtime;`** — a private module turns every `pub` item in
    the carried file into a `dead_code` warning, and the file itself must stay byte-identical
    (do not add an `allow` to it).
11. **A `horizon-part`-only mod still declares `capabilities = ["registries"]`**: the manifest
    value is a permission and is not negotiable, even though the check report's own
    `capabilities` is `[]` for a native package.
12. **No `rust-version` in `Cargo.toml`.** The scaffold declares none; the SDK's toolchain
    (1.99.1) is the launcher's, and the box's stable compiles the crate.

### Gaps after the migration

1. **~~No in-game run at `0b14f8a`.~~ Closed 2026-11-20.** `launcher@0.2.78` builds the package into
   `nightly-2026-11-18-0b14f8a`; `tools/e2e.sh` now takes `GAME`/`CONTROL_GAME` from
   `ports/tools/launcher-game.sh env bhc`, and the default (`PASS` + `EXIT:0`), control (`EXIT:1`)
   and `SELFTEST=1` (`EXIT:1`) legs are recorded in `ports/_shared/evidence/bhc-e2e/`. See
   `## Slice 2 in game at 0b14f8a` below for the transcript, the defect it found and the one
   engine gap that remains.
2. **No log service in the SDK.** The retired bundle's `[bhc] …` lines (`log::info!`/`log::warn!`)
   are gone: `log` is not re-exported by `horizon-mod-api` and a mod cannot add a crate. The port
   is silent; the e2e's `grep`-based lines must become state assertions (they already are).
3. **The modifier is written server-side only.** `replace_attribute_modifier` is a server
   operation; the client's copy comes from the server's attribute sync (`/attribute`'s own path).
   The retired bundle also wrote the local body, which was redundant and could disagree.
4. **The config now reloads.** `config_reloading` applies an edited `bhc.conf` within a second
   (the API's own poll); the retired bundle read the file once at server start. This is an
   addition, not a change of defaults.
5. **The e2e's `EMBEDDED=1`/embedded-cache legs are retired** (there is no embedded content half
   to write): a launcher-built game loads the one `.hmod` and the content ids come from it. The
   `--dev-mod` control leg becomes "the same game without the mod", which is the honest
   differential at this format.
6. Upstream gaps unchanged: the Curios heart amulet and its GUI, heart patches, belts, weapons,
   mob drops beyond the four shipped defaults, the relic apple/wither bone items and the coloured
   canister recipes they gate, the starting-health tweak, and the inventory-scan stand-in for the
   amulet's slots (see `## Deviations and gaps`). The melted-heart chain listed here through 0.2.2
   is ported in 0.2.3 (`## Slice 4`).

### Changelog for the resubmission

> Supersedes #792, closed because Horizon retired `.hnmod` (#17992). Changes: the flat SDK package
> with `api = "0.2"` and `[native]` pinned to `0b14f8a`/`e59da90`; the hook bodies rewritten as
> `impl mod_api::Hooks` methods against typed hosts and events (`register_configs` +
> `config_loading` for `config/bhc.conf`, `player_tick_post` per player, `loot_drops` with
> `EntityRef::classification`, `living_entity_use_item_finish` handing the consumed stack back
> through `event.result`); the 30-tick chew moved from global `use_duration`/`use_animation`
> injections to one `ItemPart` on the four miniature hearts; the max-health modifier applied
> through `LivingRef::replace_attribute_modifier` instead of a pin-internal body write; the
> carried items, textures, lang, recipes and tags ship inside the package (`assets/`, `data/`), so
> the embedded-content injection and its cache file are gone; `server_tick`'s guest inventory
> resend is gone with them; `src/runtime.rs` and its 41 tests are unchanged. Version 0.2.0.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

### Verification (migration)

| Check | Command | Result |
|---|---|---|
| Runtime carried | `cmp src/runtime.rs ../_shared/evidence/bhc/retired-hnmod-0.1.0/mixins/bhc/runtime.rs` | identical, SHA-256 `0757718f…1b62` (`evidence/bhc/sdk-0b14f8a/runtime-carry.log`); the copy inside the package has the same hash |
| Runtime tests alone | `cargo test --offline runtime::` | **41 passed**, 0 failed, 2 filtered (`runtime-test-only.log`) |
| All tests | `cargo test --offline` | **43 passed**, 0 failed (`unit.log`) |
| Formatting | `cargo fmt --check` | clean, exit 0 (`fmt.log`, empty) |
| Lints | `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`clippy.log`) |
| Package | `cargo horizon-mod build` | `target/horizon-mod/bhc.hmod`, exit 0; 37,466 B, sha256 `b33bd4b1…` (`build.log`, `sha256.txt`) |
| Registry check | `cargo horizon-mod check bhc.hmod` | `bhc 0.2.0 (native-mod, format native-1/0b14f8ac…/e59da909…, for 26.3)`, exit 0 (`check.log`, `check-json.log`) |
| Fits the SDK build | `cargo horizon-mod fits bhc.hmod --build nightly` | `0b14f8a  made for`, exit 0 (`fits.log`) |
| Surfaces used | `unzip -p bhc.hmod uses.json` | 204 entries naming the 7 hooks and the two Part methods (`uses.json`) |
| Package entries | `unzip -l bhc.hmod` | 53 entries, no `Cargo.lock` (`package-entries.log`) |

Evidence: [`ports/_shared/evidence/bhc/sdk-0b14f8a/`](../../_shared/evidence/bhc/sdk-0b14f8a/).

## Slice 2 in game at `0b14f8a` — plan (2026-11-20)

**The notes' own next-slice text (the scope authority), quoted:**

> **1. No in-game run at `0b14f8a`.** `horizon-launcher` is not installed on this box and the
> published shared binaries stop at `1d63e0a5`/`41f822b6`, so no game carrying this mod can be
> built here. `tools/e2e.sh` keeps the scenario and its assertions (they are format-independent)
> and the next slice is "build the game with the launcher, point `GAME=` at it, run
> `tools/e2e.sh` (default + `MODE=control` + `SELFTEST=1`) and record the transcript". Until
> then the migration's own claims are the carried rules (41 tests), the type-checked glue, and
> the registry's `check`/`fits`.
> — `## Gaps after the migration`, gap 1

Slice 2 (mob-drop miniature hearts, `## Behaviour (slice 2)`) is implemented and unit-tested but
has **never run in a game at the SDK pin**: the launcher leg exists now
(`ports/_shared/launcher-e2e.md`, launcher 0.2.78 builds `nightly-2026-11-18-0b14f8a`), so this
slice is that run plus the parity-rule legs. Chosen over the other candidates in the gap list
(amulet, heart patches, belts) because it is one complete behaviour — a mob dies, the miniature
heart drops, and the heart can be used — and it closes the migration's only unproven claim.

### What this slice adds

| Piece | Change |
|---|---|
| `tools/e2e.sh` | rewritten for the flat SDK package: `GAME` is the launcher-built game (the mod is compiled in), `CONTROL_GAME` is the same Nightly unmodified, no `--dev-mod`, no `content/` path, no embedded-content legs (retired with `.hnmod`) |
| `tools/craft_check.py` | new: crafts the one carried recipe (upstream's empty `canister`, 4 iron + 1 bone → 1 `bhc:canister`) in a real crafting table through `ctl`, asserts the result id/count and that the grid was consumed; then asserts a miniature heart has no recipe (upstream ships none in the carried set) — the fail-capable negative |
| parity legs | every family the package ships gets a `ctl` assertion: 10 item ids give/read back, an unknown id refused, the drop differential (zombie vs cow), the use read back (health + count), the recipe |
| version | `0.2.0` → **`0.2.1`** in `horizon-mod.toml` and `Cargo.toml` (new version of the merged entry; the published `[[versions]]` record is the orchestrator's to extend) |
| `notes.md` | the coverage table (jar family → `tested`/`not ported`/`blocked`) and the recorded transcript |

### Steps (each with its evidence)

1. **Recipe before code.** Add `tools/craft_check.py` and call it from `tools/e2e.sh`; run it
   against the built package. If the carried `canister` recipe does not craft, that is a defect
   in the carry and is fixed in `data/`, not in the harness.
2. **Rewire `tools/e2e.sh`** to the launcher env (`GAME`/`CTL`/`CONTROL_GAME`/`RES`/`E2E_TMP`/
   `SOCK`), keep every existing assertion (canister table, respawn/relaunch, heart table) and add
   the parity legs above. `MODE=control` runs the same first assertions against `CONTROL_GAME`
   and must fail; `SELFTEST=1` inverts the drop assertion and must fail.
3. **Ladder:** `rm -f Cargo.lock`; `cargo test --offline`; `cargo clippy --all-targets --offline
   -- -D warnings`; `cargo fmt --check`; two `cargo horizon-mod build` runs `cmp`-identical;
   `cargo horizon-mod check bhc.hmod`; `cargo horizon-mod fits bhc.hmod --build 0b14f8a`;
   `python3 ports/tools/verify-sdk-package.py bhc` **1/1**.
4. **In game:** `ports/tools/launcher-game.sh build bhc`, then `eval "$(… env bhc)"` and
   `build-slot.sh run --job e2e-bhc --port ports/bhc --step e2e -- bash ports/bhc/tools/e2e.sh`
   for the default leg, `MODE=control` and `SELFTEST=1`; keep the logs under
   `ports/_shared/evidence/bhc-e2e/`; `check-e2e-logs.py bhc-e2e --strict` exit 0.
5. Record the transcript, the coverage table and the package bytes/sha256 here.

### Result (2026-11-20)

**Version `0.2.1`** (one patch above the merged `0.2.0`; the entry's published `[[versions]]` record is
the orchestrator's to extend — nothing here touches the registry entry). Package
`bhc.hmod`, **38,095 B**, SHA-256 `08e4c0da58785e8fa6c956e2a7edc91f6decaaf75addee9495bd2363a8891ea1`,
53 entries, no `Cargo.lock`, two builds `cmp`-identical.

The slice ran in a real game for the first time at the SDK pin and found **one port defect** and
**one engine gap** (both below). The launcher leg is
`ports/tools/launcher-game.sh build bhc` → `nightly-2026-11-18-0b14f8a` with `libbhc.so` compiled in,
and the control is the same Nightly exported without the package.

#### Defect found and fixed: the drop guard tested the loot table, not the death

The `loot_drops` hook skipped every call whose `LootDrops::table` was empty. The engine's own
doc says `table` is "empty when none rolled: **the block or mob has none**, the `mob_drops` rule is
off, a baby animal" (`crates/horizon-mod-vocab/src/item/types.rs:122-133`), so a *mob death with no
loot table* was silently excluded even though upstream's `LivingDropsEvent` answers every mob death.
The guard is now a death test: a mob is named, `used` is false, and `damage_source` is `Some`
("None for non-death drops"), which also keeps out the two non-death calls that name a mob — a
player's use (`used`) and a leashed mob's lead drop (no damage source, `entities/leads.rs:519-532`).
`drop_call()` in `src/lib.rs` carries the rule with one unit test covering its four cases;
`src/runtime.rs` is untouched (byte-identical `0757718f…1b62`).

**No in-game differential for this fix at this pin, and that is stated rather than implied.** Every
summonable monster has a loot table (`giant.json` exists, it just has no pools), so the old guard and
the new one answer the same call for every mob the e2e can kill; the only monster without a table is
the ender dragon, and its death never reaches the hook at all (next section). The fix is therefore
proven by the engine's own documented contract and by the unit test, not by a leg, and the e2e's drop
legs (zombie/cow/warden) pass under both guards. What 0.2.1 *adds* over 0.2.0 is the in-game proof
itself: the previous package's e2e targeted the retired `content/` dev-mod tree and cannot run at
all at this pin.

#### Engine gap: the dragon group is `blocked`

`green_heart`'s upstream entry is `"dragon"` at 100 % (`BaubleyHeartCanisters.java:75-78`). The
ender dragon is **not** a `Mob` in this engine: its death is `EnderDragon.tickDeath`
(`crates/horizon-client/src/game/mobs/dragon/death.rs:7-80`), which spawns experience orbs and the
exit portal directly and calls **neither** `native_loot_drops` nor `native_living_drops`. So no
hook can add a drop to it at `0b14f8a`. In game the dragon dies and drops no item at all
(`ports/_shared/evidence/bhc-e2e/dragon-gap.log`: `Killed Ender Dragon`, 210 ticks later
`[]` item entities). The rule itself is carried and unit-tested (`class_of` → `Dragon`,
`group_matches`), so it starts working the day the engine routes the dragon through the death-drop
list; until then it is unreachable, not wrong.

#### The heart's recipe: upstream has one, the carried set does not

The brief asked for "the heart's recipe crafted". The jar's `data/bhc/recipe/red_heart.json` is
8 × `bhc:red_heart_melted` + a `#c:hearts` member → 1 `bhc:red_heart`; the melted items come from
smelting a heart (`red_heart_melted_from_smelting`, 100 ticks) and the tier chain
(`yellow_heart_melted` → 9 `red_heart_melted`). That is the melted-heart/relic-apple chain this port
has always deferred (gap 5), so **no heart recipe is carried** — and none is invented. What the
game proves instead: the one carried recipe (`canister`) crafts exactly one item from 4 iron + 1
bone and consumes them, and a miniature heart in a table crafts nothing (the fail-capable negative
in `tools/craft_check.py`). Carrying the chain is a candidate for slice 4; it would add four
`*_heart_melted` items, four smelting recipes, three tier-conversion recipes, four heart recipes and
`c:hearts`, each needing its own in-game craft.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

#### Verification

| Command | Evidence |
|---|---|
| `cargo test --offline` | **44 passed**, 0 failed (`evidence/bhc/sdk-0b14f8a/unit.log`) — 41 runtime + 3 glue (`drop_call`, modifier id, category) |
| `cargo test --offline runtime::` | **41 passed**, 3 filtered (`runtime-test-only.log`) |
| `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** (`clippy.log`) |
| `cargo horizon-mod build` ×2 | exit 0, two runs `cmp`-identical (`build.log`, `build-repeat-2.log`) |
| `cargo horizon-mod check bhc.hmod` | `bhc 0.2.1 (native-mod, native-1/0b14f8ac…/e59da909…, for 26.3)`, 38,095 B, exit 0 (`check.log`) |
| `cargo horizon-mod fits bhc.hmod --build 0b14f8a` | `0b14f8a  made for`, exit 0 (`check.log`) |
| `python3 ports/tools/verify-sdk-package.py bhc` | **1/1 package(s) verified**, exit 0 |
| `ports/tools/launcher-game.sh build bhc` | exit 0, `native-0b14f8a-<key>` built and exported (`evidence/bhc-e2e/launcher-build.log`) |
| `tools/e2e.sh` (default) | **`PASS` + `EXIT:0`** (`evidence/bhc-e2e/e2e-default.log`) |
| `MODE=control tools/e2e.sh` (the same Nightly, no package) | **`FAIL` + `EXIT:1`** (`e2e-control.log`) |
| `SELFTEST=1 tools/e2e.sh` | **`FAIL` + `EXIT:1`** (`e2e-selftest.log`) |
| `python3 ports/tools/check-e2e-logs.py bhc-e2e --strict` | `logs=3 ok=3 missing-exit=0 bad-exit=0`, exit 0 |
| `python3 ports/tools/check-skills.py --notes ports/bhc` | `SKILLS GATE: PASS` |

All build/test/lint/check/e2e steps ran through `ports/tools/build-slot.sh` with
`CARGO_INCREMENTAL=0` and no `--target-dir`.

#### In-game transcript (default leg, `evidence/bhc-e2e/e2e-default.log`)

```
max health 20 (baseline)
giveable: bhc:canister … bhc:soul_heart_canister        (all ten)
unknown id refused: bhc:not_a_heart
zombie dropped 2 red hearts (configured amount 2)
cow dropped 0 hearts (no configured group)
warden dropped 2 red, 2 yellow, 2 blue and no green (monster + boss + its own entry)
4 iron + 1 bone (canister.json) -> {"count": 1, "item": "bhc:canister", "slot": 200}
  inventory after taking it -> {"bhc:canister": 1}       (4 iron + 1 bone consumed)
the same ingredients in a pattern the recipe does not declare -> null
8 iron around a miniature heart (no carried heart recipe) -> null
4 iron + 1 bone again, left in the inventory -> {"count": 1, "item": "bhc:canister", "slot": 200}
recipe PASS: …
max health 20 (the crafted empty canister is not a heart canister)
max health 20 (64 sticks change nothing)
max health 22 (one red canister (+1 heart))
max health 24 (two red canisters (+2 hearts))
max health 26 (two red + one blue (+3 hearts))
max health 24 (blue removed (+2 hearts left))
max health 40 (12 red capped at 10 canisters (+20 hearts))
max health 20 (all canisters removed)
max health 24 (two red again)
max health 24 (bonus re-applied after respawn)
max health 24 (bonus re-applied after relaunch)
health 24 (creative baseline at full health)
health 24 (creative full health unchanged)
creative: heart count stayed 2
max health 40 (12 red capped at 10 (+20 hearts))
health 40 (canisters filled the new health)
diag: health=40.0 max=[… is 40.0] red_canisters=12 blue_canisters=0 red_hearts=0
health 16 (damaged to 16)
health 36 (red heart heals 20 (16 -> 36))
max health 40 (max health unchanged by eating)
health 24 (damaged to 24 again)
health 24 (a stick heals nothing)
diag: health=24.0 … red_hearts=2
diag: health=40.0 … red_hearts=1
health 40 (a red heart caps at 40)
health 40 (full health heals nothing)
full-health: the last red heart was consumed at 40/40
PASS: …
EXIT:0
```

Control (`e2e-control.log`), the same Nightly exported without the package:

```
control: bhc:red_heart is unknown to the unmodified game
control: the same zombie dropped 0 red hearts
FAIL: CONTROL: without the package the same zombie dropped 0 red hearts, so the drop assertion fails without it (expected)
EXIT:1
```

Selftest (`e2e-selftest.log`), the drop assertion inverted:

```
FAIL: SELFTEST: the zombie dropped 2 hearts, so the drop assertion is alive
EXIT:1
```

#### Coverage (jar family → status)

| Jar family | Status |
|---|---|
| Ten items: five canisters + empty `canister` (registration, models, 16×16 textures, lang) | **tested** — every id giveable and read back, an unknown id refused (item leg) |
| Creative tab `bhc:bhc_tab` | carried (`data/bhc/horizon/creative_tab/canisters.json`); its ten ids are the ones the item leg proves giveable |
| Canister health: 2/canister, per-colour cap, gap rule, re-apply | **tested** — 22/24/26/24/40/20, respawn, relaunch (canister leg) |
| Empty `canister` recipe (`canister.json`) | **tested** — crafted in a table: 1 `bhc:canister`, 4 iron + 1 bone consumed, wrong pattern empty, the empty canister adds no health (`craft_check.py`) |
| Miniature-heart drops: red `hostile`, yellow `boss`, blue `warden` | **tested** — zombie 2 red, cow 0, warden 2 red + 2 yellow + 2 blue (drop leg) |
| The world's `/gamerule mob_drops` (engine switch, on by default) | **tested** — `false`: the same zombie death adds 0 hearts; `true` in the same session: 2 red again (`game_rule_leg`, 0.2.2) |
| Miniature-heart drops: green `dragon` | **blocked(`loot_drops` is never dispatched for the ender dragon — `EnderDragon.tickDeath`, `crates/horizon-client/src/game/mobs/dragon/death.rs`)**; rule carried + unit-tested, `dragon-gap.log` |
| Miniature-heart eating: 30-tick chew, `HeartType` heal, creative keep, consume | **tested** — creative keeps, 16→36 exactly +20, stick no-heal, full-health consume, max unchanged (heart leg) |
| Miniature-heart recipes (melted-heart chain: `red_heart.json` = 8 `bhc:red_heart_melted` + `#c:hearts`) | **tested** (0.2.3) — all four heart recipes craft one heart from eight of their melted hearts plus a *different* colour's heart in the centre (the `c:hearts` tag), seven melted hearts craft nothing (`craft_check.py`) |
| Four `bhc:*_heart_melted` items (stick template, item model, 16×16 texture, lang, creative tab) | **tested** (0.2.3) — every id giveable and read back (item leg, fourteen ids) |
| Smelting a miniature heart into its melted heart (100/200/300/400 ticks) | **tested** (0.2.3) — `smelt_leg`: one output after the recipe's own cook time, none before it, the input consumed; a stick in the same lit furnace makes nothing |
| Tier conversions (9 lower melted → 1 higher, 1 higher → 9 lower) | **tested** (0.2.3) — all six recipes, both directions, grid consumed (`craft_check.py`) |
| `data/c/tags/item/hearts.json` | **tested** (0.2.3) — the heart recipes match a heart of another colour, which only the tag allows |
| Coloured canister recipes (canister + heart + `bhc:relic_apple` + `#c:wither_bones`) | **not ported** — needs the deferred relic-apple/wither-bone items |
| Heart amulet, soul amulet, their GUI and Curios slots | **not ported** — Curios + GUI (gap 5); the carried inventory stands in for the slots |
| Heart patches, Heartpulse belts, Vitality Blade, Vigor Bow | **not ported** — deferred (gap 5) |
| Wither-bone / echo-shard extra drops (`DropHandler.java:37-47`) | **not ported** — separate items, out of this slice |
| Starting-health base tweak (`ConfigHandler.java:73-86`) | **not ported** — optional upstream config, off by default (gap 5) |

### Registry fit-gate repair (2026-11-20) — `uses.json` named a local type as an SDK type

The reviewer's finding (`levzzz5154`): the generated `uses.json` mapped the port's **local**
`Config` (`src/runtime.rs:389`) to the SDK's `type:Config`, so `fits` refused the package against
any build other than the one it was made for:

```
f00125f  does not fit: 1 item changed
    the type `Config` can no longer be built with a literal, and `src/runtime.rs:409` builds it
```

Root cause: `uses.json` is a **source-text scan** (`cargo horizon-mod check --uses`). It resolves
a name against the SDK surface by name, so `Self { … }` inside `impl Default for Config` was
recorded as the SDK type with `"built": "full"`, the SDK type's field list and `built_at:
src/runtime.rs:409`. `fits` refuses a `built: full` entry when the target type is not
constructible (`constructible: false`; the SDK type is `#[non_exhaustive]`). The scan is
regenerated by every build, so rebuilding at the same pin produces the same false entry; the
honest fix is to rename the local type so the table is true. `uses.json` was not hand-edited.

Fix: `Config` → `ServerConfig` in `src/runtime.rs` and `src/lib.rs` (the SDK type stays imported
as `Config as ModConfig`). The package still uses the SDK `Config` through `ModConfig::new`, so
`type:Config` remains in the table — now with `"built": "none"`, which is the truth.

| step | command | evidence | result |
|---|---|---|---|
| tests | `cargo test --offline` | `sdk-test.log` | **44 passed**, 0 failed, exit 0 |
| lints | `cargo clippy --all-targets --offline -- -D warnings` | `sdk-clippy.log` | exit 0, 0 warnings |
| format | `cargo fmt --check` | `sdk-fmt.log` | exit 0 |
| build 1 + 2 | `cargo horizon-mod build` twice, `cmp` | — | **byte-identical** |
| package | `sha256sum; stat -c%s` | — | **38,027 B**, SHA-256 `3668bc07a06008cb75401ccf05920e958983edeef098051b67022ce890fda406`, 53 entries, no packed `Cargo.lock` |
| package check | `cargo horizon-mod check bhc.hmod` | `sdk-check.log` | exit 0 |
| fits (pin) | `cargo horizon-mod fits bhc.hmod --build 0b14f8a` | `sdk-fits.log` | `0b14f8a  made for`, exit 0 |
| fits (the refusal build) | `cargo horizon-mod fits bhc.hmod --build f00125f` | `sdk-fits-next.log` | **`f00125f  fits`, exit 0** |
| gate | `python3 ports/tools/verify-sdk-package.py bhc` | — | **1/1** |
| in game (modded) | `launcher-game.sh run bhc` | `e2e-default.log` | **PASS** + `EXIT:0` |
| in game (control) | `MODE=control` (the same Nightly, no package) | `e2e-control.log` | **FAIL** + `EXIT:1` |
| fail-capability | `SELFTEST=1` | `e2e-selftest.log` | **FAIL** + `EXIT:1` |
| log gate | `python3 ports/tools/check-e2e-logs.py bhc --strict` | — | 7 ok, 0 missing-exit, 0 bad-exit |

`src/runtime.rs` is no longer byte-identical to the retired bundle (SHA-256 `f7cc16dd…4218`):
only the type's name changed, not its fields, defaults, values or tests.

Skills: superpowers/using-superpowers,systematic-debugging,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Review round 3 (PR #1443, 2026-11-21) — the world's `mob_drops` rule, and the pin move to `0a875da`

Third review round on PR #1443. The reviewer (`levzzz5154`) wrote, verbatim:

> The earlier record and `Config` problems are fixed. The new loot hook still adds hearts when
> `mob_drops` is off: the engine clears the loot table, but still dispatches the hook and uses
> its result. Honor the actual gamerule without reinstating a ban on all empty loot tables.

That is one behavioural defect, and the port had it: 0.2.1's `loot_drops` refused non-deaths and
honoured the mod's own `mob_drops` **config** key, but never read the world's rule.

### Root cause (from the engine's source, then proved in game)

The rule reaches the engine's own roll only. In the read-only checkout
`ports/_shared/pins/horizon-1d63e0a` (the same dispatch shape):

- `crates/horizon-client/src/mobs/drops.rs:554-560` — `death_loot_table(m, mob_drops)` returns
  **`None`** when the rule is off, so `drops::die` rolls nothing and returns an empty drop list;
- `crates/horizon-client/src/game/creatures.rs:1930-1947` — the death still builds a
  `NativeLootDrops` context (`table: death_loot_table(...).filter(|t| loot.has_table(t))`, i.e.
  empty when the rule is off), calls `self.native_loot_drops(&context, &mut stacks)` **anyway**,
  and spawns every stack in the list afterwards. The hook's additions are part of that list.

So "the loot table is empty" is not "the mod may add nothing": the port's table was added after
the engine had cleared its own, and `/gamerule mob_drops false` had no effect on hearts. The red
run below is that defect in a real game, not a reading of Java.

### The fix

`src/lib.rs` (glue only; `runtime.rs` keeps the pure rules):

```rust
const MOB_DROPS_RULE: &str = "minecraft:mob_drops";

fn mob_loot_allowed(rule: Result<Option<GameRuleValue>, LevelReadError>) -> bool {
    !matches!(rule, Ok(Some(GameRuleValue::Bool(false))))
}
```

`loot_drops` now fetches the level once (it already needed it for the level random), reads
`level.game_rule(&*host, MOB_DROPS_RULE)` after the config gate, and returns before classifying or
rolling when the rule refuses. Semantics:

- an explicit **`false`** refuses — this is the reviewer's defect;
- `true`, an **unknown** rule, a non-boolean value and an **unreadable** level allow, because the
  rule is on by default and a transient `Stale`/`Unavailable` read must not silently stop every
  drop. The mod's own `mob_drops` config key remains the second switch (`heart_drops` still checks
  it, so config-off is honoured before any RNG draw).

**The empty-table ban the reviewer warned about is not back.** `DropCall` still tests the *death*
(`drop_call(true, used, damage_source.is_some())`); `LootDrops::table` is not consulted anywhere
in the port — the ender dragon's empty table is why it was removed in 0.2.1.

`bhc.conf`'s written defaults now name the rule in the comment above `mob_drops`, and
`ServerConfig::mob_drops`'s doc says the same. `src/runtime.rs` therefore changed by **two comment
lines only** (SHA-256 `a854a78601f5…`, was `f7cc16dd…4218`): no rule, default, value or test
changed, and its 41 tests are unchanged.

New unit test (lib.rs, glue): `the_worlds_mob_drops_rule_refuses_the_table_only_when_it_is_off`
— `false` refuses; `true`, `None`, `Int(0)`, `Stale` and `Unavailable` allow.

### Red first, then green: both gamerules in one session

The e2e has one new leg, `game_rule_leg` (`tools/e2e.sh`), run after the drop differential and
before the health scenes (peaceful difficulty removes hostile mobs, so the drop scenes must come
first). It sets the rule, asserts the read-back from the command's own reply
(`Game rule mob_drops is currently set to false`), kills a zombie and asserts the ground items.

**Red** — the 0.2.2 sources *without* the fix, built by the launcher into
`nightly-2026-11-20-0a875da` (`evidence/bhc-e2e/e2e-0.2.2-red-mob-drops.log`):

```
== the mob_drops rule: off gives no heart, on gives the heart ==
{"ok":true,"ticks":187}
gamerule mob_drops = false
{"ok":true,"ticks":191}
{"ok":true,"ticks":195}
{"ok":true,"ticks":199}
gamerule mob_drops=false: the zombie dropped 2 red and 2 miniature hearts (expected 0)
FAIL: mob_drops=false but the zombie dropped 2 bhc:red_heart, so the rule was not honoured
EXIT:1
```

The unit test's own red came first, before the function existed:
`error[E0425]: cannot find function mob_loot_allowed in this scope` (5 errors,
`evidence/bhc-0.2.2/unit-red-missing-fn.log`).

**Green** — the same leg after the fix, same pin (`evidence/bhc-e2e/e2e-0.2.2-default.log`):

```
== the mob_drops rule: off gives no heart, on gives the heart ==
{"ok":true,"ticks":164}
gamerule mob_drops = false
{"ok":true,"ticks":168}
{"ok":true,"ticks":172}
{"ok":true,"ticks":176}
gamerule mob_drops=false: the zombie dropped 0 red and 0 miniature hearts (expected 0)
{"ok":true,"ticks":180}
gamerule mob_drops = true
{"ok":true,"ticks":184}
{"ok":true,"ticks":188}
{"ok":true,"ticks":192}
gamerule mob_drops=true: the same kill dropped 2 red hearts (expected 2)
{"ok":true,"ticks":195}
```

Both halves are needed: the `false` half is the reviewer's defect (red before the fix), and the
`true` half makes the leg fail-capable in the other direction — a hook that stopped adding hearts
would fail it, so the `false` half cannot pass by the drop table being broken.

### Pin move and version

The launcher at the campaign pin refuses a package whose `[native]` names another commit
(`ports/tools/launcher-game.sh` `check_pins`), and the last e2e was made at `0b14f8a`. The package
was therefore moved to the campaign pin before the red run:

```
$ cargo horizon-mod update --horizon 0a875da91dbb0fdcb7ba8c42c11341aa229af51a
Baubley Heart Canisters, from 0b14f8a to 0a875da: none of the 209 items it uses changed.
Pinned to Horizon 0a875da91dbb0fdcb7ba8c42c11341aa229af51a
```

`[native]` is now `0a875da91dbb0fdcb7ba8c42c11341aa229af51a` / mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`; `horizon-mod.toml` and `Cargo.toml` say **`0.2.2`**
(0.2.1 is the version on PR #1443, so this is a new version rather than an edit of it).

### Verification (0.2.2 at `0a875da`)

| Command | Evidence | Result |
|---|---|---|
| `cargo test --offline` | `evidence/bhc/sdk-0a875da/sdk-test.log` | **45 passed**, 0 failed — 41 runtime + 4 glue (`drop_call`, the new rule test, modifier id, category) |
| `cargo clippy --all-targets --offline -- -D warnings` | `sdk-clippy.log` | exit 0, **0 warnings** |
| `cargo fmt --check` | `sdk-fmt.log` | exit 0 |
| `cargo horizon-mod build` ×2 | `evidence/bhc-0.2.2/build-final-{1,2}.log` | exit 0, **`cmp`-identical** |
| package | `sha256sum; stat -c%s` | **39,108 B**, SHA-256 `dc2e679ffa5ce5474caf14a9087806c46599859662dc5fcee4469f86462bf5ad`, 53 entries, no packed `Cargo.lock` |
| `cargo horizon-mod check bhc.hmod` | `sdk-check.log` | `bhc 0.2.2 (native-mod, format native-1/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)`, exit 0 |
| `cargo horizon-mod fits bhc.hmod --build 0a875da` | `sdk-fits.log` | `0a875da  made for`, exit 0 |
| `cargo horizon-mod fits bhc.hmod --build 0b14f8a` | `sdk-fits.log` | `0b14f8a  fits`, exit 0 |
| `cargo horizon-mod fits bhc.hmod --build f00125f` | `sdk-fits.log` | `f00125f  fits`, exit 0 |
| `python3 ports/tools/verify-sdk-package.py bhc` | — | **1/1 package(s) verified**, exit 0 (45 tests read from the log) |
| `ports/tools/launcher-game.sh build bhc` | `evidence/bhc-0.2.2/launcher-build-{red,final}.log` | `native-0a875da-…` built and exported, `EXIT:0` |
| `tools/e2e.sh` (default) | `evidence/bhc-e2e/e2e-0.2.2-default.log` | **`PASS` + `EXIT:0`** |
| `MODE=control tools/e2e.sh` (the same Nightly, no package) | `e2e-0.2.2-control.log` | **`FAIL` + `EXIT:1`** |
| `SELFTEST=1 tools/e2e.sh` | `e2e-0.2.2-selftest.log` | **`FAIL` + `EXIT:1`** |
| the pre-fix run (red) | `e2e-0.2.2-red-mob-drops.log` | **`FAIL` + `EXIT:1`** |
| `python3 ports/tools/check-e2e-logs.py bhc-e2e --strict` | — | `logs=7 ok=7 missing-exit=0 bad-exit=0`, exit 0 |
| `python3 ports/tools/check-skills.py --notes ports/bhc` | — | `SKILLS GATE: PASS` |

All cargo/launcher/e2e steps ran through `ports/tools/build-slot.sh` with `CARGO_INCREMENTAL=0` and
no `--target-dir`; the e2e used the launcher's `/home` scratch `E2E_TMP`, never `/tmp`.

**Trap paid for once:** the package was first rebuilt without `rm -f Cargo.lock`, and
`cargo horizon-mod build` then packed the freshly generated `Cargo.lock` (41,438 B, 54 entries) —
the builder does not exclude it by itself. The delivered build removes `Cargo.lock` first, as this
port's `AGENTS.md` says, which is why the package is 53 entries and `verify-sdk-package.py`'s
"no packed Cargo.lock" check passes. The e2e legs above ran on the final 39,108 B package, not on
the 41,438 B one, and the `README.md`/`notes.md` edits were in the tree before that build.

**The PR's remaining red is the stager.** The current CI failure on #1443 is
`staging holds 900 files and automatic staging stops at 900` — a maintainer-side staging ceiling
(see `ports/_shared/HANDOVER.md` §9d), not a package defect. `cargo horizon-mod check` is green
here and the package is complete; the registry's `fetch.sh` step stays red until the digest is in
`staging` (`fetch.sh` reads only the upstream repo, never the author's release), which is the
maintainer's staging step and cannot be done from the port.

Skills: superpowers/using-superpowers,writing-plans,systematic-debugging,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

## Slice 4 (0.2.3) — the melted-heart chain, crafted and smelted in game (2026-11-22)

The gap this closes, quoted from the coverage table as it read before this slice (and from
`## Deviations and gaps` gap 5):

> | Miniature-heart recipes (melted-heart chain: `red_heart.json` = 8 `bhc:red_heart_melted` + `#c:hearts`) | **not ported** — the melted items/relic apple/wither bones are deferred (gap 5); a heart in a table crafts nothing, asserted |

It is the highest-value remaining family that still fits the ledger's **logic** tier: four plain
items, vanilla recipe types, and no block entity, menu, renderer or new hook. The heart that a
player can already eat is the mod's main consumable, and until this slice it could only be found
as a drop — now it can be made, which is what the jar's own progression is built on.

### What the artefact ships (and where it differs from the brief)

From the pack's own jar, `ports/_shared/licence-cache/baubley-heart-canisters-1.21.1-1.5.0.jar`
(the version the pack installs; the 1.4.3 analysis in `../_shared/upstream/bhc/FINDINGS.md` names
the same chain):

| Family | Jar files | Carried as |
|---|---|---|
| Four melted hearts | `assets/bhc/models/item/{red,yellow,green,blue}_heart_melted.json`, `textures/item/*_heart_melted.png`, lang keys `item.bhc.*_heart_melted` | `data/bhc/horizon/item/*_heart_melted.json` (stick template), `assets/bhc/items/*`, `assets/bhc/models/item/*`, the jar's 16×16 textures byte for byte, four lang keys, and the creative tab |
| Four smelting recipes | `data/bhc/recipe/*_heart_melted_from_smelting.json` | `data/bhc/recipe/*_heart_melted_from_smelting.json` |
| Six tier conversions | `*_heart_melted_from_<other>_heart_melted.json` | all six |
| Four heart recipes | `data/bhc/recipe/{red,yellow,green,blue}_heart.json` | all four, `###`/`#H#`/`###` with `H` = `#c:hearts` |
| The tag the heart recipes read | `data/c/tags/item/hearts.json` (the four hearts) | `data/c/tags/item/hearts.json` |

**Two counts in the brief are lower than the artefact, and the artefact wins:**

- **Cooking times are 100/200/300/400 ticks, not 100.** Red is 100 (the brief's assertion);
  yellow is 200, green 300, blue 400, with experience 0.1/0.3/0.7/1.0. All four are carried at the
  jar's values and each is asserted in game at its own time.
- **There are six tier-conversion recipes, not three**: 9 lower melted → 1 higher (shaped 3×3) and
  1 higher → 9 lower (shapeless), for red↔yellow, yellow↔green and green↔blue. Carrying only three
  would have invented a one-way chain the mod does not have; all six are carried and proved.

**The jar's ingredient objects cannot be loaded as written.** Every jar recipe writes
`"ingredient": {"item": "bhc:red_heart"}` / `"key": {"#": {"item": …}, "H": {"tag": "c:hearts"}}`.
Horizon's loader reads the *string* form: `Ingredient::parse`
(`crates/horizon-client/src/crafting.rs:54-77`) treats a `String` as an id or `#tag`, an array as
strings only, and an object via `parse_object`, which requires a NeoForge `type` and returns `None`
for a bare `{"item": …}` — so an object-form ingredient resolves to no item and the recipe is
dropped (`crafting_shaped`: `ok = false`, the file is skipped; smelting: `ing` is `None`, the
recipe is not pushed). The carried files therefore use the same meaning in the loader's spelling:
`"ingredient": "bhc:red_heart"`, `"#": "bhc:red_heart_melted"`, `"H": "#c:hearts"`. That is also
valid vanilla recipe JSON (the existing `canister.json` already used it). No alternative-list
ingredient is used anywhere.

**No Rust rule changed, and none was needed.** Smelting is a vanilla recipe type the engine serves
from data (`Recipes::cook`, `crafting.rs:1820-1835`, keyed by the ingredient's resolved items), and
the crafting recipes go through the same `Recipes::find` the empty `canister` recipe already used.
`src/runtime.rs` is byte-identical (`a854a78601f5…`, the 0.2.2 file) and `src/lib.rs` is untouched:
45 tests, the same four glue tests. `uses.json` is a scan of `src/`, so it is the table 0.2.2 had,
and the brief's "one furnace callback" is the *harness* leg that drives a furnace — there is no
mod-side callback to write, which is why the package's `uses.json` gained nothing.

### Red first: the new family is absent from the 0.2.2 package

The new legs were written before the content and run against the **0.2.2 export** still on disk
(`~/.cache/horizon-e2e/0a875da/bhc`, built from the previous package). Verbatim, the first
assertion that names the family
(`ports/_shared/evidence/bhc-e2e/e2e-0.2.3-red-melted-heart-chain.log`):

```
== every content item id is giveable, and an unknown id is refused ==
FAIL: the package did not provide bhc:red_heart_melted
EXIT:1
```

The same script on the 0.2.3 package is the green run below, so the leg is the red→green proof.

### Green: the ladder and the game

| Command | Evidence | Result |
|---|---|---|
| `cargo test --offline` | `evidence/bhc/sdk-0a875da-0.2.3/sdk-test.log` | **45 passed**, 0 failed (41 runtime + 4 glue; no test changed) |
| `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` | `…/sdk-clippy.log` | exit 0, **0 warnings** |
| `cargo horizon-mod build` ×4 (`rm -f Cargo.lock` before each) | `…/build-{1,2}.log` then `…/build-{3,4}.log` | exit 0; builds 1/2 `cmp`-identical, and 3/4 (after the README/notes wording went in — `README.md` is packed) `cmp`-identical too |
| two more builds from the final tree | `…/build-repeat.txt` | each **reproduces the delivered SHA-256 `2788a8ae…`** (`cmp` clean against the port-root package) |
| package | `sha256sum; stat -c%s` | **49,120 B**, SHA-256 `2788a8aed2b919abbbdd33278ed31e4629f40f83265af6376ab60457fa2ff3ae`, **84 entries**, no packed `Cargo.lock` |
| `cargo horizon-mod check bhc.hmod` | `…/sdk-check-fits.log` | `bhc 0.2.3 (native-mod, format native-1/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)`, `49120 bytes, SHA-256 2788a8ae…`, exit 0 |
| `cargo horizon-mod fits bhc.hmod --build 0a875da` | same log | `0a875da  made for`, exit 0 |
| `cargo horizon-mod fits bhc.hmod --build 0b14f8a` | same log | `0b14f8a  fits`, exit 0 |
| `python3 ports/tools/verify-sdk-package.py bhc` | — | **1/1 package(s) verified** (`runtime byte-identical a854a78601f5`, 45 tests) |
| `ports/tools/launcher-game.sh build bhc` | `evidence/bhc-e2e/launcher-build-0.2.3.log` | `Compiling bhc (1 of 1)` → `native-0a875da-839435ae8060` built and exported (a second build after the packed `README.md` changed; the first was `…-ddd18e748bd9`) |
| `tools/e2e.sh` (default) | `evidence/bhc-e2e/e2e-0.2.3-default.log` | **`PASS` + `EXIT:0`** |
| `MODE=control tools/e2e.sh` (the same Nightly, no package) | `…/e2e-0.2.3-control.log` | **`FAIL` + `EXIT:1`** |
| `SELFTEST=1 tools/e2e.sh` | `…/e2e-0.2.3-selftest.log` | **`FAIL` + `EXIT:1`** |
| the pre-content run (red) | `…/e2e-0.2.3-red-melted-heart-chain.log` | **`FAIL` + `EXIT:1`** |
| `python3 ports/tools/check-e2e-logs.py bhc-e2e --strict` | — | `logs=11 ok=11 missing-exit=0 bad-exit=0`, exit 0 |
| `python3 ports/tools/check-skills.py --notes ports/bhc` | — | `SKILLS GATE: PASS` |

Every cargo ladder and e2e step ran through `ports/tools/build-slot.sh` with `CARGO_INCREMENTAL=0`
and no `--target-dir`; the launcher build is the documented `ports/tools/launcher-game.sh build bhc`
(it compiles the mod in the launcher's own tree, then the legs lease a slot). The e2e used the
launcher's `E2E_TMP` under `~/.cache/horizon-e2e/scratch`, never `/tmp`. The delivered package was copied from `target/horizon-mod/bhc.hmod` to the port root
after the second `cmp`-identical build; `Cargo.lock` was removed before both builds (the 0.2.2
trap), so the package is 84 entries and `verify-sdk-package.py`'s "no packed Cargo.lock" check
passes. `README.md` travels **inside** the package, so the doc wording was finished before the last
pair of builds; the three e2e legs above ran against that final 49,120 B package
(`native-0a875da-839435ae8060`), not the earlier 48,723 B one.

#### The furnace leg (asserting the tick count from both sides)

A furnace at `2 64 3` is replaced before each case, primed with one heart in slot 0 and one coal in
slot 1, and read with `ctl container`. Each recipe is asserted **before and after** its
`cookingtime`, so a vanilla-default 200 ticks or an instant result fails one half:

```
== smelting: a red heart becomes a melted heart in 100 ticks, not before ==
  bhc:red_heart after ~70 of 100 ticks: input 1, output 0
  bhc:red_heart after ~130 of 100 ticks: input 0, output 1
  bhc:yellow_heart after ~170 of 200 ticks: input 1, output 0
  bhc:yellow_heart after ~230 of 200 ticks: input 0, output 1
  bhc:green_heart after ~270 of 300 ticks: input 1, output 0
  bhc:green_heart after ~330 of 300 ticks: input 0, output 1
  bhc:blue_heart after ~370 of 400 ticks: input 1, output 0
  bhc:blue_heart after ~430 of 400 ticks: input 0, output 1
== smelting: a stick has no smelting recipe and makes nothing ==
  stick after 140 ticks: input 1, output []
```

The stick is the live negative: the furnace is lit and ticking, so an output assertion that did not
read the recipe would see a product.

#### The table leg (`tools/craft_check.py`)

Fourteen recipes, each asserted on the result's id and count **and** on the grid being consumed;
two negatives (7 melted + 1 heart, and 8 iron + a heart). The heart recipes each put a *different*
colour in the centre, which is what proves the `c:hearts` tag matched rather than the result's own
id:

```
red_heart.json: 8 bhc:red_heart_melted + 1 bhc:blue_heart (#c:hearts) -> {"count": 1, "item": "bhc:red_heart", "slot": 200}
yellow_heart.json: 8 bhc:yellow_heart_melted + 1 bhc:red_heart (#c:hearts) -> {"count": 1, "item": "bhc:yellow_heart", "slot": 200}
green_heart.json: 8 bhc:green_heart_melted + 1 bhc:blue_heart (#c:hearts) -> {"count": 1, "item": "bhc:green_heart", "slot": 200}
blue_heart.json: 8 bhc:blue_heart_melted + 1 bhc:yellow_heart (#c:hearts) -> {"count": 1, "item": "bhc:blue_heart", "slot": 200}
7 melted hearts + 1 heart (the recipe needs all eight) -> null
  inventory after taking it -> {"bhc:yellow_heart_melted": 1}     (9 red melted → 1 yellow)
  inventory after taking it -> {"bhc:red_heart_melted": 9}        (1 yellow melted → 9 red)
  inventory after taking it -> {"bhc:green_heart_melted": 1}      (9 yellow melted → 1 green)
  inventory after taking it -> {"bhc:yellow_heart_melted": 9}     (1 green melted → 9 yellow)
  inventory after taking it -> {"bhc:blue_heart_melted": 1}       (9 green melted → 1 blue)
  inventory after taking it -> {"bhc:green_heart_melted": 9}      (1 blue melted → 9 green)
recipe PASS: … all four heart recipes … all six tier recipes … every case consuming its grid
```

The full log also shows the pre-existing canister case, the wrong-pattern negative, and the 8-iron
negative (`8 iron around a miniature heart (the recipe needs melted hearts) -> null`), all
unchanged.

Tally: the package now carries **15** recipe files — this slice's 14 (4 smelting + 6 tier
conversions + 4 heart recipes) plus slice 1's empty `canister` recipe — and the e2e crafts or smelts
every one of them.

### Documented behaviour, not a defectThe heart recipe's centre is the `c:hearts` tag, so `red_heart.json` can turn a red heart into a
red heart (8 melted + the red heart itself). That is upstream's shipped data — the tag has exactly
the four hearts — and it is a conversion (a tier's melted hearts plus one heart of any tier make
one heart of that tier), not a lossless recipe. No change is made; the e2e proves the tag by using
a different colour and does not assert the same-colour case.

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Four `*_heart_melted` items (models, 16×16 textures, lang, creative tab) | not ported | **tested** — every id giveable and read back in the item leg (fourteen ids now) |
| Four `*_heart_melted_from_smelting` recipes (100/200/300/400 ticks) | not ported | **tested** — `smelt_leg`: output id/count after the cook time, none before it, input consumed; a stick makes nothing |
| Six tier-conversion recipes | not ported | **tested** — `craft_check.py`, both directions, grid consumed |
| Four heart recipes (8 melted + `#c:hearts`) | not ported | **tested** — `craft_check.py`, each with a different colour in the centre; 7 melted → nothing |
| `data/c/tags/item/hearts.json` | not ported | **tested** — the four heart recipes match a heart of another colour, which is the tag |

Still `not ported`, unchanged: the coloured canister recipes (they need the relic apple and wither
bones), the amulet and Curios, patches/belts/weapons, the starting-health tweak. The dragon group
stays `blocked` for the reason in `## Slice 2 in game at 0b14f8a` (the engine never dispatches the
drop hook for the dragon's death).

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices


## Slice 5 top-up (0.2.4) — re-pin to `7ec3f5b` + the coloured-canister chain (2026-12-15)

GH-primary hosted slice (`ports/tools/gh-slice.sh`, `ROUTE_DECISION backend=github kind=full`,
GH core 87%). Gate first, evidence `ports/_shared/evidence/bhc-slice-topup/`.

**Scoped goal source.** The notes tail carries no `## Next slice` row, so the scoped goal is the
coverage gap row verbatim:

> | Coloured canister recipes (canister + heart + `bhc:relic_apple` + `#c:wither_bones`) | **not ported** — needs the deferred relic-apple/wither-bone items |

**Gate cites.** Licence: `licence-gate.py bhc` → `MIT status=ported -> dispatchable`, exit 0
(rank 0). Dispatch: `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an Update,
never an Add`. `precheck-mod.py bhc` exit 3 (already ported — continuation slice, do not scaffold).
Manifest re-measure: `horizon = "0a875da91dbb0fdcb7ba8c42c11341aa229af51a"` (retired pin),
version `0.2.3`, delivered `bhc.hmod` 49,120 B sha256 `2788a8ae…` — **recut verdict: recut
required**. Merge state: no open `bhc` PR (`gh pr list --search "bhc in:title" --state open` →
empty); registry `main` head is `0.2.3` with sha256 `2788a8ae…` (matches the old delivered
package), so `0.2.4` is unused. Author repo: `AdLf0208/baubley_heart_canisters` exists
(`gh repo view`); prior evidence adopted as baseline (45 tests, slice-4 legs) — no verified work
redone.

**Per-part verdicts at pin `7ec3f5b`.**

| Gap row | Verdict |
|---|---|
| Coloured canister recipes + relic-apple/wither-bone items | **landed** — 2 items, 9 recipes (2 relic patterns, wither bone + bonemeal, 4 shapeless canister steps, soul smithing), 5 tags (`c:wither_bones`, `c:gems/diamond|emerald|amethyst`, `c:nether_stars`, `c:storage_blocks/netherite`); string-form ingredients per the slice-4 loader finding; smithing via the engine's `smithing_transform` support |
| Green heart's dragon group | **blocked(loot_drops is never dispatched for the ender dragon's death — `tick_dragon_death` in `crates/horizon-client/src/game/mobs/dragon/death.rs` spawns orbs/portal only, no loot call at `7ec3f5b`)**; rule still carried + unit-tested |
| Relic apple eating (heal 20 + Resistance/Strength/Haste 60 s, `ItemRelicApple.java`) | **not ported** — the item is carried as the chain's ingredient only; eating is the next slice's family |
| Heart amulet / soul amulet / Curios GUI, patches, belts, weapons | **not ported** — unchanged (gap 5) |
| Starting-health base tweak | **not ported** — unchanged; needs a base-value write the modifier path does not express faithfully |

**Recut.** `ports/tools/repin-port.sh bhc --bump patch --apply`: `0a875da…` → `7ec3f5b46c…`,
version `0.2.3` → `0.2.4` (manifest + `Cargo.toml`), SDK staged at the new pin. No other manifest
line moved.

**Harness fix found by run `49664227250`.** `tools/e2e.sh` derived `PORT=$CLONE/ports/bhc` from
the campaign layout; in the flat hosted checkout that resolved above the repo root
(`missing package: /home/runner/work`, conclusion failure). `PORT` now defaults to the
script-relative port root (`tools/..`, correct in both layouts) with the campaign path as
fallback. That run is harness evidence only, not the family's red.

**Red → green.** Baseline intact: 45 tests (41 runtime + 4 glue). Red run `49666362170`
(legs only, no content): `FAIL: the package did not provide bhc:relic_apple`, `EXIT:1`.
Green run `49668894738` PASS; final-bytes run `49676813424` (after the README recount above,
package rebuilt) is the acceptance run on the exact delivered bytes.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build/prepare (final run) | `evidence/github-actions-probes/bhc/run-49676813424/` | all `EXIT:0`; **45 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.4-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.4-selftest.log` | **FAIL + `EXIT:1`** — `FAIL: SELFTEST: the zombie dropped 2 hearts, so the drop assertion is alive` |
| pre-content red (hosted) | run `49666362170` mirror | `FAIL: the package did not provide bhc:relic_apple` + `EXIT:1` |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical** (`cmp` clean), 55,994 B, sha256 `3735480a017ea236b5947c58c83da1fbcd8576cb144aa3f3dda7421084dcfb19`, 107 files, version-inside `0.2.4` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.4 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

New in-game lines (final run): both relic patterns craft `bhc:relic_apple` ×1; `wither_bone`
crafts ×6 from 3 bones + skull, one wither bone crafts 6 bone meal; the chain crafts
red→yellow→green→blue canisters with grids consumed and the no-wither-bone red step empty; the
soul smithing crafts one `bhc:soul_heart_canister` at result slot 650 (stick template empty).
Prior headline legs green in the same run (drops, gamerule, smelting, health/eat tables).
No screenshots: the harness captured no frames (headless text assertions only — no visual claim).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Coloured canister recipes (red/yellow/green/blue shapeless) | not ported | **tested** (0.2.4) — all four steps crafted in game, grids consumed, red-without-wither-bone empty |
| Soul canister smithing (`soul_heart_canister_smithing`, template `#c:hearts`) | not ported | **tested** (0.2.4) — smithed in game, inputs consumed; stick template empty |
| `bhc:relic_apple` item + its two recipes | not ported | **tested** (0.2.4) — both patterns crafted; eating **not ported** (ingredient only) |
| `bhc:wither_bone` item + recipes | not ported | **tested** (0.2.4) — ×6 from 3 bones + skull, ×6 bone meal back |
| Tags `c:wither_bones`, `c:gems/*`, `c:nether_stars`, `c:storage_blocks/netherite` | not ported | **tested** (0.2.4) — exercised by the chain above |

Still `not ported`: relic-apple eating, amulet/Curios/patches/belts/weapons, starting-health
tweak, wither-bone/echo-shard extra drops, soul heart crystal. Dragon group stays
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 6 top-up (0.2.5) — relic-apple eating (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-slice-relic/`.

**Scoped goal source.** The notes tail `## Next slice` verbatim (the row this slice lands):

> Relic-apple eating — the item now carried inert as a chain ingredient. Upstream
> `ItemRelicApple.finishUsingItem`: heal 20, eat-consume unless creative, Resistance II /
> Strength I / Haste I for 60 s. Tier fit: **logic** (one `ItemPart` use-duration/animation pair +
> finish hook, the miniature-heart shape already in `src/lib.rs`; `runtime.rs` gains the rule with
> red-first tests, baseline 45). In-game assertion: at 16/40 health in survival, `ctl use-item` on
> `bhc:relic_apple` → health exactly 36, count drops by one, max health unchanged; creative keeps
> the apple; a stick control heals nothing; `SELFTEST=1` inversion must end `EXIT:1`.

**Artefact correction (bytecode over the notes summary).** The pack jar
(`baubley-heart-canisters-1.21.1-1.5.0.jar`, `javap` on `ItemRelicApple.class`):
constructor `BaseItem(20, 0.8f)` = nutrition 20, saturation modifier 0.8,
`alwaysEdible` food; `finishUsingItem` server-side calls `LivingEntity.eat(...)`,
then adds `DAMAGE_RESISTANCE`, `DAMAGE_BOOST` and `DIG_SPEED` — each **1200 ticks
at amplifier 1** (`iconst_1` three times) — then `heal(20.0f)`. So all three are
level II (Resistance II / Strength II / Haste II), not Strength I / Haste I as the
summary above said; the bytecode wins. Vanilla food duration is 32 ticks.

**Gate cites.** Licence: `licence-gate.py bhc` → MIT dispatchable, exit 0 (rank 0).
Dispatch: `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an Update`,
exit 0. Manifest re-measure: already at pin `7ec3f5b…` (slice 5 recut), version
`0.2.4`, delivered `bhc.hmod` 55,994 B sha256 `3735480a…` — **no recut**; merge
state: no open `bhc` PR on the author repo or `horizon-mods`; registry `main` head
`0.2.4` (sha matches delivered) so **`0.2.5` is unused**. Author repo
`AdLf0208/baubley_heart_canisters` exists. Resume-check: slice-5 evidence adopted as
baseline (45 tests, green run on final bytes); no in-flight relic work (`relic` in
`src/` → none before this slice).

**Per-part verdicts at pin `7ec3f5b`** (all expressible, none `blocked`):

| Part | Verdict |
|---|---|
| Heal 20 + consume unless creative | **landed** — `runtime::use_relic_apple` + the existing finish hook |
| 32-tick food chew + eat pose | **landed** — `RelicApplePart` (`ItemPart`), the miniature-heart shape |
| Resistance/Strength/Haste II, 1200 ticks | **landed** — `Host::effect_key` + `LivingRef::add_effect` (`host/living.rs:357`, `host/keys.rs:28` at the pin) |
| Food nutrition/saturation (20 / 0.8) | **not ported** — the carried apple is a plain item whose heal the hook owns, exactly as the miniature hearts; recorded deviation, same shape as slice 3 |
| Dragon green-heart group | **blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)** — unchanged, out of scope |
| Amulet/Curios/patches/belts/weapons, starting-health tweak | **not ported** — unchanged (gap 5) |

**Red → green.** Baseline intact: 45 tests. Unit red: the four new runtime tests
before the rule existed — `error[E0425]: cannot find function use_relic_apple`,
`cargo_exit: 101` (`evidence/bhc-slice-relic/unit-red.log`). Hosted red (Circle
run `7fb88094…`, legs only on the 0.2.4 package):
`FAIL: relic apple heals 20 (16 -> 36): expected health 36, got 16`, `EXIT:1`.
First green attempt (Circle run `43153bdb…`) proved the behaviour in game —

```
health 36 (relic apple heals 20 (16 -> 36))
effects after eating: [{"amplifier":1,"duration":1178,"id":"resistance"},{"amplifier":1,"duration":1178,"id":"strength"},{"amplifier":1,"duration":1178,"id":"haste"}]
```

— then failed on a harness bug of this slice's (`effect_field`'s jq program was
double-quoted, so bash expanded `$e` under `set -u`: `line 168: e: unbound
variable`, `EXIT:1`). The leg is fixed (single-quoted jq); no src change. Circle
dispatch then answered HTTP 401 and the GitHub API secondary rate limit delayed
the GitHub-backend dispatch (both recorded in the gate log); the acceptance run
is the GitHub-backend run `49695071535` (`ROUTE_DECISION backend=github
kind=full override=--backend (route said circle)`), conclusion **success**,
`PASS` + `EXIT:0` on the exact delivered src bytes, inverted SELFTEST
`EXIT:1`. No `e2e-shots` artifact (the harness captured no frames — headless
text assertions only, no visual claim).

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49695071535) | `evidence/github-actions-probes/bhc/run-49695071535/` | all `EXIT:0`; **49 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.5-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.5-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 58,182 B, sha256 `e709883e3b697d1de929ff4ce6b5327b1940b3645fe2c6aabcd3564a24f6b712`, 107 files, version-inside `0.2.5` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.5 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Relic-apple eating (`ItemRelicApple.finishUsingItem`: heal 20, consume unless creative, Resistance/Strength/Haste II 1200 ticks) | not ported (ingredient only) | **tested** (0.2.5) — survival 16/40 → 36 with one consumed, max unchanged, all three effects read back at amplifier 1 / ~1200 ticks; stick after `effect clear` heals/applies nothing; creative keeps the apple |
| `bhc:relic_apple` item + its two recipes | tested (0.2.4) | unchanged, plus its `ItemPart` chew (32 ticks) |

Still `not ported`: food nutrition/saturation for the apple (deviation above),
amulet/Curios/patches/belts/weapons, starting-health tweak, wither-bone/echo-shard
extra drops, soul heart crystal. Dragon group stays
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 7 top-up (0.2.6) — the starting-health base tweak (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-startinghealth/`. Decision path **(a)** taken.

**Scoped goal source.** The notes tail `## Next slice` (slice 6) verbatim in
essence: the starting-health base tweak (`ConfigHandler.java:73-86`,
`StartingHealthHandler.java:16-22`) — grep the pin for a base-value write first;
if `LivingRef` cannot write the base (only modifiers), record `blocked(<symbol>)`
and take the wither-bone/echo-shard extra drops instead.

**Gate cites.** Licence MIT dispatchable exit 0; dispatch OURS-on-main Update
exit 0. Manifest re-measure: `0.2.5` at pin `7ec3f5b…`, delivered 58,182 B sha256
`e709883e…` (matches the 0.2.5 slice). Merge state: registry PR #2458 OPEN
(`Update bhc 0.2.5`, branch `submit/bhc-0.2.5`); registry `main` head `0.2.4`;
author-repo open PRs `[]` → next bump **`0.2.6` unused**. Pin surface:
`LivingRef::set_attribute_base(host, attribute, base)` exists
(`BackendMut::living_set_attribute_base`, `host/living.rs:532-537`: "Sets the
attribute's base value (`AttributeInstance.setBaseValue`)", clamped to range)
and `LivingRef::attribute_base` reads it back (`host/living.rs:158-162`).
Jar semantics (`javap`, 1.5.0): `StartingHealthHandler.setStartingHealth` on
`EntityJoinLevelEvent` — Player, not fake, `allowStartingHealthTweaks` (default
false) and `startingHealth > 0` (default 20) → `setBaseValue(startingHealth)`.

**What landed.** Config keys `allow_starting_health_tweaks` (false) and
`starting_health` (20, parsed clamp 0–1024 — the pin clamps to the attribute
range regardless). Pure rule `starting_health_base(config) -> Option<f64>`
(only when enabled and > 0). Glue: in `apply_health`, before the bonus
modifier is read, the base is written when it differs — so effective max is
base + canister bonus, joins and config reloads are both covered, and while
the tweak is off the base is never touched (a saved installed base persists,
as upstream's join-time write does). **Deviation:** upstream writes on join
only; the port re-checks each tick while enabled (writes only on difference),
so a reload applies within a tick instead of at the next join. Lowering the
base below current health clamps health through the existing gap rule.

**Red → green.** Baseline intact: 49 tests. Unit red: 3 new tests before the
rule — `E0425`/`E0609` (missing fn/fields), exit 101
(`evidence/bhc-startinghealth/unit-red.log`). Hosted red (GitHub run
`49697879864`, legs only on the 0.2.5 package):
`FAIL: starting-health base 30 plus 12 red canisters (+20) at effective max 50: expected max health 50, got 40`,
`EXIT:1`. Green final run `49700238992` (`ROUTE_DECISION backend=github
kind=full override=--backend (route said github)`; Circle dispatch answered
HTTP 401, recorded in the gate log), conclusion **success**:

```
max health 40 (starting-health leg baseline (tweak still off, 12 red canisters))
max health 50 (starting-health base 30 plus 12 red canisters (+20) at effective max 50)
max health base 30 (starting_health = 30 from config)
```

(the `/attribute … base get` parse is the "base exactly per config" read;
clearing the canisters then reads effective 30, and switching the tweak off
leaves base and effective at 30.) No `e2e-shots` artifact — headless text
assertions only, no visual claim.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49700238992) | `evidence/github-actions-probes/bhc/run-49700238992/` | all `EXIT:0`; **52 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.6-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.6-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 59,489 B, sha256 `89bc9a7c15dff5a34fa5b8aa49f4389155022dc152bf9eaf290b68e97f611f56`, version-inside `0.2.6` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.6 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Starting-health tweak (`StartingHealthHandler`: base = `startingHealth` on join when allowed) | not ported | **tested** (0.2.6) — config base 30 read back parsed, effective 50 with 12 red canisters on top, 30 alone after clearing, saved base persists at 30 with the tweak off |

Still `not ported`: wither-bone/echo-shard extra drops, amulet/Curios/patches/
belts/weapons, soul heart crystal, food nutrition/saturation for the apple.
Dragon group stays **blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 8 top-up (0.2.7) — wither-bone / echo-shard extra drops (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-drops/`.

**Scoped goal source.** The notes tail `## Next slice` (slice 7) verbatim:
wither-bone / echo-shard extra drops (`DropHandler.onEntityDrop`, 1.5.0 jar
bytecode) — wither skeleton rolls `boneDropRate` (0.18) → 1× `bhc:wither_bone`;
warden rolls `echoShardDropRate` (0.5) → 1× `minecraft:echo_shard`; logic tier,
baseline 52; rates 1.0 → exactly one each, zombie control none, rates 0 →
neither; `SELFTEST=1` inversion `EXIT:1`.

**Gate cites.** Licence MIT exit 0; dispatch OURS Update exit 0. Manifest:
`0.2.6` at pin `7ec3f5b…`, delivered 59,489 B sha256 `89bc9a7c…`. Merge state:
registry PR #2475 OPEN (`Update bhc 0.2.6`); registry `main` head `0.2.5` →
next bump **`0.2.7` unused**. Jar semantics (`javap` 1.5.0): `onEntityDrop` —
WitherSkeleton (and Tinkers' Construct not loaded) `nextDouble() < boneDropRate`
→ `spawnAtLocation(wither_bone, 1)`; Warden `nextDouble() < echoShardDropRate`
→ `spawnAtLocation(ECHO_SHARD, 1)`; rates `defineInRange(0.18, 0.0, 1.0)` /
`(0.5, 0.0, 1.0)` (`ConfigHandler$General`). Pin dispatch: `native_living_drops`
(`crates/horizon-client/src/game/native_hooks/living_drops.rs:29`) — the
existing e2e proves zombie/warden deaths reach `loot_drops` at `7ec3f5b`
(0.2.6 run green); the wither skeleton is the same monster death path. The
dragon stays **blocked(`loot_drops` never dispatched for dragon death at
`7ec3f5b` — `tick_dragon_death`, `death.rs:7`)**: per-source distinction.

**What landed.** Config `bone_drop_rate` (0.18) / `echo_shard_drop_rate` (0.5),
clamped 0–1. Pure rule `extra_drops(kind, config, next_percent)` — one draw,
only for the source kind; `mob_drops` config off rolls nothing. Glue: inside
the existing `loot_drops` MobDeath call, after the heart table, the extra
stack joins `event.drops` from the same level random. **Deviations:**
upstream spawns via `spawnAtLocation` beside the event (and skips the bone
under Tinkers' Construct); the port joins the drop list under the same
`mob_drops` config + world-gamerule gates the heart table honours (review
round 3 policy), and no Tinkers' Construct exists in this port's world.

**Red → green.** Baseline intact: 52 tests. Unit red: 7 new tests before the
rule — `E0425/E0422` (missing consts/fn/type), exit 101
(`evidence/bhc-drops/unit-red.log`). Hosted red (GitHub run `49705810938`,
legs only on the 0.2.6 package):
`FAIL: the wither skeleton dropped 0 bhc:wither_bone at rate 1.0, expected exactly 1`,
`EXIT:1`. Green final run `49708798755` (`ROUTE_DECISION backend=github
kind=full override=--backend (route said github)`), conclusion **success**:

```
wither skeleton at bone_drop_rate=1.0: dropped 1 bhc:wither_bone (expected 1)
zombie control at rates 1.0: dropped 0 wither bone and 0 echo shard (expected 0 and 0)
warden at echo_shard_drop_rate=1.0: dropped 1 echo shard and 2 red hearts (expected 1 and 2)
wither skeleton at bone_drop_rate=0.0: dropped 0 bhc:wither_bone (expected 0)
warden at echo_shard_drop_rate=0.0: dropped 0 echo shard (expected 0)
```

No `e2e-shots` artifact — headless text assertions only, no visual claim.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49708798755) | `evidence/github-actions-probes/bhc/run-49708798755/` | all `EXIT:0`; **59 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.7-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.7-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 61,106 B, sha256 `7bfea0c6f20cf976a95a8b1ff2e0427ef5fd603760bd0deaecd4b151f304e10e`, version-inside `0.2.7` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.7 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Wither-bone drop (wither skeleton, `boneDropRate` 0.18) | not ported | **tested** (0.2.7) — exactly 1 at rate 1.0, 0 at 0.0, zombie control 0 |
| Echo-shard drop (warden, `echoShardDropRate` 0.5) | not ported | **tested** (0.2.7) — exactly 1 at rate 1.0 beside the unchanged heart table, 0 at 0.0 |

Still `not ported`: amulet/Curios GUI, patches/belts/weapons, soul heart
crystal, food nutrition/saturation for the apple. Dragon group stays
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 9 top-up (0.2.8) — decision (b): amulet blocked, heart patches land (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-amulet/`. **Decision path (b)** taken.

**Scoped goal source.** The notes tail `## Next slice` (slice 8) verbatim: the
plain Heart Amulet — gate first from the jar inventory for a container/screen +
accessory-slot surface; if the pin cannot express it, record
`blocked(<symbol>)` with cites and take the next workable gap row (heart
patches, jar behaviour read first).

**Gate cites.** Licence MIT exit 0; dispatch OURS Update exit 0. Manifest:
`0.2.7` at pin `7ec3f5b…`, delivered 61,106 B sha256 `7bfea0c6…`. Merge state:
registry PR #2486 OPEN (`Update bhc 0.2.7`); registry `main` head `0.2.6` →
next bump **`0.2.8` unused**. Jar amulet (`javap`, 1.5.0): `ItemHeartAmulet`
extends `BaseItem`, implements `SoulContainerProvider` + Curios `ICurioItem`;
`use()` opens `HeartAmuletContainer` menu unless shift-held; `onEquip`/
`onUnequip` SlotContext; canisters stored in the `bhc:hearts` component
(4 slots plain, 5 soul); custom `HeartAmuletRecipe` serializer; own screens.
Pin parts: item-container provider **exists** (`register_item_container`;
`item_container_slots/insert/extract`), menus exist (`menu_part`,
`player_open_menu`), but **no Registrar API declares a mod equipment/
accessory slot** — only `mod_slot_will_change`/`mod_slot_changed`
notifications for engine-owned slots (`host/mod_slots.rs`); no slot
declaration in SDK parts or pin core/vocab (non-generated). Hence:

> **blocked(no Registrar API declares a mod equipment/accessory slot at
> `7ec3f5b` — only `mod_slot_will_change`/`mod_slot_changed` notifications
> exist; no mod-slot registration surface in `parts/`)** — the amulet's
> necklace equip cannot be expressed; re-check at every new pin before other
> work. Item-container storage and menus exist, so the block is the worn slot.

**Fallback landed: heart patches.** Jar (`ItemHeartPatch.use`): instant —
sound, server `addCooldown(item, seconds×20)`, `heal(amount)`, damage +1,
shrink iff damage ≥ maxDamage && !creative; heal half-hearts 2/6/10/20,
cooldowns 5/10/20/30 s, durability 20/25/30/50, recipes `" W "/"SHS"/" W "`
(wool `#minecraft:wool`, string `#c:strings`, tier heart). Pin parts present:
`use_item` ItemPart hook, `PlayerRef::set_item_cooldown` +
`item_cooldown_group`, `ItemStack::set_damage`, template
`minecraft:max_damage` + `minecraft:damage` (both required for the engine's
damageable check, `horizon-items properties::damageable`). Content: 4 items
(stick template, stack 1, damage components), jar textures byte-identical,
models/lang/creative tab, 4 recipes + port-supplied `c:strings` tag
(`minecraft:string` only — narrower than NeoForge's tag; recorded).
**Deviations:** no equip sound (instant hook), patch tooltip/cooldown bar
text not carried (engine cooldown still applies and blocks reuse).

**Red → green.** Baseline intact: 59 tests. Unit red: 5 new tests before the
rule — `E0425` (missing consts), exit 101 (`evidence/bhc-amulet/unit-red.log`).
Hosted reds (GitHub): `49715025452` failed in the patch leg on leftover relic
Resistance softening the measurement hits (harness fix: `effect clear`);
`49716257267` then failed cleanly at the family —
`FAIL: blue patch max_damage is 0, expected its durability 50` (missing
`minecraft:damage` component; template fix), `EXIT:1`. Behaviour attempt
`49719235991` proved heal/damage/cooldown in game, then failed the break spam
(held right-click at cooldown 0 re-fires instant uses — harness now taps);
`49721524344` flaked in the pre-existing recipe leg (menu closed mid-cases;
same bytes passed before and after). Green final run `49722560289`
(`ROUTE_DECISION backend=github kind=full override=--backend (route said
github)`), conclusion **success**:

```
held blue patch: {"count":1,"durability_left":50,"item":"bhc:blue_heart_patch","max_damage":50}
blue patch: healed 20 clamped, held damage 1 of 50
cooldown: second immediate use left damage at 1
red patch: damage 19 after 19 uses at cooldown 0
red patch: broke on the 20th use (durability 20)
```

All four patch recipes crafted in the same run (results read
max_damage/durability_left 20/25/30/50). No `e2e-shots` artifact — headless
text assertions only, no visual claim.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49722560289) | `evidence/github-actions-probes/bhc/run-49722560289/` | all `EXIT:0`; **64 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.8-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.8-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 71,375 B, sha256 `9db6ac7e099275e46d3bb68839235a6d04a4c3a0b6307cd98f966a2c44b2e4a0`, version-inside `0.2.8` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.8 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Heart Amulet / Soul Amulet + Curios GUI | not ported | **blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`)** — storage/menus exist, worn slot does not; re-check at new pins |
| Four `*_heart_patch` items + recipes | not ported | **tested** (0.2.8) — all four crafted; blue heals 20 clamped with exactly 1 damage/50, cooldown blocks immediate reuse, red breaks at 20 uses |
| `data/c/tags/item/strings.json` (port-supplied) | — | **tested** (0.2.8) — patch recipes match `minecraft:string` through it |

Still `not ported`: amulet/soul amulet (blocked above), Heartpulse belts
(same worn-slot family), Vitality Blade/Vigor Bow (container screens),
soul heart crystal, food nutrition/saturation for the apple. Dragon group
stays **blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 10 top-up (0.2.9) — soul heart crystal (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-soulcrystal/`.

**Scoped goal source.** The notes tail `## Next slice` (slice 9) verbatim:
re-check the amulet's blocked slot surface at the then-current pin; if still
absent, take the soul heart crystal from its jar inventory (item id, recipes,
use behaviour from class/lang/data cites), per-part pin gate; logic tier;
give/craft/use asserts at parsed values with a differential; SELFTEST EXIT:1.

**Amulet re-check (short).** Pin unchanged (`7ec3f5b…` in the manifest);
Registrar/slot-declaration grep over SDK `parts/` again finds no equipment/
accessory slot declaration (only dynamic-slot-count comments and registration
key helpers). **blocked(no Registrar API declares a mod equipment/accessory
slot at `7ec3f5b`) stands.**

**Gate cites.** Licence MIT exit 0; dispatch OURS Update exit 0. Manifest:
`0.2.8` at pin `7ec3f5b…`, delivered 71,375 B sha256 `9db6ac7e…`. Merge state:
registry PR #2501 OPEN (`Update bhc 0.2.8`); registry `main` head `0.2.7` →
next bump **`0.2.9` unused**. Jar crystal (`javap`/data, 1.5.0):
`SOUL_HEART_CRYSTAL` is a plain `BaseItem` (no dedicated class, no use
behaviour); recipe `soul_heart_crystal.json` shaped `#R#`/`YAG`/`#B#`
(4 echo shards, amethyst shard, the four hearts); upstream spends it in
`soul_heart_amulet.json` (`bhc:amulet_shapeless` — blocked family) and the
`blade_of_vitality`/`vigor_bow` recipes (weapons not ported — not carried).
Pin parts: plain content item + shaped recipe only (relic-apple precedent);
no Part/hook/cooldown/component needed. `Carried` ignores it automatically.

**Red → green.** Baseline intact: 64 tests (no src change this slice).
Hosted red (GitHub run `49724444165`, harness legs only on the 0.2.8 package):
`FAIL: the package did not provide bhc:soul_heart_crystal`, `EXIT:1`.
Green final run `49725658566` (`ROUTE_DECISION backend=github kind=full
override=--backend (route said github)`), conclusion **success**:

```
giveable: bhc:soul_heart_crystal
soul_heart_crystal.json: 4 echo shard + amethyst shard + blue/green/red/yellow hearts (#R#/YAG/#B#) -> {"count": 1, "item": "bhc:soul_heart_crystal", "slot": 200}
```

with the grid consumed asserted in `craft_check.py`; patch/relic/drops/
starting-health legs green in the same run. No `e2e-shots` artifact —
headless text assertions only, no visual claim.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49725658566) | `evidence/github-actions-probes/bhc/run-49725658566/` | all `EXIT:0`; **64 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.9-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.9-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 73,091 B, sha256 `4cf680f2f6a7b8d6f6f25bdb79ffb77386cbf3f8ddbf438189be06f8617f042e`, version-inside `0.2.9` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.9 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Heart Amulet / Soul Amulet + Curios GUI | blocked (0.2.8) | **blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`)** — re-checked short at unchanged pin, stands |
| `bhc:soul_heart_crystal` item + recipe | not ported | **tested** (0.2.9) — giveable (21 ids), crafted from 4 echo shards + amethyst + 4 hearts with grid consumed |
| Crystal spends (soul amulet conversion, blade/bow recipes) | not ported | **not ported** — consuming families blocked/unported; recipes not carried |

Still `not ported`: amulet/soul amulet (blocked), Heartpulse belts (worn-slot
family), Vitality Blade/Vigor Bow (container screens), food
nutrition/saturation for the apple. Dragon group stays
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 11 top-up (0.2.10) — decision (b): weapons blocked, relic food lands (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-vitality/`. **Decision path (b)** taken.

**Scoped goal source.** The notes tail `## Next slice` (slice 10) verbatim: the
Vitality Blade / Vigor Bow pair, gate first from the jar inventory; per-part
pin gate (held-stack storage, menu/screen from `use_item`, weapon behaviour
from the classes); if the screen/menu-from-item part is blocked, record
`blocked(<symbol>)` and take the relic apple's food nutrition instead.

**Gate cites.** Licence MIT exit 0; dispatch OURS Update exit 0. Manifest:
`0.2.9` at pin `7ec3f5b…`, delivered 73,091 B sha256 `4cf680f2…`. Merge state:
registry PR #2508 OPEN (`Update bhc 0.2.9`); registry `main` head `0.2.8` →
next bump **`0.2.10` unused**. Jar weapons (`javap`, 1.5.0):
`ItemBladeOfVitality extends SwordItem implements SoulContainerProvider`
(sneak+right-click opens its container; `EXTRA_DAMAGE_PER_HEART` attack
modifier from stored hearts via `ItemAttributeModifierEvent`);
`ItemVigorBow extends BowItem implements SoulContainerProvider`
(sneak+left-click opens; `customArrow` damage modifier, `releaseUsing`).
**Both recipes spend `bhc:soul_heart_amulet`** (+ crystal, stick/strings) —
the blocked amulet item. Pin parts: item-container provider and
`menu_part`/`player_open_menu` exist in principle, but the parity rule
forbids carrying recipes that cannot craft, and the held-item menu pattern
is unproven in-tree (the one `menu_part` port is block-backed). Hence:

> **blocked(bhc:soul_heart_amulet recipe ingredient — amulet family
> blocked(no Registrar API declares a mod equipment/accessory slot at
> `7ec3f5b`))** for both weapon recipes; weapons themselves not landed.

**Fallback landed: relic-apple food.** Upstream `BaseItem(20, 0.8f)` food
(nutrition 20, saturation modifier 0.8, always edible) applied by `eat()` in
`finishUsingItem`. Pin: `PlayerRef::feed(host, nutrition, modifier)`
(`host/players.rs:1442`, `FoodData.eat`: food clamp 20, saturation
`nutrition×modifier×2` capped at the food level). Runtime: `RelicUse` gains
`nutrition`/`saturation_modifier` (`RELIC_NUTRITION`/`RELIC_SATURATION_MODIFIER`);
glue feeds before effects/heal. No template food component (hook-owned eat,
miniature-heart precedent — a component would double-feed via the vanilla
path). Drain precedent: aquaculture e2e hunger effect (`30 255`).

**Red → green.** Baseline intact: 64 tests. Unit red: nutrition test before
the fields — `E0425/E0609`, exit 101 (`evidence/bhc-vitality/unit-red.log`).
Hosted red (GitHub run `49730699030`, legs only on the 0.2.9 package):
`drained: food 14 saturation 0.0` → `after eating: food 14 saturation 0.0` →
`FAIL: food after the relic apple is 14, expected exactly 20`, `EXIT:1`.
Green final run `49733023492` (`ROUTE_DECISION backend=github kind=full
override=--backend (route said github)`), conclusion **success**:

```
drained: food 13 saturation 0.0
after eating: food 20 saturation 20.0
```

No `e2e-shots` artifact — headless text assertions only, no visual claim.

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49733023492) | `evidence/github-actions-probes/bhc/run-49733023492/` | all `EXIT:0`; **65 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.10-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.10-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 73,549 B, sha256 `93d1d46cc88e314f44f2330ec1ecc56bc51054d80f4daf3c5366e49d9b37448b`, version-inside `0.2.10` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.10 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| Vitality Blade / Vigor Bow (+ recipes) | not ported | **blocked(bhc:soul_heart_amulet recipe ingredient — amulet family blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`))** — held-item menu surfaces exist in principle; recipes cannot craft |
| Relic apple food (`BaseItem(20, 0.8f)` eat) | not ported | **tested** (0.2.10) — drained food 13/saturation 0 → exactly 20 / 20.0 after eating |

Still `not ported`: amulet/soul amulet (blocked), Heartpulse belts (worn-slot
family), Vitality Blade/Vigor Bow (blocked above). Dragon group stays
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)**.

## Slice 12 top-up (0.2.11) — audit-close sweep: census complete, enchanted golden apple recipe lands (2026-12-16)

GH-primary hosted slice (`ports/tools/gh-slice.sh`). Gate first, evidence
`ports/_shared/evidence/bhc-auditcensus/`.

**Scoped goal source.** The slice-11 notes tail `## Next slice` verbatim:

> Re-check the blocked slot surface at the then-current pin first (standing
> instruction: a blocked row is re-checked at every new pin before other work).
> If still absent, audit-close with the unchanged-bytes proof (no bump) after
> inventorying the jar for any remaining small family — the blade reskin models
> (`jamiscus_blade`, `lash_blade`, `traverse_blade`) are unexplained and must be
> read from the jar (registry/classes), never guessed from names. In-game
> assertion if a slot surface lands: stored canisters + empty inventory →
> parsed max health exact with the inventory-scan differential (the slice-9
> amulet assertion), `SELFTEST=1` inversion ending `EXIT:1`.

**Gate cites** (`bhc-auditcensus/gate.log`). Licence MIT exit 0; dispatch OURS
on main Update exit 0. Manifest re-measure: `0.2.10` at pin `7ec3f5b46c…`
(**pin UNCHANGED** since 0.2.10), delivered 73,549 B sha256 `93d1d46c…`.
Merge state: registry PR #2508 OPEN, registry `main` head `0.2.8` → next bump
**`0.2.11` unused**. Slot surface re-gated **short** (same pin): the
Registrar/slot-declaration grep over SDK `parts/` finds only a dynamic-slot
comment and registration-key helpers, so **`blocked(no Registrar API declares a
mod equipment/accessory slot at 7ec3f5b)` stands**, and the dragon row
**blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)** stands.

**Jar-inventory census** (jar read from registry/classes and data, never from
names; 29 lang item ids, 37 recipes in the jar against 21 templates / 28
recipes in the port at census time):

| Jar family | Verdict |
|---|---|
| `blade_of_vitality`, `vigor_bow` items + recipes | **blocked(`bhc:soul_heart_amulet` recipe ingredient — amulet family blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`))** |
| `heart_amulet`, `soul_heart_amulet` items + recipes | **blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`)** — storage/menus exist, the worn slot does not |
| Four `*_heartpulse_belt` items + recipes (red shaped, three smithing) | **blocked(the same worn-slot family)** — `ItemHeartPulseBelt implements ICurioItem` with `onEquip`/`onUnequip` worn effects |
| Blade reskins `jamiscus_blade`, `lash_blade`, `traverse_blade` | **not-present-as-items** — model overrides on `blade_of_vitality` under predicate `bhc:easter_egg` 3/1/2 (`assets/bhc/models/item/blade_of_vitality.json`); no item/lang/registry ids, the variant belongs to the blocked blade family |
| `enchanted_golden_apple` recipe | **tested (0.2.11)** — the one gate-clean live family; landed |
| Green heart's dragon group | **blocked(`loot_drops` never dispatched for dragon death at `7ec3f5b`)** |

**What landed.** The jar's `data/bhc/recipe/enchanted_golden_apple.json`
(shape verified from the jar: `###`/`#A#`/`###`, `#` = `c:storage_blocks/gold`,
`A` = `minecraft:apple` → 1 `minecraft:enchanted_golden_apple`) carried as
`data/bhc/recipe/enchanted_golden_apple.json` in the loader's string-form
spelling (slice-4 finding: object-form ingredients are dropped), plus the
port-supplied `data/c/tags/item/storage_blocks/gold.json` (`minecraft:gold_block`,
which exists at the pin). The jar ships no `storage_blocks` tags, so the tag is
ours exactly as the netherite one is. The audit found **no other live defect**
and no other workable family, so the no-bump audit-close route does not apply:
this is a landed product change and the version bumps `0.2.10` → `0.2.11`.
No Rust changed; `runtime.rs` stays byte-identical and the baseline is 65 tests.

**Red → green.** Hosted red (GitHub run `49735086156`, legs only on the 0.2.10
package, mirrored at `evidence/github-actions-probes/bhc/run-49735086156/`):

```
FAIL: enchanted_golden_apple.json: 8 gold blocks (#c:storage_blocks/gold) around an apple: expected 1 minecraft:enchanted_golden_apple, got None
EXIT:1
```

Green final run `49764603737` (`ROUTE_DECISION backend=github kind=full`;
Circle token invalid/suspended, owner action to restore), conclusion
**success**, 65 passed, 0 warnings:

```
enchanted_golden_apple.json: 8 gold blocks (#c:storage_blocks/gold) around an apple -> {"count": 1, "item": "minecraft:enchanted_golden_apple", "slot": 200}
  inventory after taking it -> {"minecraft:enchanted_golden_apple": 1}
```

No `e2e-shots` artifact — the harness captured no frames (headless text
assertions only, no visual claim).

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

| Command | Evidence | Result |
|---|---|---|
| hosted fmt/clippy/unit/native-build (final run 49764603737) | `evidence/github-actions-probes/bhc/run-49764603737/` | all `EXIT:0`; **65 passed**, 0 failed; **0 warnings** |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-e2e/e2e-0.2.11-default.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-e2e/e2e-0.2.11-selftest.log` | **FAIL + `EXIT:1`** |
| package build ×2 | local bare `cargo horizon-mod build` | **byte-identical**, 74,125 B, sha256 `6f4c2586cd5286e5d878a81b67adc15f55480d3a7314bf77efea5f0457716f33`, 135 entries, version-inside `0.2.11` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | local | `bhc 0.2.11 (native-mod, native-1/7ec3f5b…/e59da909…, for 26.3)`, `7ec3f5b made for`, exit 0 |

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| `enchanted_golden_apple` recipe (+ `c:storage_blocks/gold`) | not ported | **tested** (0.2.11) — crafted in game: 8 gold blocks + apple → 1 enchanted golden apple, grid consumed |
| `bhc:yellow_heart_canister` recipe's enchanted apple ingredient | tested (0.2.4) with the item | unchanged — the same run still crafts the yellow canister |
| Blade/bow/amulet/belt families | blocked | **blocked** (census table above) — unchanged |

## Slice 13 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b` (2026-12-18)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-slotrecheck/`](../_shared/evidence/bhc-slotrecheck/) (`verdict.md`,
`slot-surface-greps.log`, `jar-amulet-belt-inventory.log`).

**Scoped goal source.** The slice-12 notes tail `## Next slice` verbatim: re-check the blocked
slot surface at the then-current pin first (standing instruction); if still absent, audit-close
with the unchanged-bytes proof (no bump).

**Gate cites.** Licence `licence-gate.py bhc` → `bhc: MIT  status=ported -> dispatchable`, exit 0.
Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an Update, never an Add`,
exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation slice). Manifest re-measure:
pin `7ec3f5b46c…` (unchanged since 0.2.4), version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256
`6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the same sha256; no open `bhc`
PR on `horizon-rust/horizon-mods` or the author repo. Next version if a family had landed:
`0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (exact greps in `slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | the 34 part registrars at `horizon-mod-vocab/generated/parts_modules.rs:85`; **no slot/equipment/accessory registrar** |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, not extensible (`horizon-core/src/equipment_slot.rs`) |
| `NamedSlotGroup` | storage only: "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:341-349`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes (`host/mod_slots.rs`) — no declaration |
| accessory route | `PlaceProvider`/`ItemPlace::Mod` mapping a mod's slots onto player-inventory slots (SDK `Charms` example, `parts/items.rs:463-465`) |
| jar family | Curios data: `data/bhc/curios/slots/heart_amulet.json`, `data/bhc/curios/entities/add_slot_heartamulet.json`, `data/curios/tags/item/{belt,heart_amulet}.json` |
| dragon death | `tick_dragon_death` (`crates/horizon-client/src/game/mobs/dragon/death.rs`) spawns orbs and the portal; no loot dispatch |

**Per-part verdicts (unchanged).**

| Part | Verdict |
|---|---|
| `bhc:heart_amulet` / `bhc:soul_heart_amulet` | **blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`)** |
| Four `bhc:*_heartpulse_belt` | the same worn-slot family |
| `bhc:blade_of_vitality` / `bhc:vigor_bow` | **blocked(`bhc:soul_heart_amulet` recipe ingredient)** |
| Green heart's dragon group | **blocked(`loot_drops` never dispatched for the dragon's death)** |

**Unchanged-bytes proof.** No source, data or manifest file changed; the delivered package is
74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (no in-game leg ran this slice: evidence-only pin re-check with no product bytes changed, and the amulet in-game leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (last hosted run 49764603737 ROUTE_DECISION backend=github kind=full; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 14 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, re-derived (2026-12-18)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotcheck/`](../_shared/evidence/bhc-topup-slotcheck/)
(`verdict.md`, `slot-surface-greps.log`, `gate.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch (slice 13's): re-check the
worn-slot surface at the then-current pin (standing instruction); if still absent, audit-close
with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish
an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation
slice). Manifest re-measure: pin `7ec3f5b46c…` (unchanged), version `0.2.11`, delivered
`bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the
same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the author repo. Next version if
a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | the 34 part registrars at `parts_modules.rs:85`; **0** slot/equipment/accessory registrars |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, not extensible (`horizon-core/src/equipment_slot.rs`) |
| `NamedSlotGroup` | storage only (`item/types.rs:341-358`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes, not declarations (`host/mod_slots.rs`) |
| accessory route | `ItemPlace::Mod` over player-inventory slots (SDK `parts/items.rs:464`) — storage, not a worn slot |
| dragon death | `tick_dragon_death` (`death.rs:7`) has no loot dispatch (grep exit 1) |

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**.

**Unchanged-bytes proof.** No source, data or manifest file changed; the delivered package is
74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (no in-game leg ran this slice: evidence-only pin re-check with no product bytes changed, and the amulet in-game leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (last hosted run 49764603737 ROUTE_DECISION backend=github kind=full; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 15 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, re-derived again (2026-12-18)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-amuletcheck/`](../_shared/evidence/bhc-topup-amuletcheck/)
(`verdict.md`, `slot-surface-greps.log`, `jar-family-inventory.log`, `gate.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch (slice 14's): re-check the
worn-slot surface at the next pin (standing instruction), then the amulet family in order; if
the surface is still absent, the re-check ends evidence-only with the unchanged-bytes proof
(no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish
an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation
slice). Manifest re-measure: pin `7ec3f5b46c…` (unchanged; the pin checkout HEAD is that same
commit), version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state:
registry `main` head `0.2.11` with the same sha256; no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo. Next version if a family had landed: `0.2.12`
(unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars, and **0** slot-registration functions across the whole SDK and pin `crates/` |
| `EquipmentSlot` / `equippable` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, not extensible; the `equippable` component names only those eight (`resource.rs:340-346`) and `can_equip` answers for them only |
| `NamedSlotGroup` | storage only (`item/types.rs:341-358`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes, not declarations (`host/mod_slots.rs`) |
| `PlaceProvider` / `ItemPlace::Mod` | a mod storage place "such as an accessory slot" (`block/item_place.rs:102`), registered by `place_provider` (`parts/items.rs:203`); the `Charms` example backs charm slots with player inventory slots (`:464-466`, `:500`) — no equip event, and named-group modifiers do not apply |
| menu half (exists) | `register_item_container` (`default_capabilities.rs:52`), `player_open_menu` (`host/players.rs:1184`), `open_menu` (`host/menus.rs:20`), `attach_menu_part` (`parts/menus.rs:61`), `MenuSlotPlace::ModItem` (`menu-slots.md:279-295`) |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement `ICurioItem` with `onEquip`/`onUnequip` (javap, `jar-family-inventory.log`); the blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) has no loot dispatch (grep exit 1) |

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Unchanged-bytes proof.** No source, data or manifest file changed; the delivered package is
74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 16 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, fourth re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-wornslot/`](../_shared/evidence/bhc-topup-wornslot/)
(`verdict.md`, `slot-surface-greps.log`, `jar-family-inventory.log`, `gate.log`, `pin-watch.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch (slice 15's): re-check the
worn-slot surface at the next pin (standing instruction), then the amulet family in order; if
the surface is still absent, the re-check ends evidence-only with the unchanged-bytes proof
(no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish
an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation
slice). Manifest re-measure: pin `7ec3f5b46c…` (unchanged; checkout HEAD identical), version
`0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry `main`
head `0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the author
repo. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **none** slot/equipment/accessory |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs:3-33`) |
| `equippable` / `can_equip` | the component names only those eight; `can_equip` vetoes/allows, it declares no slot (`hooks/can_equip.rs`) |
| `NamedSlotGroup` | storage only (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes, not declarations (`host/mod_slots.rs`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102`); the SDK `Charms` example backs slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:464-500`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` |
| dragon death | `tick_dragon_death` (`death.rs:7-70`) spawns XP orbs (gated by `mob_drops`), the roar and the portal; `grep -c loot dragon.rs` = **0** |

**Jar census (re-derived, 1.5.0 jar).** 29 lang item ids and 38 recipes in the jar; the port
carries 21 item templates and 30 recipes; the difference is exactly the eight unlanded ids
(`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`, `blade_of_vitality`,
`vigor_bow`) and their eight recipes. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Pin watch (informational).** `check-pin-updates.py` exit 2: Horizon tip `e1cde1fd25fc`,
**1662 commits ahead**; mixins tip `4b21053b4915`. A repin audit is the orchestrator's
decision; a read-only check of the tip's `parts/` shows no slot registrar there either.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered
package is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so
no bump and no hosted dispatch (the last hosted acceptance run on these exact bytes is
49764603737: `ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`,
inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 17 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, fifth re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotverify/`](../_shared/evidence/bhc-topup-slotverify/)
(`verdict.md`, `gate.log`, `pin-watch.log`, `slot-surface-greps.log`, `jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an
Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation slice).
Manifest re-measure: pin `7ec3f5b46c…` (unchanged since 0.2.4; checkout HEAD identical), version
`0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry `main` head
`0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the author repo.
Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`) |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes, not declarations (`host/mod_slots.rs`) |
| `PlaceProvider` / `ItemPlace::Mod` | a mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102`); the SDK `Charms` example backs slots with player-inventory slots (`parts/items.rs:464-500`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs`) spawns XP orbs, the roar and the portal; no loot dispatch |

**Jar census (re-derived, 1.5.0 jar).** 29 lang item ids and 38 recipes in the jar; the port
carries 21 item templates and 30 recipes; the difference is exactly the eight unlanded ids
(`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`, `blade_of_vitality`, `vigor_bow`)
and their eight recipes. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Pin watch (informational).** `check-pin-updates.py` exit 2: Horizon tip `e1cde1fd25fc`,
**1662 commits ahead**; mixins tip `4b21053b4915`. A repin audit is the orchestrator's decision.
A read-only GitHub-API listing of the tip's `parts/` shows no slot/equipment/accessory module
there either (`pin-watch.log`).

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 18 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, sixth re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotproof/`](../_shared/evidence/bhc-topup-slotproof/)
(`verdict.md`, `gate.log`, `pin-watch.log`, `slot-surface-greps.log`, `jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an
Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation slice).
Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical), version `0.2.11`, delivered
`bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the
same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the author repo. Next version if a
family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 34 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`) |
| `equippable` / `can_equip` | the component names only those eight (`resource.rs:340-346`); `can_equip` vetoes/allows, it declares no slot (`hooks/can_equip.rs`) |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications for a mod's own writes, not declarations (`host/mod_slots.rs`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102`); the SDK `Charms` example backs slots with player inventory slots (`parts/items.rs:464-500`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; no loot dispatch (`grep loot` in the dragon dir is empty) |

**Jar census (re-derived, 1.5.0 jar).** 29 lang item ids and 38 recipes in the jar; the port
carries 21 item templates and 30 recipes; the difference is exactly the eight unlanded ids
(`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`, `blade_of_vitality`, `vigor_bow`)
and their eight recipes. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Pin watch (informational).** `check-pin-updates.py`: Horizon tip `e1cde1fd25fc`, **1662 commits
ahead**; mixins tip `4b21053b4915`; the hook catalog is unavailable at one end, so a repin audit
is the orchestrator's decision. A read-only GitHub listing of the tip's `parts/` shows no
slot/equipment/accessory module there either (`pin-watch.log`).

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered
package is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no
bump and no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 19 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, seventh re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotregate/`](../_shared/evidence/bhc-topup-slotregate/)
(`verdict.md`, `gate.log`, `pin-watch.log`, `slot-surface-greps.log`, `jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`). Licence `licence-gate.py bhc` → `bhc: MIT  status=ported ->
dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main (status=ported): publish an
Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already ported; continuation slice).
Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical), version `0.2.11`, delivered
`bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the
same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the author repo. Next version if a
family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 34 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars, and 0 slot-registration functions across the whole SDK and pin `crates/` |
| `EquipmentSlot` / `EquipmentSlotGroup` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`); the groups are only those eight (`item/types.rs:316-340`) |
| `equippable` / `can_equip` | the component names only those eight; `can_equip` vetoes/allows, it declares no slot (`hooks/can_equip.rs`) |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:342-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:95-133`); the SDK `Charms` example backs slots with player inventory slots (`parts/items.rs:463-500`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow extend sword/bow as `SoulContainerProvider`, recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; no loot dispatch (`grep loot` in the dragon dir is empty) |

**Jar census (re-derived, 1.5.0 jar).** 29 lang item ids and 38 recipes in the jar; the port
carries 21 item templates and 30 recipes; the difference is exactly the eight unlanded ids
(`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`, `blade_of_vitality`, `vigor_bow`)
and their eight recipes. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Pin watch (informational).** `check-pin-updates.py` exit 2: Horizon tip `d9b585a84601`,
**1663 commits ahead** (moved from `e1cde1fd25fc` at the previous re-check); mixins tip
`4b21053b4915`; the hook catalog is unavailable at one end, so a repin audit is the orchestrator's
decision. A read-only GitHub listing of the tip's `parts/` shows 46 modules and no
slot/equipment/accessory module there either (`pin-watch.log`).

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, so no bump
and no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

## Slice 20 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, eighth re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotsweep/`](../_shared/evidence/bhc-topup-slotsweep/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/mods/bhc.toml?ref=main`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). Last hosted run on
`test/github-actions-bhc`: `49764603737` (success). Next version if a family had landed: `0.2.12`
(unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars, and **0** `register_*slot/equip/accessor` functions across the whole SDK and pin `crates/` |
| `EquipmentSlot` / `EquipmentSlotGroup` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`); the groups are only those eight (`item/types.rs:316-340`) |
| `equippable` / `can_equip` | the component names only those eight (`content/resource.rs:339-343`); `can_equip` vetoes/allows, it declares no slot (`hooks/can_equip.rs`) |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:342-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:9-25`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:95-133`); the SDK `Charms` example backs charm slots with player inventory slots (`parts/items.rs:464-501`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip`; blade/bow extend sword/bow as `SoulContainerProvider`, recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; `grep -c loot` over the dragon dir is 0 |

**Jar census (re-derived, 1.5.0 jar, sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the difference is exactly the eight
unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`, `blade_of_vitality`,
`vigor_bow`) and their eight recipes. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes. No code, test or failing leg existed this
slice, so `test-driven-development` and `systematic-debugging` were loaded per the brief but had
nothing to govern.

**Pin watch (informational).** `check-pin-updates.py` exit 2: Horizon tip `d9b585a84601`,
**1663 commits ahead**; mixins tip `4b21053b4915`; the hook catalog is unavailable at one end, so
a repin audit is the orchestrator's decision. A read-only GitHub listing of the tip's `parts/`
shows 46 entries and no slot/equipment/accessory module there either (`pin-watch.log`).

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/runtime.rs`, `src/lib.rs`, `horizon-mod.toml` and `Cargo.toml` are byte-identical to
the working tree (`cmp` clean), so no bump and no hosted dispatch (the last hosted acceptance run
on these exact bytes is 49764603737: `ROUTE_DECISION backend=github kind=full`, success, 65
tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 21 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, ninth re-derivation (2026-12-19)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotconfirm/`](../_shared/evidence/bhc-topup-slotconfirm/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`) |
| `equippable` / `can_equip` | the component names only those eight; `can_equip` vetoes/allows, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:344-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102`); the SDK `Charms` example backs its slots with player inventory slots (`parts/items.rs:467-505`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`) |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; `grep -c loot` = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes. Every other family is carried and in
the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Pin watch (informational).** `check-pin-updates.py` exit 2: Horizon tip `d9b585a84601`,
**1663 commits ahead**; mixins tip `4b21053b4915`; the hook catalog is unavailable at one end,
so a repin audit is the orchestrator's decision. The tip's `parts/` listing could not be read
this dispatch (GitHub API HTTP 403 rate limit) and no claim is made about it (`pin-watch.log`).

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md` are
byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

## Next slice

Re-check the worn-slot surface at the next pin (standing instruction), then the amulet family in
order: `bhc:heart_amulet` first (4-slot container + menu), `bhc:soul_heart_amulet` (5), the four
`*_heartpulse_belt`, and the `bhc:blade_of_vitality`/`bhc:vigor_bow` recipes once
`bhc:soul_heart_amulet` can craft. Gap lines: `blocked(no Registrar API declares a mod
equipment/accessory slot at 7ec3f5b)` and `blocked(bhc:soul_heart_amulet recipe ingredient …)`;
the dragon's green-heart group stays `blocked(loot_drops never dispatched for dragon death)`.
It fits the machines tier: item-container storage and menus exist; only the worn accessory slot
is missing. In-game assertion when a slot surface lands: equip the amulet holding four red
canisters with an empty inventory → parsed max health exactly 28 (base 20 + 4 × 2), the
inventory-scan differential (the same canisters carried outside the amulet give the same 8, never
16), and the `SELFTEST=1` inversion ending `EXIT:1`. If the surface is still absent, the next
pin's re-check again ends evidence-only with the unchanged-bytes proof (no bump).

## Slice 22 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, tenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotaudit/`](../_shared/evidence/bhc-topup-slotaudit/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact greps in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`) |
| `equippable` / `can_equip` | the component names only those eight (`content/resource.rs:340-344`); `can_equip` vetoes/allows, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102`); the SDK `Charms` example backs its slots with player inventory slots (`parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part` |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; `grep -c loot` = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes. Every other family is carried and in
the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**Pin watch (informational).** `check-pin-updates.py` timed out twice this dispatch (90 s and
150 s; network), so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin
is unchanged and a repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md` are
byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 23 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, eleventh re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck11/`](../_shared/evidence/bhc-topup-slotrecheck11/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo (`gh pr list` empty). The only running bhc-titled session at dispatch is this one, so
no other writer owns the port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum (`horizon-core/src/equipment_slot.rs`) |
| `equippable` / `can_equip` | the component names only those eight (`content/resource.rs:340-345`); `can_equip` vetoes/allows, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`hooks/mod_slot_will_change.rs:23`; `generated/mod_api_generated.rs:7564,7580`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage place "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container`, `player_open_menu`/`open_menu`, `attach_menu_part`, `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`death.rs:7`) spawns XP orbs, the roar and the portal; `grep -c loot` = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 180 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md` are
byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 24 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, twelfth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck12/`](../_shared/evidence/bhc-topup-slotrecheck12/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256; no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo (`gh pr list` empty). The only running bhc-titled session at dispatch is this one
(`opencode api GET /api/session/active` joined with `/api/session`), so no other writer owns the
port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs:3-12,24,36`) |
| `equippable` / `can_equip` | the component names only those eight (`content/resource.rs:340-345`); `can_equip` vetoes/allows, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 hits |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md` are
byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 25 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, thirteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck13/`](../_shared/evidence/bhc-topup-slotrecheck13/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only bhc-titled session
is this one (`ses_d6419b29affe…`), so no other writer owns the port. Next version if a family had
landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs:3-12,24,36`) |
| `equippable` / `can_equip` | the component names only those eight (`content/resource.rs:340-345`); `can_equip` vetoes/allows, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 hits |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33`, identical to the registry `main` 0.2.11 record, and its
embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md` are
byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

## Slice 26 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, fourteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck14/`](../_shared/evidence/bhc-topup-slotrecheck14/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only running bhc-titled
session is this one (`ses_d64123085ffe…`; `ses_d6419b29affe…` is idle), so no other writer owns
the port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:346-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs`; `generated/mod_api_generated.rs:7564,7580`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:104,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | slot-related names are only the `mod_slot_*` notifications, `ItemResource::equippable_slot`, `player_swap_with_equipment_slot` and `GetEnchantmentLevelForEvent.mod_slot`; no slot declaration/registrar |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 hits |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries), identical to the registry `main` 0.2.11 record,
and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`, `Cargo.toml` and `README.md`
are byte-identical to the working tree (`cmp` clean), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change)

## Slice 27 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, fifteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck15/`](../_shared/evidence/bhc-topup-slotrecheck15/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only running bhc-titled
session is this one (`ses_d640a32b3ffe…`; `ses_d64123085ffe…` is idle), so no other writer owns
the port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`horizon-mod-vocab/src/item/types.rs:347,351-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`horizon-mod-vocab/src/host/mod_slots.rs`; `horizon-mod-vocab/generated/mod_api_generated.rs:7564,7580`); the surface doc says "the game does not know these slots" |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`horizon-mod-vocab/src/block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 31 slot-related ids: only the `mod_slot_*` notification hooks/methods, `ItemResource::equippable_slot`, `player_swap_with_equipment_slot` and `GetEnchantmentLevelForEvent.mod_slot`; no slot declaration/registrar |
| jar family | Curios slot/entities/tags data; `ItemHeartAmulet`/`ItemSoulHeartAmulet`/`ItemHeartPulseBelt` implement Curios `ICurioItem` with `onEquip`/`onUnequip` (`javap`); blade/bow recipes spend `bhc:soul_heart_amulet` |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 hits |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
(`data/bhc/recipe/*.json`) in the jar; the port carries 21 item templates and 30 recipes; the set
difference is exactly the eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four
`*_heartpulse_belt`, `blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id
is absent from the jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 90 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the
registry `main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean), so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change)

## Slice 28 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, sixteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck16/`](../../_shared/evidence/bhc-topup-slotrecheck16/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only bhc-titled session is
this one (`ses_d6401d299ffe…`), so no other writer owns the port. Next version if a family had
landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`horizon-mod-vocab/src/item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`horizon-mod-vocab/src/host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`); the hook doc says "the game does not know these slots" |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`horizon-mod-vocab/src/block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:49`), `attach_menu_part` (`parts/menus.rs:60`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 95 slot/equip/accessor-related ids: vanilla-slot equipment handles/hooks (`EquipmentSlot`, `equippable_slot`, `can_equip`, `living_equipment_change`, render/menu-slot entries) and the `mod_slot_*` notification pair; no slot declaration or registrar |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean), so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change)

## Slice 29 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, seventeenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck17/`](../_shared/evidence/bhc-topup-slotrecheck17/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only bhc-titled session is
this one (`ses_d63f73f58ffe…`; `ses_d6401d299ffe…` is idle, absent from `/api/session/active`), so
no other writer owns the port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`); the hook doc says "the game does not know these slots" |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:49`), `attach_menu_part` (`parts/menus.rs:60`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 95 slot/equip/accessor-related ids: vanilla-slot equipment handles/hooks (`EquipmentSlot`, `equippable_slot`, `can_equip`, `living_equipment_change`, render/menu-slot entries) and the `mod_slot_*` notification pair; no slot declaration or registrar |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 hits |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. Every other family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 90 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean), so no bump and
no hosted dispatch (the last hosted acceptance run on these exact bytes is 49764603737:
`ROUTE_DECISION backend=github kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted
`SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 30 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, eighteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck18/`](../_shared/evidence/bhc-topup-slotrecheck18/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only bhc-titled session is
this one (`ses_d63efa9afffe…`, running), so no other writer owns the port. Next version if a
family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`); the hook doc says "the game does not know these slots" |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:49`), `attach_menu_part` (`parts/menus.rs:60`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 126 top-level slot/equip/accessor-related ids (428 with member fields): vanilla-slot equipment handles/hooks and the `mod_slot_*` notification pair; **0** declaration/registrar-shaped matches |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. All three worn-slot classes implement Curios `ICurioItem` with `onEquip`/`onUnequip`
(`javap`), and the jar ships Curios slot/entities/tags data. Every other family is carried and in
the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made.

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the
registry `main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`,
`horizon-mod.toml`, `Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp`
clean) with no product source newer than the package, so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 31 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, nineteenth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck19/`](../_shared/evidence/bhc-topup-slotrecheck19/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only active bhc-titled
session is this one (`ses_d63e63657ffe…`; `ses_d63efa9afffe…` is not active), so no other writer
owns the port. Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`); the hook doc says "the game does not know these slots" |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 428 slot/equip/accessor-related ids (126 top-level): vanilla-slot equipment handles/hooks and the `mod_slot_*` notification pair; **0** registrar/declaration-shaped matches (the `new_slot` ids are hotbar-switch event fields) |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id is absent from the
jar. All three worn-slot classes implement Curios `ICurioItem` with `onEquip`/`onUnequip`
(`javap`), and the jar ships Curios slot/entities/tags data. Every other family is carried and in
the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made
(`harness-inspection.log`).

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 180 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean) with no product
source newer than the package (`unchanged-bytes.log`), so no bump and no hosted dispatch (the
last hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 32 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, twentieth re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck20/`](../_shared/evidence/bhc-topup-slotrecheck20/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical),
version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256 `6f4c2586…6f33`. Merge state: registry
`main` head `0.2.11` with the same sha256 (`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on
`horizon-rust/horizon-mods` or the author repo (`gh pr list` empty). The only bhc-titled session is
this one (`ses_d63da70cdffe…`), so no other writer owns the port. Next version if a family had
landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`horizon-mod-vocab/src/host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`) |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`); the SDK `Charms` example backs its slots with player inventory slots (`horizon-mod-api/src/parts/items.rs:500-505`) — no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 126 matching ids (95 top-level, trait/type members included): vanilla-slot equipment handles/hooks and the `mod_slot_*` notification pair; **0** registrar/declaration-shaped matches; no `new_slot` equipment/accessory id |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -r loot` over the dragon dir = 0 |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id or recipe is absent
from the jar. All three worn-slot classes implement Curios `ICurioItem` with
`onEquip`/`onUnequip` (`javap`), and the jar ships Curios slot/entities/tags data. Every other
family is carried and in the coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call; no in-game leg ran
this slice (evidence-only), so no capture call was added and no visual claim is made
(`harness-inspection.log`).

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged and a
repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean) with no product
source newer than the package (`unchanged-bytes.log`), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 33 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, twenty-first re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck21/`](../_shared/evidence/bhc-topup-slotrecheck21/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical,
`git -C … rev-parse HEAD` = the pin), version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256
`6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the same sha256
(`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo (`gh pr list` empty). Next version if a family had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor` | **0** functions across the SDK and the pin `crates/` (grep exit 1, 0 matching lines) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:347,513`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes: the surface doc says "the game does not know these slots" (`horizon-mod-vocab/src/host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:7564,7580`) |
| `on_equip` | exists, but only hears a player's **vanilla** equipment slot (`head`, `chest`, `legs`, `feet`, `offhand`, `mainhand` on a hand swap) — `LivingEntity.onEquipItem`, no mod slot |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`), registered with `Registrar::place_provider` (`horizon-mod-api/src/parts/items.rs:1784-1788`); the SDK `Charms` example backs its slots with player inventory slots (`parts/items.rs:467-468`) — storage, no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 440 unique id-shaped strings match slot/equip/accessor/curio: the vanilla-slot equipment hooks/handles, the menu-slot machinery and the `mod_slot_*` notification pair; `new_slot` appears only as the hotbar-switch event field (`hook:player_switch_hotbar_slot_*.new_slot`) — **no id declares a new equipment/accessory slot** |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -ri loot` over the dragon dir = **0** |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id or recipe is absent
from the jar. All three worn-slot classes implement Curios `ICurioItem` with
`onEquip`/`onUnequip` (`javap`), and the jar ships Curios slot/entities/tags data
(`data/bhc/curios/…`, `data/curios/tags/item/…`). Every other family is carried and in the
coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call (0 matches in
`ports/bhc/tools/`); no in-game leg ran this slice (evidence-only), so no capture call was added
and no visual claim is made (`harness-inspection.log`).

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged at
`7ec3f5b` and a repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean) with no product
source newer than the package (`unchanged-bytes.log`), so no bump and no hosted dispatch (the
last hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 34 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, twenty-second re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck22/`](../_shared/evidence/bhc-topup-slotrecheck22/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical,
`git -C … rev-parse HEAD` = the pin), version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256
`6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the same sha256
(`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo (`gh pr list` empty). The only active bhc-titled session is this one
(`ses_d63c40297ffet8i9z6o97GKDwp`), so no other writer owns the port. Next version if a family
had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor/curio` | **0** functions across the SDK and the pin `crates/` (grep exit 1, 0 matching lines) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`horizon-mod-vocab/src/host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:1503-1504,7556-7560`) |
| `on_equip` | exists, but only hears a player's **vanilla** equipment slot (`head`, `chest`, `legs`, `feet`, `offhand`, `mainhand` on a hand swap) — `horizon-mod-vocab/src/hooks/on_equip.rs:16`; no mod slot |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`), registered with `Registrar::place_provider` (`horizon-mod-api/src/parts/items.rs:1959`); the SDK `Charms` example backs its slots with player inventory slots (`parts/items.rs:467-468`) — storage, no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 485 unique id-shaped strings match slot/equip/accessor/curio: the vanilla-slot equipment hooks/handles, the menu-slot machinery and the `mod_slot_*` notification pair; **0** registrar/declaration-shaped matches; `new_slot` appears only as the hotbar-switch event field; 0 accessory/curio-named ids |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -rni loot` over the dragon dir = **0** |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id or recipe is absent
from the jar. All three worn-slot classes implement Curios `ICurioItem` with
`onEquip`/`onUnequip` (`javap`), and the jar ships Curios slot/entities/tags data
(`data/bhc/curios/…`, `data/curios/tags/item/…`). Every other family is carried and in the
coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call (0 matches in
`ports/bhc/tools/`); no in-game leg ran this slice (evidence-only), so no capture call was added
and no visual claim is made (`harness-inspection.log`).

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged at
`7ec3f5b` and a repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean) with no product
source newer than the package (`unchanged-bytes.log`), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 35 re-check (no bump) — the amulet/accessory slot surface at `7ec3f5b`, twenty-third re-derivation (2026-12-22)

Pin-gated re-verification, **evidence only**: no product bytes changed, no version bump, no
hosted run dispatched. Evidence:
[`../_shared/evidence/bhc-topup-slotrecheck23/`](../_shared/evidence/bhc-topup-slotrecheck23/)
(`verdict.md`, `gate.log`, `registry-state.log`, `pin-watch.log`, `slot-surface-greps.log`,
`jar-family-inventory.log`, `harness-inspection.log`, `unchanged-bytes.log`, `final-gates.log`).

**Scoped goal source.** The notes tail `## Next slice` at dispatch: re-check the worn-slot surface
at the next pin (standing instruction), then the amulet family in order; if the surface is still
absent, the re-check ends evidence-only with the unchanged-bytes proof (no bump).

**Gate cites** (`gate.log`, `registry-state.log`). Licence `licence-gate.py bhc` → `bhc: MIT
status=ported -> dispatchable`, exit 0. Dispatch `dispatch-gate.py bhc` → `OURS on main
(status=ported): publish an Update, never an Add`, exit 0. `precheck-mod.py bhc` exit 3 (already
ported; continuation slice). Manifest re-measure: pin `7ec3f5b46c…` (checkout HEAD identical,
`git -C … rev-parse HEAD` = the pin), version `0.2.11`, delivered `bhc.hmod` 74,125 B sha256
`6f4c2586…6f33`. Merge state: registry `main` head `0.2.11` with the same sha256
(`gh api …/contents/mods/bhc.toml`); no open `bhc` PR on `horizon-rust/horizon-mods` or the
author repo (`gh pr list` empty). The only active bhc-titled session is this one
(`ses_d63bb14d1ffeOw6RM4kH2lsRzp`), so no other writer owns the port. Next version if a family
had landed: `0.2.12` (unused).

**Slot-surface re-check at `7ec3f5b`** (re-derived this dispatch; exact commands and output in
`slot-surface-greps.log`):

| Check | Measured at the pin |
|---|---|
| `Registrar` supertraits | 33 part registrars (`horizon-mod-vocab/generated/parts_modules.rs:85`); **0** slot/equipment/accessory/curio registrars |
| `register_*slot/equip/accessor/curio` | **0** functions across the SDK and the pin `crates/` (grep exit 1, 0 matching lines) |
| `EquipmentSlot` | vanilla's eight (`mainhand`…`saddle`), inventory 36–42, closed enum with no `#[non_exhaustive]` (`horizon-core/src/equipment_slot.rs`) |
| `equippable_slot` / `can_equip` | the component names only those eight (`horizon-mod-vocab/src/content/resource.rs:343-345`); `can_equip` (`hooks/can_equip.rs`) vetoes/allows a vanilla-slot placement, it declares no slot |
| `NamedSlotGroup` | storage only — "this is storage, not custom-slot behaviour … Equipment evaluators only match vanilla group names today" (`item/types.rs:345-352`) |
| `mod_slot_will_change`/`mod_slot_changed` | notifications a mod calls for its own writes, not declarations (`horizon-mod-vocab/src/host/mod_slots.rs:13,27`; `generated/mod_api_generated.rs:1503-1504,7556-7560`) |
| `on_equip` | exists, but only hears a player's **vanilla** equipment slot (`head`, `chest`, `legs`, `feet`, `offhand`, `mainhand` on a hand swap) — `horizon-mod-vocab/src/hooks/on_equip.rs:16`; no mod slot |
| `PlaceProvider` / `ItemPlace::Mod` | mod-owned storage "such as an accessory slot" (`block/item_place.rs:102,282`), registered with `Registrar::place_provider` (`horizon-mod-api/src/parts/items.rs:1959`); the SDK `Charms` example backs its slots with player inventory slots (`parts/items.rs:467-468`) — storage, no equip event |
| menu half (exists) | `register_item_container` (`parts/default_capabilities.rs:52`), `attach_menu_part` (`parts/menus.rs:61`), `player_open_menu` (`host/players.rs:1184`), `MenuSlotPlace::ModItem` (`item/menu_slot_place.rs:47`) |
| `surface.json` probe | 485 unique id-shaped strings match slot/equip/accessor/curio: the vanilla-slot equipment hooks/handles, the menu-slot machinery and the `mod_slot_*` notification pair; **0** registrar/declaration-shaped matches; `new_slot` appears only as the hotbar-switch event field; 0 accessory/curio-named ids |
| dragon death | `tick_dragon_death` (`game/mobs/dragon/death.rs:7`) spawns XP orbs, the roar and the portal; `grep -rni loot` over the dragon dir = **0** |

**Jar census (re-derived, 1.5.0 jar sha256 `f36958d8…a3d1`).** 29 lang item ids and 38 recipes
in the jar; the port carries 21 item templates and 30 recipes; the set difference is exactly the
eight unlanded ids (`heart_amulet`, `soul_heart_amulet`, four `*_heartpulse_belt`,
`blade_of_vitality`, `vigor_bow`) and their eight recipes, and no carried id or recipe is absent
from the jar. All three worn-slot classes implement Curios `ICurioItem` with
`onEquip`/`onUnequip` (`javap`), and the jar ships Curios slot/entities/tags data
(`data/bhc/curios/…`, `data/curios/tags/item/…`). Every other family is carried and in the
coverage table.

**Per-part verdicts (unchanged).** `bhc:heart_amulet` / `bhc:soul_heart_amulet` / the four
`*_heartpulse_belt`: **blocked(no Registrar API declares a mod equipment/accessory slot at
`7ec3f5b`)**; `bhc:blade_of_vitality` / `bhc:vigor_bow`: **blocked(`bhc:soul_heart_amulet`
recipe ingredient)**; the dragon's green-heart group: **blocked(`loot_drops` never dispatched
for the dragon's death)**. No coverage row changes.

**Harness inspection (pre-edit check).** `ports/bhc/tools/e2e.sh` launches the game with
`--offscreen` (line 317) but has no `ctl screenshot`/`SHOT_DIR` capture call (0 matches in
`ports/bhc/tools/`); no in-game leg ran this slice (evidence-only), so no capture call was added
and no visual claim is made (`harness-inspection.log`).

**`--shots` gate disclosure.** The `--shots` variants were also run: `check-slice.py bhc --strict
--shots` is green (exit 0), but `check-e2e-logs.py bhc --strict --shots` exits 1 with exactly two
**inherited pre-rule** problems on earlier recorded slices (`NO-CAPTURE`: the in-game harness has
no screenshot call; `NO-SHOTS`: green in-game logs recorded before the 2026-12-19 screenshot rule
carry no shots manifest under `ports/_shared/evidence/bhc/`). This slice ran no in-game leg, so it
produced neither; the non-`--shots` gates are the brief's Done-means set and are green
(`final-gates.log`).

**Pin watch (informational).** `check-pin-updates.py` exited 124 under a 120 s timeout (network),
so no claim is made about the upstream tip (`pin-watch.log`). The campaign pin is unchanged at
`7ec3f5b` and a repin audit is the orchestrator's decision.

**Unchanged-bytes proof.** No source, data, asset or manifest file changed; the delivered package
is 74,125 B sha256 `6f4c2586…6f33` (135 entries, 160,722 B uncompressed), identical to the registry
`main` 0.2.11 record, and its embedded `src/lib.rs`, `src/runtime.rs`, `horizon-mod.toml`,
`Cargo.toml` and `README.md` are byte-identical to the working tree (`cmp` clean) with no product
source newer than the package (`unchanged-bytes.log`), so no bump and no hosted dispatch (the last
hosted acceptance run on these exact bytes is 49764603737: `ROUTE_DECISION backend=github
kind=full`, success, 65 tests, `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL` + `EXIT:1`).

Visual: headless (evidence-only pin re-check: no product bytes changed so no in-game leg ran, and the amulet leg is blocked at the pin because no Registrar API declares a mod equipment/accessory slot), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full on the last hosted acceptance run 49764603737; no run dispatched this slice because it is an evidence-only pin re-check with no product bytes changed); single backend: no other backend tried

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/none (no Rust change; rust-best-practices loaded and applied to the read-only audit)

## Slice 36 (0.2.12) — the heart and soul amulets: item containers + mod inventory slots at `ee172b7` (2026-12-25)

GH-primary hosted slice (`ports/tools/gh-slice.sh`), Tier G primary, re-cut to the campaign pin
(`ee172b7b26ebc080a62d0914363e5e3c4de68c84` + horizon-mixins `4b21053b491513f3991272cca1898e39889de06c`,
launcher 0.2.123, game 26.4.1). Evidence:
[`../_shared/evidence/bhc-slice36-hy4/`](../_shared/evidence/bhc-slice36-hy4/) (`verdict.md`,
`gate.log`, `slot-surface.log`, `red-unit-51675227534.log`, `final-*.log`) and the mirrored runs
under [`../_shared/evidence/github-actions-probes/bhc/`](../_shared/evidence/github-actions-probes/bhc/).

**Scoped goal source.** The previous `## Next slice`: re-check the worn-slot surface at the next pin
(standing instruction), then the amulet family in order: `bhc:heart_amulet` first (4-slot container
+ menu), `bhc:soul_heart_amulet` (5), the four `*_heartpulse_belt`, and the
`bhc:blade_of_vitality`/`bhc:vigor_bow` recipes once `bhc:soul_heart_amulet` can craft.

**Gate cites** (`gate.log`). `licence-gate.py bhc` → MIT, ported → dispatchable, exit 0;
`dispatch-gate.py bhc` → OURS on main (Update), exit 0; `precheck-mod.py bhc` exit 3 (already
ported; continuation). Registry `main` head 0.2.11 (`6f4c2586…`), no open `bhc` PR; next version
**0.2.12**. Re-cut: `bash ports/tools/repin-port.sh bhc --bump patch --apply` → 0.2.12, `game =
"26.4.1"`, pins `ee172b7…`/`4b21053b…`, SDK staged from `ports/_shared/sdk/ee172b7/`.

**Slot surface at `ee172b7` — the first pin that supplies it** (`slot-surface.log`): the SDK now
carries `MenusRegistrar::inventory_slot(id, InventorySlotDefinition)`
(`horizon-mod-vocab/src/parts/menus.rs:185`), `trait InventorySlot { place, provenance_place,
may_place }` (`:17`), `InventorySlotDefinition::new/with_position/with_empty_sprite`,
`InventorySlotRefusal`, `ModPlace::new` and `ItemPlace::Nested`. The game draws and syncs mod
inventory slots on the survival inventory (`native_inventory_slots.rs:19`
`INVENTORY_EXTRA_SLOT_BASE = 2000`; `shows_inventory_extra_slots`; `inventory_extra_slot_pickup`
moves the cursor stack into a `PlaceProvider` place transactionally). This is the pin's
replacement for Curios: the previously blocked `blocked(no Registrar API declares a mod
equipment/accessory slot at 7ec3f5b)` row is now answered, so the amulet family landed.

**What landed (0.2.12).**
- Items `bhc:heart_amulet` and `bhc:soul_heart_amulet` (`data/bhc/horizon/item/*.json`, stick
  template, `max_stack_size: 1`), their item models (`assets/bhc/items/`, `assets/bhc/models/item/`),
  the jar's own MIT 16×16 textures `heart_amulet.png`/`soul_heart_amulet.png` (sha256 `85c996fe…`,
  `e43f1ccb…`) and the `slot/empty_heartamulet.png` sprite (`8f51ed7a…`), the six lang keys the jar
  ships (`item.bhc.heart_amulet`, `item.bhc.soul_heart_amulet`, `container.bhc.*`,
  `tooltip.bhc.heart_amulet`, `curios.identifier.heart_amulet`), both items in the creative tab,
  and the jar tags `data/bhc/tags/item/heart_amulets.json` + `data/c/tags/item/hearts.json`
  (already carried).
- Recipes: `heart_amulet.json` (shaped `S S`/`#H#`/` # `, `#`=`#c:glass_blocks/colorless`,
  `H`=`#c:hearts`, `S`=`#c:strings` → 1 `bhc:heart_amulet`) plus the port-supplied
  `data/c/tags/item/glass_blocks/colorless.json` (`minecraft:glass`); `soul_heart_amulet.json`
  (heart amulet + soul heart crystal → 1 soul amulet).
- Rust (`src/lib.rs`): both items are real item containers (`r.item_container(&key, …)` returning
  4 / 5 slots), `AmuletPlaceProvider` (`bhc:amulet`, `PlaceProvider` backed by
  `ItemPlace::Nested { parent: PlayerSlot { player, inv_slot }, slot }`), and five
  `AmuletSlot` inventory-slot definitions `bhc:heart_slot_0..4` at GUI `[180, 44 + 18·index]`
  (red, yellow, green, blue, soul; each `may_place` accepts only its own colour canister).
  `amulet_or_carried_canisters`: when a player carries an amulet its container slots are the
  authority for the health bonus (`bhc:extra_health`, 2 per stored canister, the same formula);
  with no amulet carried the carried-inventory scan stands in (documented fallback).
  Four new unit tests in `src/lib.rs` (`the_amulet_declares_upstreams_four_and_five_canister_slots`,
  `each_amulet_slot_accepts_only_its_own_colour_canister`, `an_amulet_place_key_is_stable_and_slot_scoped`,
  `inventory_numbers_map_to_player_place_numbers`); `src/runtime.rs` byte-identical.
- Harness (`tools/e2e.sh`): retired shared-binary defaults re-pointed to `horizon-ee172b7` and
  `26.4.1`; `SHOT_DIR`; a new `amulet_leg` (gamemode survival so `open-inventory` is the survival
  inventory, not the creative tab; moves the four red canisters into mod slot 2000; checks max
  health 28; the inventory-carry differential; the carried-outside-differential; then the soul
  amulet: 5 slots, four red in 2000 + one soul in 2004 → max health 30); two `ctl screenshot`
  frames taken in the same default leg; the `SELFTEST=1` drop inversion message now carries the
  template's `(selftest, must fail)` marker (the template requires it for `selftest_name=1`);
  `tools/craft_check.py` gained the two amulet recipes and a lone-heart-amulet negative.

**Upstream defects / deviations fixed or recorded.**
- **`bhc:amulet_shapeless` is not a Horizon recipe type.** The jar's `soul_heart_amulet.json`
  declares `"type": "bhc:amulet_shapeless"` (a custom serializer, `HeartAmuletRecipe`) with
  object-form ingredients; Horizon loads only vanilla recipe types, so carried as
  `minecraft:crafting_shapeless` with the two string ingredients — the same meaning, craftable in
  a vanilla table (proved in game: `heart_amulet + soul_heart_crystal → 1 soul_heart_amulet`).
- **Curios worn slot → mod inventory slots of the carried amulet.** The pin has no equipment /
  accessory slot declaration; the amulet's item container (`item_container` 4 / 5 slots) is shown
  as mod inventory slots 2000-2004 on the survival inventory and the container is the health
  bonus's authority while an amulet is carried (the inventory scan is the fallback when none is
  carried). This supersedes gap 1's "inventory scan instead of Curios" for the amulet case.
- **`bhc:blade_of_vitality` / `bhc:vigor_bow` recipes are now unblocked** (they spend the soul
  heart amulet, which now crafts) — their items and behaviour stay the next slice.
- Heartpulse belts: still not ported (the `*_heartpulse_belt` worn/regen behaviour is the next
  slice), and the dragon's green-heart group stays `blocked(loot_drops never dispatched for
  dragon death)`.

**Red → green (hosted, Tier G).** RED run **51675227534** (`red-unit-51675227534.log`): the new
tests fail to compile against the pre-slice package (`error[E0425]: cannot find function
`amulet_slot_count` / `slot_accepts` in this scope`, `EXIT:101`; e2e skipped, ladder red). GREEN
run **51709218290** (`ROUTE_DECISION backend=github kind=full`, conclusion **success**, logs
mirrored at `evidence/github-actions-probes/bhc/run-51709218290/`, key logs in
`evidence/bhc-slice36-hy4/final-*`):

| Step | Result |
|---|---|
| `fmt --check` | `EXIT:0` |
| `cargo test` | **69 passed**, 0 failed, 0 ignored, 0 doctests (`EXIT:0`) |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, **0 warnings** |
| package build ×2 | byte-identical (`BUILD_CMP=identical`), **83,412 B**, sha256 `c056313bd11476c37a054736303d47ba3dfd0b91905707e14950ef26f9863039` |
| `cargo horizon-mod check` | `EXIT:0` (`bhc 0.2.12 (native-mod, … for 26.4.1)`) |
| `cargo horizon-mod fits --build <pin>` | `EXIT:0` |
| `tools/e2e.sh` default (hosted) | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | **FAIL + `EXIT:1`** (`(selftest, must fail) the zombie dropped 2 hearts…`) |
| screenshot gate | `SHOT_GATE=PASS frames=2` |

Iterations before green, all mirrored: fmt import wraps (51679167340, 51680923664, 51685275598);
API-shape probes — `mod_api::ItemsHost` is not re-exported at the root and item-container reads
go through `ItemPlace::Nested` (51679746173, 51681833861, 51686973072); `slot_key` unit checks
(51688289411 XOR linearity, 51689542488 high UUID bits); clippy `question_mark` (51690381971);
harness opened the creative tab instead of the survival inventory (51690948914, 51696857210) and
a jq diagnostic exited 5 (51693143816); the `SELFTEST=1` message had no `(selftest, must fail)`
marker (51698537500); the red slot sat under the tutorial toast at the first position
(51706848387).

**Amulet transcript (default leg, `final-e2e-human-51709218290.log`):**

```
== amulet: the worn heart amulet holds four red canisters and grants 28 max health ==
max health 20 (amulet baseline (empty inventory))
max health 28 (four red canisters carried in the inventory (+8))
max health 20 (inventory cleared before equipping the amulet)
{"screen":"inventory","extra":[2000,2001,2002,2003]}
max health 28 (four red canisters in the heart amulet with an empty inventory (+8))
max health 28 (four more red canisters outside the amulet do not add another +8)
max health 20 (heart amulet and its canisters cleared)
== soul amulet: five canister slots (red yellow green blue soul), 5 canisters -> 30 max health ==
{"screen":"inventory","extra":[2000,2001,2002,2003,2004]}
max health 30 (five canisters in the soul amulet (four red + one soul, +10))
max health 20 (amulet and its canisters cleared)
```

Recipes (same run, `tools/craft_check.py`):

```
heart_amulet.json: 3 glass (#c:glass_blocks/colorless), 2 string (#c:strings) and a heart (#c:hearts) -> {"count": 1, "item": "bhc:heart_amulet", "slot": 200}
  inventory after taking it -> {"bhc:heart_amulet": 1}
soul_heart_amulet.json: heart_amulet + soul_heart_crystal (shapeless) -> {"count": 1, "item": "bhc:soul_heart_amulet", "slot": 200}
  inventory after taking it -> {"bhc:soul_heart_amulet": 1}
a lone heart_amulet has no soul amulet recipe -> null
```

**Visual evidence (read-open; `evidence/bhc/shots-verdict-51709218290.txt`).** Both frames come
from the same default e2e leg (`SHOT_DIR`), exported as `e2e-shots-51709218290` and mirrored to
`evidence/bhc/shots-51709218290/`: `bhc-amulet-inventory.png` (sha256
`4c817a331c25edec9952b6f59b17ce1d1b43a4b3f33a071da621455fb14ead7d`, 127,395 B) shows the survival
inventory with the Heart Amulet in the selected hotbar slot, the chat max-health readout 28.0 and
four mod slots to the right of the panel — the red slot holding the red heart canister stack (4),
the other three empty; `bhc-soul-amulet-inventory.png` (sha256
`ffd76b98e8e8663fef968aa53b3ef86ff7e70c72a9f59a2096754e3d5cdc9a30`, 130,022 B) shows the Soul
Amulet with five mod slots — red slot stack 4, three empty, bottom slot the purple soul canister —
and the chat readout 30.0. Read-open verdict recorded; PNGs deleted locally after the verdict, the
superseded runs' residual PNGs swept into `_shared/evidence/SCREENSHOT-HASHES.txt`; the
`shots-manifest.txt` text records stay.

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

| Command | Evidence | Result |
|---|---|---|
| hosted ladder (final run 51709218290) | `evidence/bhc-slice36-hy4/final-{fmt,unit,clippy}.log` | all `EXIT:0`; **69 passed**; **0 warnings** |
| package build ×2 + check + fits | `evidence/bhc-slice36-hy4/final-package-*.log`, `package-manifest.txt` | **byte-identical**, 83,412 B, sha256 `c056313b…`; `CHECK_EXIT=0`, `FITS_EXIT=0` |
| `tools/e2e.sh` default (hosted) | `evidence/bhc-slice36-hy4/final-e2e-human-51709218290.log` | **PASS + `EXIT:0`** |
| `SELFTEST=1` inverted (hosted) | `evidence/bhc-slice36-hy4/final-e2e-selftest-51709218290.log` | **FAIL + `EXIT:1`** |
| `SHOT_GATE` | `evidence/bhc-slice36-hy4/final-shot-gate.txt` | `SHOT_GATE=PASS run=51709218290 mod=bhc frames=2` |

### Coverage rows this slice changes

| Jar family | Was | Now |
|---|---|---|
| `bhc:heart_amulet` item + recipe + 4-slot container | blocked(no Registrar API declares a mod equipment/accessory slot at `7ec3f5b`) | **tested (0.2.12)** — crafted in a table (3 glass + 2 string + heart → 1, grid consumed), giveable, four mod inventory slots on the survival inventory, four red canisters in the red slot with an empty inventory → max health 28 (inventory differential 28; four more carried outside do not add another +8) |
| `bhc:soul_heart_amulet` item + recipe + 5-slot container | blocked(the same worn-slot family) | **tested (0.2.12)** — crafted (heart_amulet + soul_heart_crystal → 1), five mod inventory slots, four red + one soul canister → max health 30; a lone heart amulet crafts nothing |
| `data/bhc/tags/item/heart_amulets.json`, `data/c/tags/item/glass_blocks/colorless.json` | not carried | carried; the recipe test proves the glass tag matches `minecraft:glass` |
| Four `*_heartpulse_belt` items + recipes | blocked(the worn-slot family) | **not ported** — the block is lifted (mod inventory slots exist) but the belt family (items, red shaped + three smithing recipes, `HeartPulseHandler` regen behaviour) is the next slice |
| `bhc:blade_of_vitality`, `bhc:vigor_bow` | blocked(`bhc:soul_heart_amulet` recipe ingredient) | **blocked(items not ported)** — the recipe ingredient now crafts; the items and their held-container behaviour are a later slice |
| Green heart's dragon group | blocked(`loot_drops` never dispatched for dragon death) | unchanged |

Visual: screenshots read-open 2 frame(s), sha256 4c817a331c25edec9952b6f59b17ce1d1b43a4b3f33a071da621455fb14ead7d ffd76b98e8e8663fef968aa53b3ef86ff7e70c72a9f59a2096754e3d5cdc9a30, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run 51709218290, ladder+e2e success); single backend: no other backend tried

## Next slice

The four **`*_heartpulse_belt`** items and their recipes (gap lines: `Four *_heartpulse_belt items
+ recipes — blocked(the worn-slot family)` and coverage row `Heartpulse belts, Vitality Blade,
Vigor Bow — not ported`): `bhc:red_heartpulse_belt` (shaped `LLL`/`SRS`/`LLL`, `L` =
`#c:leathers` — a new port-supplied `data/c/tags/item/leathers.json` with `minecraft:leather`,
`R` = `bhc:red_heart_canister`, `S` = `#c:strings`), `yellow`/`green`/`blue_heartpulse_belt`
(smithing: template = previous belt, base = `bhc:red_heart_canister`? — read from the jar's own
files: base is the previous colour's canister, addition the next colour's canister per file),
items + textures/models/lang/creative tab, and the worn regeneration behaviour from
`HeartPulseHandler` (per-tier `HeartType.multiplier` healing on a tick interval while the belt is
carried/worn; the exact interval and health cap are read from the jar/upstream source, not
guessed). It fits the logic tier: items, vanilla recipes, a `player_tick_post` rule in the pure
core, and no new interface. In-game assertion: craft/a`ctl give` the red belt and load the
test's `bhc:red_heart_canister`; at reduced health, assert the belt's periodic heal raises
`ctl effects` health by exactly the tier amount over its interval (read back through
`/attribute` / `ctl effects`), a control stick in the same slot heals nothing, and the
`SELFTEST=1` inversion ends `EXIT:1`. `bhc:blade_of_vitality` / `bhc:vigor_bow` follow once the
belts land (their soul-amulet ingredient now crafts; their held-container behaviour needs
`can_equip`/held-item reads).
