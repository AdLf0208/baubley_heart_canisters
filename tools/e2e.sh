#!/usr/bin/env bash
# In-game check for Baubley Heart Canisters slices 1 to 3, at the SDK pin.
#
# The package is a flat `.hmod` the launcher compiles into the game
# (`ports/_shared/launcher-e2e.md`), so `GAME` must name a game built with it and
# `CONTROL_GAME` the same Nightly *without* it:
#
#   ports/tools/gh-slice.sh prepare (hosted) bhc
#   eval "$(ports/tools/hosted workflow env (gh-slice.sh) bhc)"
#   ports/tools/build-slot.sh run --job e2e-bhc --port ports/bhc --step e2e -- \
#       bash ports/bhc/tools/e2e.sh
#
# Upstream's formula (`HealthModifier.java:161`) is 2 health points per stored
# canister, capped per colour by `heartStackSize` (default 10). Slice 1 counts
# the canisters carried in the main inventory instead of a Curios amulet.
#
# The legs, in order, and the parity rule they answer (AGENTS.md, 2026-11-20):
#   1. every carried item id is `/give`-able and reads back, and an unknown id
#      is refused (items);
#   2. a zombie (hostile) drops the configured red hearts, a cow (passive, no
#      configured group) drops none, and a warden — upstream's overlap, a
#      monster *and* a boss with its own blue entry — drops red + yellow + blue
#      (loot/drop family, the differential);
#   2b. the world's `mob_drops` rule is honoured: with it off the same zombie
#      death adds no heart, with it on it adds the configured hearts again (the
#      engine clears the loot table but still dispatches `loot_drops`);
#   2c. the extra drops: wither skeletons roll `bone_drop_rate` for one
#      `bhc:wither_bone`, wardens roll `echo_shard_drop_rate` for one echo
#      shard — exactly one each at rate 1.0, neither for a zombie, neither
#      at rate 0 (0.2.7);
#   3. the carried `canister` recipe crafts exactly one `bhc:canister` from
#      4 iron + 1 bone, consumes them, and the crafted *empty* canister adds no
#      health (it is upstream's ingredient, not a heart canister); a heart in
#      the grid crafts nothing because the heart recipe needs melted hearts
#      (recipe family, `tools/craft_check.py`);
#   3b. the melted-heart chain: a furnace smelts one red heart into one
#      `bhc:red_heart_melted` at 100 ticks and not before (the recipe's
#      `cookingtime`, and a stick in the same furnace never produces), the
#      other three tiers at their own 200/300/400 ticks, the four heart recipes
#      (8 melted + any `#c:hearts` heart) and the six tier conversions craft
#      (slice 4, `tools/craft_check.py` and this file's furnace leg);
#   4. the canister health table: 1 red 22, 2 red 24, +blue 26, -blue 24,
#      12 red capped at 40, clear 20, and 24 survives a death (keepInventory)
#      and a full relaunch (slice 1);
#   5. the heart table: a creative use keeps the heart, a survival red heart at
#      16/40 heals exactly 20 and is consumed, a stick heals nothing, a
#      full-health survival use still consumes one, and max health never rises
#      from eating (slice 3);
#   6. the relic apple (0.2.5): at 16/40 in survival it heals exactly 20, is
#      consumed, leaves max health unchanged and applies Resistance II +
#      Strength II + Haste II (1200 ticks, amplifier 1, read back through
#      `ctl effects`); a stick after `effect clear` heals nothing and applies
#      nothing; a creative use keeps the apple; its food component also
#      restores nutrition 20 / saturation (modifier 0.8) on eat (0.2.10);
#   7. the starting-health base tweak: rewriting bhc.conf with
#      `allow_starting_health_tweaks = true` + `starting_health = 30` sets the
#      MAX_HEALTH base to 30 (parsed back through `/attribute … base get`),
#      canisters add on top (50 with 12 red), clearing them leaves 30, and
#      switching the tweak off leaves the saved base at 30;
#   8. the heart patches: instant heal by tier amount with +1 damage per use
#      (held damage/max_damage read back), the item cooldown blocks an
#      immediate reuse, and a red patch breaks on its 20th use (durability).
#
# MODE=control launches `CONTROL_GAME` (the same Nightly, no package) and runs
# the same item and drop assertions; they must fail there, so the run ends
# `EXIT:1` — that is the differential proving the package is what answers them.
# SELFTEST=1 keeps the default setup and inverts the drop assertion (the zombie
# must have dropped none), so it must fail: the counterfactual proving the
# assertion is alive.
set -euo pipefail

CLONE=${CLONE:-$(cd "$(dirname "$0")/.." && pwd)}
# Hosted (gh-slice) checkouts are flat: the port root is this script's parent
# directory. The campaign layout keeps the same shape (ports/bhc/tools/..), so
# prefer the script-relative port and fall back to the campaign path.
PORT=${PORT:-$(cd "$(dirname "$0")/.." && pwd)}
[ -f "$PORT/horizon-mod.toml" ] || PORT=${PORT:-$CLONE}
# The launcher exports the ctl beside the game; the campaign's shared ctl at the
# retired pin is only a fallback for a hand-run.
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-ee172b7/horizon-ctl}
GAME=${GAME:-$PORT/target/horizon-cargo/fast/horizon-client}
CONTROL_GAME=${CONTROL_GAME:-$CLONE/ports/_shared/bin/horizon-ee172b7/horizon-client}
RES=${RES:-${HORIZON_RES:-$HOME/.local/horizon-client/26.4.1}}
SOCK=${SOCK:-/tmp/opencode/bhc-e2e.sock}
E2E_TMP=${E2E_TMP:-/tmp/opencode}
MODE=${MODE:-default}
SELFTEST=${SELFTEST:-0}
WORLD=BHCE2E
CONTROL_WORLD=BHCControl
RED=bhc:red_heart_canister
BLUE=bhc:blue_heart_canister

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -x "$CONTROL_GAME" ] || { echo "missing control horizon-client: $CONTROL_GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }
[ -f "$PORT/horizon-mod.toml" ] || { echo "missing package: $PORT" >&2; exit 1; }

SCRATCH=$(mktemp -d "$E2E_TMP/bhc-home.XXXXXX")
SHOT_DIR=${SHOT_DIR:-$SCRATCH/shots}
mkdir -p "$SHOT_DIR"
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$SCRATCH/config"
rm -f "$SOCK"
# The game folder is the working directory: keep saves/options out of the port.
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
say() { echo "== $* =="; }

# `ctl state` does not expose max health at this pin; the vanilla attribute
# command reads the server body's computed value. Chat is newest first.
max_health() {
    ctl chat "/attribute @s minecraft:max_health get" >/dev/null
    ctl wait 5 >/dev/null
    ctl messages 5 | jq -r '.chat[0]' \
        | grep -oE 'is -?[0-9]+(\.[0-9]+)?' | head -1 | awk '{print $2}' | cut -d. -f1
}
# A vanilla `/attribute ... get` reply ("The player's movement speed is 0.1").
attribute_value() {
    ctl command "attribute @s $1 get" | jq -r '.chat | join(" ")' \
        | grep -oE 'is -?[0-9]+(\.[0-9]+)?' | head -1 | awk '{print $2}'
}
float_eq() {
    awk -v g="$1" -v w="$2" \
        'BEGIN { exit !(g != "" && (g - w) < 0.002 && (w - g) < 0.002) }'
}
# The modifier write can land a tick after the inventory change, so the value
# is polled for the expected float within a small tolerance (f32 bases).
expect_attribute_near() { # ATTRIBUTE EXPECTED LABEL
    local got tries=0
    while :; do
        got=$(attribute_value "$1")
        float_eq "$got" "$2" && break
        tries=$((tries + 1))
        [ "$tries" -lt 12 ] || break
        ctl wait 2 >/dev/null
    done
    if ! float_eq "$got" "$2"; then
        ctl command "attribute @s $1 get" >&2 || true
        fail "$3: expected $1 = $2, got ${got:-nothing}"
    fi
    echo "attribute $1 = $got ($3)"
}
# The attribute/heal write can land a tick after the use or the modifier set,
# so the exact value is polled for up to ~2 s instead of read once.
expect_health() {
    local got tries=0
    while :; do
        got=$(max_health)
        [ "$got" = "$1" ] && break
        tries=$((tries + 1))
        [ "$tries" -lt 10 ] || break
        ctl wait 2 >/dev/null
    done
    if [ "$got" != "$1" ]; then
        ctl state | jq -c '.player' >&2 || true
        fail "$2: expected max health $1, got ${got:-nothing}"
    fi
    echo "max health $got ($2)"
}
clear_item() {
    ctl chat "/clear @s $1" >/dev/null
    ctl wait 6
}
# Dropped item entities of one kind on the ground.
ground_item() {
    ctl entities 64 item \
        | jq --arg item "$1" \
            '[.entities[] | select(.kind == "item" and .item.item == $item) | .item.count] | add // 0'
}
# All dropped miniature hearts, whatever the colour.
hearts() {
    ctl entities 64 item \
        | jq '[.entities[] | select(.kind == "item" and (.item.item | test("^bhc:(red|yellow|green|blue)_heart$"))) | .item.count] | add // 0'
}
clear_items() {
    ctl command "kill @e[type=minecraft:item]" >/dev/null 2>&1 || true
    ctl wait 2
}
# Set a boolean game rule. `gamerule` refuses to "set" a rule to the value it
# already holds (`commands.gamerule.not_set`), so a scene sets the value it needs
# and then reads it back instead of assuming the previous scene left it alone.
set_rule() {
    ctl command "gamerule $1 $2" >/dev/null || fail "cannot set gamerule $1 to $2"
    ctl wait 2
}
# Read a boolean game rule back from the command's own reply ("Game rule
# mob_drops is currently set to false"), so the assertion is on the parsed
# value, never on the absence of an error.
expect_rule() {
    local reply got
    reply=$(ctl command "gamerule $1" | jq -r '.chat | join(" ")') \
        || fail "cannot query gamerule $1"
    got=$(printf '%s\n' "$reply" | grep -oE '(true|false)$' || true)
    [ "$got" = "$2" ] \
        || fail "gamerule $1 read back '${got:-nothing}' from [$reply], expected $2"
    echo "gamerule $1 = $got"
}
# Rewrite bhc.conf with the extra-drop rates set (the config service reloads
# it within a tick or so); everything else keeps the top-of-script values.
write_config_with_rates() {
    cat > "$SCRATCH/config/bhc.conf" <<EOF
heart_stack_size = 10
mob_drops = true
heart_drop_amount = 2
red_heart_drop_chance = 1.0
yellow_heart_drop_chance = 1.0
green_heart_drop_chance = 1.0
blue_heart_drop_chance = 1.0
heart_eating = true
red_heart_heal = 20
yellow_heart_heal = 40
green_heart_heal = 60
blue_heart_heal = 80
bone_drop_rate = $1
echo_shard_drop_rate = $2
EOF
}
# `ctl effects` reports the local player's live health (`allthetweaks` e2e).
health() { ctl effects | jq -r '.health'; }
# Active-effect counts/fields from `ctl effects` (`.effects.active[]`, short ids).
effect_count() { ctl effects | jq -r --arg e "$1" '[.effects.active[] | select(.id == $e)] | length'; }
effect_field() { ctl effects | jq -r --arg e "$1" --arg f "$2" '[.effects.active[] | select(.id == $e) | .[$f]] | first // "missing"'; }
item_count() { ctl inventory | jq -r --arg i "$1" '.counts[$i] // 0'; }
# How many of ITEM one slot group of the container at X Y Z holds.
container_item() {
    ctl container "$1" "$2" "$3" \
        | jq -r --arg i "$4" '[.slots[] | select(.item == $i) | .count] | add // 0'
}
# A fresh furnace at X Y Z (its block entity, so its slots, starts empty).
furnace_at() {
    ctl command "execute in minecraft:the_end run setblock $1 $2 $3 minecraft:air" >/dev/null
    ctl command "execute in minecraft:the_end run setblock $1 $2 $3 minecraft:furnace" >/dev/null
    ctl wait 3
}
# Put COUNT of ITEM in furnace slot SLOT (0 input, 1 fuel, 2 output).
furnace_put() {
    ctl command "execute in minecraft:the_end run item replace block $1 $2 $3 container.$4 with $5 $6" >/dev/null
    ctl wait 2
}
# One carried smelting recipe: one HEART + one coal in a furnace makes one
# OUTPUT, and the recipe's own cookingtime is asserted from both sides — the
# input is still there shortly before TICKS, and the output exists shortly
# after. A cookingtime of 200 (the vanilla default) or an instant result would
# fail one of the two halves.
expect_smelt() { # expect_smelt X Y Z HEART OUTPUT TICKS
    local x=$1 y=$2 z=$3 heart=$4 out=$5 ticks=$6 early still late
    furnace_at "$x" "$y" "$z"
    furnace_put "$x" "$y" "$z" 0 "$heart" 1
    furnace_put "$x" "$y" "$z" 1 minecraft:coal 1
    still=$(container_item "$x" "$y" "$z" "$heart")
    early=$(container_item "$x" "$y" "$z" "$out")
    [ "$still" = 1 ] && [ "$early" = 0 ] \
        || fail "the furnace was not primed with one $heart (input $still, output $early)"
    ctl wait $((ticks - 40))
    still=$(container_item "$x" "$y" "$z" "$heart")
    early=$(container_item "$x" "$y" "$z" "$out")
    echo "  $heart after ~$((ticks - 30)) of $ticks ticks: input $still, output $early"
    [ "$still" = 1 ] && [ "$early" = 0 ] \
        || fail "$heart finished before its $ticks-tick cookingtime (input $still, output $early)"
    ctl wait 60
    late=$(container_item "$x" "$y" "$z" "$out")
    still=$(container_item "$x" "$y" "$z" "$heart")
    echo "  $heart after ~$((ticks + 30)) of $ticks ticks: input $still, output $late"
    [ "$late" = 1 ] || fail "the $heart smelting recipe made $late $out, not 1"
    [ "$still" = 0 ] || fail "the smelted $heart was not consumed ($still left)"
}

# One instant-damage hit is 6 health. The 22-tick wait clears the 20-tick
# invulnerability frame, and natural regeneration is off in every health scene.
hit() { ctl command "effect give @s minecraft:instant_damage 1 0" >/dev/null; ctl wait 22; }
expect_current_health() {
    local got tries=0
    while :; do
        got=$(health | awk '{printf "%.0f", $1}')
        [ "$got" = "$1" ] && break
        tries=$((tries + 1))
        [ "$tries" -lt 10 ] || break
        ctl wait 2 >/dev/null
    done
    if [ "$got" != "$1" ]; then
        ctl effects >&2 || true
        fail "$2: expected health $1, got ${got:-nothing}"
    fi
    echo "health $got ($2)"
}
select_item() {
    ctl select "$1" >/dev/null || fail "cannot select $1"
    ctl wait 2
}
# A one-line dump of the values the max-health scenes depend on.
diag() {
    local m
    m=$(ctl command "attribute @s minecraft:max_health get" | jq -r '.chat | join(" ")')
    echo "diag: health=$(health) max=[$m] red_canisters=$(item_count bhc:red_heart_canister) blue_canisters=$(item_count bhc:blue_heart_canister) red_hearts=$(item_count bhc:red_heart)"
}

use_held() {
    local reply
    # The End's win/credits screen can be up after a quit/relaunch and
    # `use-item` refuses while a screen is open.
    ctl close >/dev/null 2>&1 || true
    ctl wait 2
    # A miniature heart is eaten over 30 ticks (1.5 s); hold past the
    # finish so the server completes the use, then let the count sync.
    if ! reply=$(ctl use-item --hold 1.7); then
        echo "use-item failed: $reply" >&2
        fail "cannot use the held item"
    fi
    ctl wait 6
}
# Top the player up to max health (instant health clamps to max). The relaunch
# respawns at the overworld spawn, where stray damage/regeneration can leave the
# starting health below max; the heart scenes need a known full-health start.
heal_full() {
    ctl command "effect give @s minecraft:instant_health 1 10" >/dev/null
    ctl wait 22
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" 2>/dev/null || true
    # Last line of every run: `check-e2e-logs.py` reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() { # launch WORLD [GAME]
    local world=${1:-$WORLD}
    local game=${2:-$GAME}
    rm -f "$SOCK"
    # `--offscreen`, not `--headless`: the recipe leg opens a crafting-table
    # menu, and a menu is a client screen that a renderer-less game never has
    # (`ctl screen` then never answers). The offscreen renderer keeps the run
    # windowless.
    "$CTL" --socket "$SOCK" launch \
        --game "$game" --world "$world" --seed 20261104 --creative --offscreen --wait \
        --resources "$RES" >"$SCRATCH/game-console.log" 2>&1
    ctl wait-ready 180
    ctl wait 10
    ctl command "execute in minecraft:the_end run tp @s 0.5 64 0.5" >/dev/null
    ctl wait 5
    ctl command "execute in minecraft:the_end run fill -4 63 -4 4 63 4 minecraft:stone" >/dev/null
    ctl command "execute in minecraft:the_end run tp @s 0.5 64 0.5" >/dev/null
    ctl wait 10
    # Keep the health measurements free of stray hostile damage.
    ctl command "kill @e[type=minecraft:enderman]" >/dev/null 2>&1 || true
    ctl wait 3
    # A quit/relaunch can leave a screen (the End's win/credits screen) up, and
    # `use-item` refuses while one is open; close whatever is there.
    ctl close >/dev/null 2>&1 || true
    ctl wait 2
}

# The item and drop legs, shared by the modded run and the control. They are the
# same commands on purpose: on `CONTROL_GAME` (no package) the ids are unknown
# and the zombie drops nothing, so the identical assertions fail.
item_and_drop_leg() {
    say "every content item id is giveable, and an unknown id is refused"
    ITEMS="bhc:canister bhc:red_heart bhc:yellow_heart bhc:green_heart bhc:blue_heart bhc:red_heart_melted bhc:yellow_heart_melted bhc:green_heart_melted bhc:blue_heart_melted bhc:red_heart_canister bhc:yellow_heart_canister bhc:green_heart_canister bhc:blue_heart_canister bhc:soul_heart_canister bhc:relic_apple bhc:wither_bone bhc:red_heart_patch bhc:yellow_heart_patch bhc:green_heart_patch bhc:blue_heart_patch bhc:soul_heart_crystal bhc:red_heartpulse_belt bhc:yellow_heartpulse_belt bhc:green_heartpulse_belt bhc:blue_heartpulse_belt"
    for item in $ITEMS; do
        ctl give "$item" 1 >/dev/null || fail "the package did not provide $item"
    done
    ctl wait 8
    for item in $ITEMS; do
        n=$(item_count "$item")
        [ "$n" -ge 1 ] || fail "$item was not in the inventory after /give"
        echo "giveable: $item"
    done
    ctl give bhc:not_a_heart 1 >/dev/null 2>&1 || true
    ctl wait 4
    [ "$(item_count bhc:not_a_heart)" -eq 0 ] \
        || fail "an unknown id was accepted: bhc:not_a_heart is in the inventory"
    echo "unknown id refused: bhc:not_a_heart"
    ctl chat "/clear @s" >/dev/null
    ctl wait 8

    say "mob drops: a configured zombie drops the configured red hearts"
    clear_items
    ctl command "summon minecraft:zombie 2 64 2" >/dev/null || fail "cannot summon the zombie"
    ctl wait 3
    ctl command "kill @e[type=minecraft:zombie]" >/dev/null || fail "cannot kill the zombie"
    ctl wait 3
    red_dropped=$(ground_item bhc:red_heart)
    if [ "$SELFTEST" = 1 ]; then
        [ "$red_dropped" -eq 0 ] \
            || fail "(selftest, must fail) the zombie dropped $red_dropped hearts, so the drop assertion is alive"
        echo "SELFTEST unexpectedly saw no drop"
        return 0
    fi
    [ "$red_dropped" -eq 2 ] || fail "$red_dropped red hearts dropped, expected the configured 2"
    echo "zombie dropped $red_dropped red hearts (configured amount 2)"
    [ "$(hearts)" -eq 2 ] || fail "unexpected extra heart drops: $(hearts)"

    say "mob drops: a non-configured cow drops no hearts"
    clear_items
    ctl command "summon minecraft:cow 2 64 2" >/dev/null || fail "cannot summon the cow"
    ctl wait 3
    ctl command "kill @e[type=minecraft:cow]" >/dev/null || fail "cannot kill the cow"
    ctl wait 3
    cow_hearts=$(hearts)
    [ "$cow_hearts" -eq 0 ] || fail "the passive cow dropped $cow_hearts hearts"
    echo "cow dropped $cow_hearts hearts (no configured group)"
    clear_items

    # The other three configured groups. The warden is upstream's overlap: its
    # entity type is a monster (red), it is in the boss set (yellow) and it has
    # its own blue entry (`DropHandler.java:85-109`). The dragon is its own
    # group and matches neither of the other two.
    say "mob drops: the warden is red + yellow + blue, the dragon is green"
    clear_items
    ctl command "summon minecraft:warden 2 64 2" >/dev/null || fail "cannot summon the warden"
    ctl wait 3
    ctl command "kill @e[type=minecraft:warden]" >/dev/null || fail "cannot kill the warden"
    ctl wait 5
    for heart in red yellow blue; do
        got=$(ground_item "bhc:${heart}_heart")
        [ "$got" -eq 2 ] || fail "the warden dropped $got ${heart} hearts, expected 2"
    done
    [ "$(ground_item bhc:green_heart)" -eq 0 ] || fail "the warden dropped green hearts"
    echo "warden dropped 2 red, 2 yellow, 2 blue and no green (monster + boss + its own entry)"
    clear_items

    # The green heart's dragon group is **blocked** at this pin, not skipped:
    # `loot_drops` never fires for the ender dragon because the dragon is not a
    # `Mob` — `EnderDragon.tickDeath`
    # (`crates/horizon-client/src/game/mobs/dragon/death.rs`) spawns its orbs and
    # the exit portal directly, and neither `native_loot_drops` nor
    # `native_living_drops` is called on that path. In game the dragon dies and
    # drops no item at all (probe: `dragon-gap.log`). The rule itself is carried
    # and unit-tested (`class_of`/`group_matches`), and the coverage table in
    # `notes.md` records the gap with the symbol.
}

# The world's `mob_drops` game rule (`/gamerule mob_drops`, on by default). The
# engine applies the rule by clearing a mob's loot table, but it still dispatches
# `loot_drops` and spawns whatever the hook adds — so a mod with a drop table of
# its own has to read the rule. Both halves run in one session: with the rule off
# the dying zombie must yield nothing, and with it on the same kill must yield the
# configured hearts again (so the off half cannot pass by the drops being broken).
game_rule_leg() {
    say "the mob_drops rule: off gives no heart, on gives the heart"
    set_rule mob_drops false
    expect_rule mob_drops false
    clear_items
    ctl command "summon minecraft:zombie 2 64 2" >/dev/null || fail "cannot summon the zombie"
    ctl wait 3
    ctl command "kill @e[type=minecraft:zombie]" >/dev/null || fail "cannot kill the zombie"
    ctl wait 3
    off_red=$(ground_item bhc:red_heart)
    off_all=$(hearts)
    echo "gamerule mob_drops=false: the zombie dropped $off_red red and $off_all miniature hearts (expected 0)"
    [ "$off_red" -eq 0 ] \
        || fail "mob_drops=false but the zombie dropped $off_red bhc:red_heart, so the rule was not honoured"
    [ "$off_all" -eq 0 ] || fail "mob_drops=false but $off_all miniature hearts dropped"

    set_rule mob_drops true
    expect_rule mob_drops true
    clear_items
    ctl command "summon minecraft:zombie 2 64 2" >/dev/null || fail "cannot summon the zombie"
    ctl wait 3
    ctl command "kill @e[type=minecraft:zombie]" >/dev/null || fail "cannot kill the zombie"
    ctl wait 3
    on_red=$(ground_item bhc:red_heart)
    echo "gamerule mob_drops=true: the same kill dropped $on_red red hearts (expected 2)"
    [ "$on_red" -eq 2 ] \
        || fail "mob_drops=true but the zombie dropped $on_red red hearts, expected the configured 2"
    clear_items
}

# The extra drops (`DropHandler.onEntityDrop`, 0.2.7): a wither skeleton rolls
# `bone_drop_rate` for one `bhc:wither_bone`, a warden rolls
# `echo_shard_drop_rate` for one `minecraft:echo_shard` — both beside the heart
# table in the same `loot_drops` call. At rate 1.0 each source kill must yield
# exactly one; a zombie (neither source) yields neither; at rate 0 neither
# source yields its extra. Rates are forced by rewriting bhc.conf (reload).
extra_drops_leg() {
    say "extra drops: wither bone and echo shard at rate 1.0, neither at rate 0"
    write_config_with_rates 1.0 1.0
    ctl wait 30
    clear_items
    ctl command "summon minecraft:wither_skeleton 2 64 2" >/dev/null || fail "cannot summon the wither skeleton"
    ctl wait 3
    ctl command "kill @e[type=minecraft:wither_skeleton]" >/dev/null || fail "cannot kill the wither skeleton"
    ctl wait 5
    bones=$(ground_item bhc:wither_bone)
    echo "wither skeleton at bone_drop_rate=1.0: dropped $bones bhc:wither_bone (expected 1)"
    [ "$bones" -eq 1 ] || fail "the wither skeleton dropped $bones bhc:wither_bone at rate 1.0, expected exactly 1"
    clear_items
    ctl command "summon minecraft:zombie 2 64 2" >/dev/null || fail "cannot summon the zombie"
    ctl wait 3
    ctl command "kill @e[type=minecraft:zombie]" >/dev/null || fail "cannot kill the zombie"
    ctl wait 3
    zbones=$(ground_item bhc:wither_bone)
    zshards=$(ground_item minecraft:echo_shard)
    echo "zombie control at rates 1.0: dropped $zbones wither bone and $zshards echo shard (expected 0 and 0)"
    [ "$zbones" -eq 0 ] || fail "the zombie dropped $zbones bhc:wither_bone, but it is not a source"
    [ "$zshards" -eq 0 ] || fail "the zombie dropped $zshards echo shard, but it is not a warden"
    clear_items
    ctl command "summon minecraft:warden 2 64 2" >/dev/null || fail "cannot summon the warden"
    ctl wait 3
    ctl command "kill @e[type=minecraft:warden]" >/dev/null || fail "cannot kill the warden"
    ctl wait 5
    shards=$(ground_item minecraft:echo_shard)
    whearts=$(ground_item bhc:red_heart)
    echo "warden at echo_shard_drop_rate=1.0: dropped $shards echo shard and $whearts red hearts (expected 1 and 2)"
    [ "$shards" -eq 1 ] || fail "the warden dropped $shards echo shard at rate 1.0, expected exactly 1"
    [ "$whearts" -eq 2 ] || fail "the warden's heart table changed beside the extra drop: $whearts red hearts"
    write_config_with_rates 0.0 0.0
    ctl wait 30
    clear_items
    ctl command "summon minecraft:wither_skeleton 2 64 2" >/dev/null || fail "cannot summon the wither skeleton"
    ctl wait 3
    ctl command "kill @e[type=minecraft:wither_skeleton]" >/dev/null || fail "cannot kill the wither skeleton"
    ctl wait 5
    bones0=$(ground_item bhc:wither_bone)
    echo "wither skeleton at bone_drop_rate=0.0: dropped $bones0 bhc:wither_bone (expected 0)"
    [ "$bones0" -eq 0 ] || fail "the wither skeleton dropped $bones0 bhc:wither_bone at rate 0.0"
    clear_items
    ctl command "summon minecraft:warden 2 64 2" >/dev/null || fail "cannot summon the warden"
    ctl wait 3
    ctl command "kill @e[type=minecraft:warden]" >/dev/null || fail "cannot kill the warden"
    ctl wait 5
    shards0=$(ground_item minecraft:echo_shard)
    echo "warden at echo_shard_drop_rate=0.0: dropped $shards0 echo shard (expected 0)"
    [ "$shards0" -eq 0 ] || fail "the warden dropped $shards0 echo shard at rate 0.0"
    write_config_with_rates 0.18 0.5
    ctl wait 10
    clear_items
}

# The melted-heart chain's furnace half: each carried smelting recipe, at its
# own cookingtime (the jar's 100/200/300/400 ticks, `data/bhc/recipe/
# *_heart_melted_from_smelting.json`). One furnace is reused, replaced before
# every case. A stick in the same furnace is the control: it has no smelting
# recipe, so the output slot must stay empty — that is what makes the output
# assertion read the recipe rather than the furnace's clock.
smelt_leg() {
    say "smelting: a red heart becomes a melted heart in 100 ticks, not before"
    expect_smelt 2 64 3 bhc:red_heart bhc:red_heart_melted 100
    expect_smelt 2 64 3 bhc:yellow_heart bhc:yellow_heart_melted 200
    expect_smelt 2 64 3 bhc:green_heart bhc:green_heart_melted 300
    expect_smelt 2 64 3 bhc:blue_heart bhc:blue_heart_melted 400

    say "smelting: a stick has no smelting recipe and makes nothing"
    furnace_at 2 64 3
    furnace_put 2 64 3 0 minecraft:stick 1
    furnace_put 2 64 3 1 minecraft:coal 1
    ctl wait 140
    stick_in=$(container_item 2 64 3 minecraft:stick)
    stick_out=$(ctl container 2 64 3 \
        | jq -r '[.slots[] | select(.slot == 2 and .item != null) | .item] | join(",")')
    echo "  stick after 140 ticks: input $stick_in, output [$stick_out]"
    [ "$stick_in" = 1 ] || fail "the control stick was consumed by the furnace"
    [ -z "$stick_out" ] || fail "a stick smelted into $stick_out without a recipe"
}

# The amulet family (the ee172b7 mod inventory-slot surface). A heart amulet
# holds four canisters in its own container, exposed as the mod inventory slots
# 2000..2003; the soul amulet adds slot 2004. The health bonus counts the worn
# amulet alone, so carrying the same canisters outside it never doubles the bonus.
amulet_leg() {
    say "amulet: the worn heart amulet holds four red canisters and grants 28 max health"
    # The mod inventory slots live on the survival inventory screen; in creative
    # pressing E opens the creative tab screen instead, which has no mod slots.
    ctl command "gamemode survival @s" >/dev/null
    ctl wait 4
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    expect_health 20 "amulet baseline (empty inventory)"

    # Differential A: the same four canisters carried outside the amulet.
    ctl give "$RED" 4 >/dev/null || fail "cannot give four red canisters"
    ctl wait 6
    expect_health 28 "four red canisters carried in the inventory (+8)"
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    expect_health 20 "inventory cleared before equipping the amulet"

    ctl give bhc:heart_amulet 1 >/dev/null \
        || fail "the package did not provide bhc:heart_amulet"
    ctl give "$RED" 4 >/dev/null
    ctl wait 6
    [ "$(item_count bhc:heart_amulet)" -eq 1 ] \
        || fail "bhc:heart_amulet was not in the inventory"
    [ "$(item_count "$RED")" -eq 4 ] \
        || fail "four red canisters were not in the inventory"

    ctl open-inventory || fail "cannot open the inventory screen"
    ctl wait 4
    # Put the cursor stack (the four red canisters) into mod slot 2000, the
    # amulet's red slot. Mod slots list 2000..2004: red, yellow, green, blue,
    # soul (heart amulet shows four; the soul amulet adds the fifth).
    pick_and_place() { # SLOT_ITEM MOD_SLOT
        local src
        src=$(ctl inventory | jq -r --arg i "$1" \
            '[(.hotbar[]?, .main[]?) | select(.item == $i) | .slot] | first // empty')
        [ -n "$src" ] || fail "cannot locate $1 in the inventory"
        ctl click-slot "$src" >/dev/null
        ctl wait 2
        ctl click-slot "$2" >/dev/null
        ctl wait 2
    }
    pick_and_place "$RED" 2000
    ctl screen | jq -c '{screen, extra: [((.slots // [])[] | select(.slot >= 2000)) | .slot]}'
    ctl close >/dev/null || true
    ctl wait 8
    [ "$(item_count "$RED")" -eq 0 ] \
        || fail "the four canisters were not placed into the heart amulet"

    local got
    got=$(max_health)
    if [ "$SELFTEST" = "amulet" ]; then
        [ "$got" = 20 ] \
            || fail "(selftest: must fail) the amulet granted $got max health with four red canisters, so the amulet assertion is alive"
        echo "(selftest: must fail) unexpectedly saw no amulet bonus"
        return 0
    fi
    expect_health 28 "four red canisters in the heart amulet with an empty inventory (+8)"

    # The frame is taken in the same default e2e leg, with the heart amulet's
    # four canister slots visible in the survival inventory and the four loaded
    # red canisters shown in the red slot.
    ctl open-inventory
    ctl wait 4
    ctl screenshot "$SHOT_DIR/bhc-amulet-inventory.png" >/dev/null \
        || fail "cannot capture the amulet inventory frame"
    ctl close >/dev/null || true
    ctl wait 2

    # Differential B: carrying four more canisters outside the amulet does not
    # add a second +8 (the amulet's slots are the authority while it is worn).
    ctl give "$RED" 4 >/dev/null
    ctl wait 6
    expect_health 28 "four more red canisters outside the amulet do not add another +8"
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    expect_health 20 "heart amulet and its canisters cleared"

    say "soul amulet: five canister slots (red yellow green blue soul), 5 canisters -> 30 max health"
    ctl give bhc:soul_heart_amulet 1 >/dev/null \
        || fail "the package did not provide bhc:soul_heart_amulet"
    ctl give "$RED" 4 >/dev/null
    ctl give bhc:soul_heart_canister 1 >/dev/null \
        || fail "the package did not provide bhc:soul_heart_canister"
    ctl wait 6
    [ "$(item_count bhc:soul_heart_amulet)" -eq 1 ] \
        || fail "bhc:soul_heart_amulet was not in the inventory"
    ctl open-inventory || fail "cannot open the inventory screen"
    ctl wait 4
    pick_and_place "$RED" 2000
    pick_and_place bhc:soul_heart_canister 2004
    ctl screen | jq -c '{screen, extra: [((.slots // [])[] | select(.slot >= 2000)) | .slot]}'
    ctl close >/dev/null || true
    ctl wait 8
    [ "$(item_count "$RED")" -eq 0 ] \
        || fail "the four red canisters were not placed into the soul amulet"
    [ "$(item_count bhc:soul_heart_canister)" -eq 0 ] \
        || fail "the soul canister was not placed into the soul amulet"
    expect_health 30 "five canisters in the soul amulet (four red + one soul, +10)"

    # A second frame: the soul amulet's fifth slot and its loaded canisters.
    ctl open-inventory
    ctl wait 4
    ctl screenshot "$SHOT_DIR/bhc-soul-amulet-inventory.png" >/dev/null \
        || fail "cannot capture the soul amulet inventory frame"
    ctl close >/dev/null || true
    ctl wait 2

    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    expect_health 20 "amulet and its canisters cleared"
    ctl command "gamemode creative @s" >/dev/null
    ctl wait 4
}

# Heartpulse belts (0.2.13): upstream `ItemHeartPulseBelt` + `HeartPulseHandler`
# (1.4.1 and 1.5.0 jars, `javap -c`): a worn belt adds MOVEMENT_SPEED
# +0.12*HeartType.multiplier (ADD_MULTIPLIED_BASE), STEP_HEIGHT +0.4
# (ADD_VALUE) and JUMP_STRENGTH +0.08*multiplier (ADD_VALUE) while equipped,
# and cancels fall handling for falls of at most 6.0 blocks; it does not heal.
# Upstream wears it in a Curios belt slot, which the pin has no equivalent for:
# the port's carried-inventory scan stands in for the belt slot (the same
# documented deviation as the canisters), so the modifiers are read back
# through vanilla `/attribute`. The bucket is identical for every belt tier:
# red multiplier 1, yellow 2, green 3, blue 4.
belt_leg() {
    local base_ms base_sh base_js want_ms want_sh want_js tier name m
    say "heartpulse belt: baseline attributes, a stick control, then each tier's worn modifiers"
    ctl command "gamemode survival @s" >/dev/null
    ctl wait 4
    ctl command "difficulty peaceful" >/dev/null
    ctl command "effect clear @s" >/dev/null
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    heal_full
    expect_current_health 30 "belt leg baseline full at base 30"
    base_ms=$(attribute_value minecraft:movement_speed)
    base_sh=$(attribute_value minecraft:step_height)
    base_js=$(attribute_value minecraft:jump_strength)
    [ -n "$base_ms" ] && [ -n "$base_sh" ] && [ -n "$base_js" ] \
        || fail "cannot read the baseline attributes (ms=${base_ms:-?} sh=${base_sh:-?} js=${base_js:-?})"
    echo "baseline attributes: movement_speed $base_ms step_height $base_sh jump_strength $base_js"
    expect_attribute_near minecraft:movement_speed "$base_ms" "no belt baseline"
    expect_attribute_near minecraft:step_height "$base_sh" "no belt baseline"
    expect_attribute_near minecraft:jump_strength "$base_js" "no belt baseline"

    # A control stick in the same inventory changes none of them.
    ctl give minecraft:stick 1 >/dev/null || fail "cannot give the stick control"
    ctl wait 6
    expect_attribute_near minecraft:movement_speed "$base_ms" "a stick changes nothing"
    expect_attribute_near minecraft:step_height "$base_sh" "a stick changes nothing"
    expect_attribute_near minecraft:jump_strength "$base_js" "a stick changes nothing"
    clear_item minecraft:stick

    # Each belt tier: red multiplier 1, yellow 2, green 3, blue 4.
    for tier in red:1 yellow:2 green:3 blue:4; do
        name=${tier%%:*}
        m=${tier##*:}
        ctl chat "/clear @s" >/dev/null
        ctl wait 4
        ctl give "bhc:${name}_heartpulse_belt" 1 >/dev/null \
            || fail "the package did not provide bhc:${name}_heartpulse_belt"
        ctl wait 6
        [ "$(item_count "bhc:${name}_heartpulse_belt")" -eq 1 ] \
            || fail "bhc:${name}_heartpulse_belt was not in the inventory after /give"
        want_ms=$(awk -v b="$base_ms" -v m="$m" 'BEGIN { printf "%.6f", b * (1 + 0.12 * m) }')
        want_sh=$(awk -v b="$base_sh" 'BEGIN { printf "%.6f", b + 0.4 }')
        want_js=$(awk -v b="$base_js" -v m="$m" 'BEGIN { printf "%.6f", b + 0.08 * m }')
        expect_attribute_near minecraft:movement_speed "$want_ms" "${name} belt (multiplier $m): +0.12 x $m movement speed"
        expect_attribute_near minecraft:step_height "$want_sh" "${name} belt: +0.4 step height"
        expect_attribute_near minecraft:jump_strength "$want_js" "${name} belt: +0.08 x $m jump strength"
    done

    # One belt slot upstream: the highest tier carried wins and never stacks.
    ctl give bhc:red_heartpulse_belt 1 >/dev/null
    ctl wait 6
    want_ms=$(awk -v b="$base_ms" 'BEGIN { printf "%.4f", b * (1 + 0.12 * 4) }')
    expect_attribute_near minecraft:movement_speed "$want_ms" "blue + red carried: the blue belt's multiplier 4 still wins"
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    expect_attribute_near minecraft:movement_speed "$base_ms" "belts cleared: modifiers removed"
    expect_attribute_near minecraft:step_height "$base_sh" "belts cleared: modifiers removed"
    expect_attribute_near minecraft:jump_strength "$base_js" "belts cleared: modifiers removed"

    # Fall guard: upstream `HeartPulseHandler.onLivingFall` cancels a fall of
    # at most 6.0 blocks and nothing longer. Floor top is y=64; tp to y=69 is a
    # 5.0-block fall (2 damage without a belt), tp to y=71 is a 7.0-block fall
    # (ceil(7-3) = 4 damage), which the belt does not cancel.
    say "heartpulse belt: the worn belt cancels a 5-block fall and not a 7-block fall"
    heal_full
    expect_current_health 30 "before the no-belt 5-block fall"
    ctl command "execute in minecraft:the_end run tp @s 0.5 69 0.5" >/dev/null
    ctl wait 60
    expect_current_health 28 "no belt: a 5-block fall deals 2 damage"
    heal_full
    ctl give bhc:red_heartpulse_belt 1 >/dev/null
    ctl wait 6
    ctl command "execute in minecraft:the_end run tp @s 0.5 69 0.5" >/dev/null
    ctl wait 60
    expect_current_health 30 "red belt: the 5-block fall is cancelled (health unchanged)"
    ctl command "execute in minecraft:the_end run tp @s 0.5 71 0.5" >/dev/null
    ctl wait 70
    expect_current_health 26 "red belt: a 7-block fall is not cancelled (4 damage)"
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    heal_full
    ctl give minecraft:stick 1 >/dev/null
    ctl wait 6
    ctl command "execute in minecraft:the_end run tp @s 0.5 69 0.5" >/dev/null
    ctl wait 60
    expect_current_health 28 "stick control: the same 5-block fall deals 2 damage"
    clear_item minecraft:stick

    # Frame in the same default e2e leg: the blue belt held and its live
    # movement-speed attribute readout in chat (proves the worn modifier).
    ctl give bhc:blue_heartpulse_belt 1 >/dev/null
    ctl wait 6
    select_item bhc:blue_heartpulse_belt
    ctl command "attribute @s minecraft:movement_speed get" >/dev/null
    ctl wait 5
    ctl open-inventory
    ctl wait 4
    ctl screenshot "$SHOT_DIR/bhc-belt-inventory.png" >/dev/null \
        || fail "cannot capture the belt inventory frame"
    ctl close >/dev/null || true
    ctl wait 2
    ctl chat "/clear @s" >/dev/null
    ctl wait 6
    ctl command "gamemode creative @s" >/dev/null
    ctl wait 4
}

# The control: the same Nightly without the package. The identical item and drop
# assertions must fail here, so this leg ends non-zero by design.
control_leg() {
    say "control: the same Nightly without the package"
    launch "$CONTROL_WORLD" "$CONTROL_GAME"
    ctl give bhc:red_heart 1 >/dev/null 2>&1 || true
    ctl wait 6
    [ "$(item_count bhc:red_heart)" -eq 0 ] \
        || fail "control: the unmodified game has bhc:red_heart, so the id was known without the package"
    echo "control: bhc:red_heart is unknown to the unmodified game"
    clear_items
    ctl command "summon minecraft:zombie 2 64 2" >/dev/null || fail "cannot summon the zombie"
    ctl wait 3
    ctl command "kill @e[type=minecraft:zombie]" >/dev/null || fail "cannot kill the zombie"
    ctl wait 3
    red_dropped=$(ground_item bhc:red_heart)
    echo "control: the same zombie dropped $red_dropped red hearts"
    [ "$red_dropped" -eq 2 ] \
        || fail "CONTROL: without the package the same zombie dropped $red_dropped red hearts, so the drop assertion fails without it (expected)"
}

# The unit tests cover upstream's chances (red 0.15, the others 1.0) and the
# amount default of 1. The in-game run makes every chance 100 % and asks for
# two hearts so a drop is deterministic and its count is visible.
cat > "$SCRATCH/config/bhc.conf" <<'EOF'
heart_stack_size = 10
mob_drops = true
heart_drop_amount = 2
red_heart_drop_chance = 1.0
yellow_heart_drop_chance = 1.0
green_heart_drop_chance = 1.0
blue_heart_drop_chance = 1.0
heart_eating = true
red_heart_heal = 20
yellow_heart_heal = 40
green_heart_heal = 60
blue_heart_heal = 80
EOF
echo "default: mob_drops=true, heart_eating=true, chance=1.0, amount=2"

if [ "$MODE" = control ]; then
    control_leg
    exit 1
fi

say "launch (creative, The End arena, the package compiled into the game)"
launch
expect_health 20 "baseline"

item_and_drop_leg
if [ "$SELFTEST" = 1 ]; then
    echo "SELFTEST: the drop assertion is alive; the run must end non-zero"
    exit 1
fi
game_rule_leg

extra_drops_leg

if [ "$SELFTEST" = "amulet" ]; then
    amulet_leg
    fail "(selftest: must fail) the amulet inversion did not fire"
fi
amulet_leg

smelt_leg

say "the carried recipe: 4 iron + 1 bone crafts one canister"
ctl command "execute in minecraft:the_end run setblock 3 64 3 minecraft:crafting_table" >/dev/null
ctl wait 3
python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 3 64 3 || fail "the recipe check failed"
ctl wait 4
[ "$(item_count bhc:canister)" -eq 1 ] || fail "the crafted canister is not in the inventory"
# The empty canister is upstream's crafting ingredient, not a heart canister:
# only the five coloured canisters count (`Carried::from_stacks`), so the
# crafted item must leave max health at 20. That is the recipe's control.
expect_health 20 "the crafted empty canister is not a heart canister"
clear_item bhc:canister
expect_health 20 "the crafted canister removed again"

say "a stack of sticks is a control item"
ctl give minecraft:stick 64 >/dev/null || fail "cannot give sticks"
ctl wait 6
expect_health 20 "64 sticks change nothing"
clear_item minecraft:stick

say "one red canister raises max health by 2"
ctl give "$RED" 1 >/dev/null || fail "the package did not provide $RED"
ctl wait 6
expect_health 22 "one red canister (+1 heart)"

say "a second red canister stacks to +4"
ctl give "$RED" 1 >/dev/null
ctl wait 6
expect_health 24 "two red canisters (+2 hearts)"

say "a blue canister adds its own colour"
ctl give "$BLUE" 1 >/dev/null || fail "the package did not provide $BLUE"
ctl wait 6
expect_health 26 "two red + one blue (+3 hearts)"

say "removing the blue canister returns the bonus"
clear_item "$BLUE"
expect_health 24 "blue removed (+2 hearts left)"

say "twelve red count as ten: the per-colour cap"
ctl give "$RED" 10 >/dev/null
ctl wait 6
expect_health 40 "12 red capped at 10 canisters (+20 hearts)"

say "removing them all returns max health to 20"
clear_item "$RED"
expect_health 20 "all canisters removed"

say "two red again, then a death and respawn"
ctl give "$RED" 2 >/dev/null
ctl wait 6
expect_health 24 "two red again"
ctl command "gamerule keep_inventory true" >/dev/null
ctl command "kill @s" >/dev/null || true
ctl wait 25
ctl respawn >/dev/null || fail "cannot respawn"
ctl wait 25
expect_health 24 "bonus re-applied after respawn"

say "quit and relaunch the same world"
ctl quit >/dev/null 2>&1 || true
sleep 2
launch
expect_health 24 "bonus re-applied after relaunch"

say "miniature hearts: a creative use keeps the heart"
ctl command "gamerule natural_health_regeneration false" >/dev/null
ctl command "gamerule spawn_mobs false" >/dev/null
# Peaceful for the health scenes: a stray hostile hit between a heal and its
# read moved health by 6 (observed 2026-11-09); instant_damage still works.
ctl command "difficulty peaceful" >/dev/null
ctl command "kill @e[type=!player]" >/dev/null 2>&1 || true
ctl wait 5
heal_full
expect_current_health 24 "creative baseline at full health"
ctl give bhc:red_heart 2 >/dev/null || fail "cannot give the red hearts"
ctl wait 4
select_item bhc:red_heart
red_before=$(item_count bhc:red_heart)
[ "$red_before" -eq 2 ] || fail "expected 2 red hearts, got $red_before"
use_held
expect_current_health 24 "creative full health unchanged"
red_after=$(item_count bhc:red_heart)
[ "$red_after" -eq "$red_before" ] \
    || fail "a creative use consumed a heart ($red_before -> $red_after)"
echo "creative: heart count stayed $red_after"
clear_item bhc:red_heart

say "miniature hearts: 12 red canisters raise max to 40"
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl give "$RED" 10 >/dev/null || fail "cannot give the canisters"
ctl wait 6
expect_health 40 "12 red capped at 10 (+20 hearts)"
expect_current_health 40 "canisters filled the new health"

say "a red heart heals exactly 20 and is consumed"
diag
hit
hit
hit
hit
expect_current_health 16 "damaged to 16"
ctl give bhc:red_heart 3 >/dev/null || fail "cannot give the red hearts"
ctl wait 4
select_item bhc:red_heart
[ "$(item_count bhc:red_heart)" -eq 3 ] || fail "expected 3 red hearts before eating"
use_held
expect_current_health 36 "red heart heals 20 (16 -> 36)"
[ "$(item_count bhc:red_heart)" -eq 2 ] || fail "a survival use did not consume one heart"
expect_health 40 "max health unchanged by eating"

say "a stick is the no-heal control"
hit
hit
expect_current_health 24 "damaged to 24 again"
ctl give minecraft:stick 1 >/dev/null || fail "cannot give the stick"
ctl wait 4
select_item minecraft:stick
use_held
expect_current_health 24 "a stick heals nothing"

say "a full-health survival use still consumes a heart, as upstream does"
diag
select_item bhc:red_heart
use_held
diag
expect_current_health 40 "a red heart caps at 40"
[ "$(item_count bhc:red_heart)" -eq 1 ] || fail "the capped use did not consume a heart"
select_item bhc:red_heart
use_held
expect_current_health 40 "full health heals nothing"
[ "$(item_count bhc:red_heart)" -eq 0 ] \
    || fail "a full-health survival use did not consume the last heart"
echo "full-health: the last red heart was consumed at 40/40"

# Relic apple (0.2.5): upstream `ItemRelicApple.finishUsingItem` (1.5.0 jar,
# bytecode): server-side `eat()` (consume unless creative), then
# DAMAGE_RESISTANCE / DAMAGE_BOOST / DIG_SPEED each 1200 ticks at amplifier 1
# (level II), then heal(20). At 16/40 in survival the heal is exactly +20 and
# max health never moves; the three effects must read back from `ctl effects`
# at amplifier 1 with ~1200 ticks left. A stick after `effect clear` is the
# differential: no heal, no effects.
say "relic apple: heals exactly 20, consumes one in survival, applies Resistance/Strength/Haste II for 1200 ticks"
ctl command "effect clear @s" >/dev/null
ctl wait 4
for eff in resistance strength haste; do
    [ "$(effect_count "$eff")" -eq 0 ] || fail "effect $eff present before eating the relic apple"
done
ctl give bhc:relic_apple 2 >/dev/null || fail "cannot give the relic apples"
ctl wait 4
select_item bhc:relic_apple
[ "$(item_count bhc:relic_apple)" -eq 2 ] || fail "expected 2 relic apples before eating"
hit
hit
hit
hit
expect_current_health 16 "damaged to 16 before the relic apple"
use_held
expect_current_health 36 "relic apple heals 20 (16 -> 36)"
[ "$(item_count bhc:relic_apple)" -eq 1 ] || fail "a survival relic-apple use did not consume one apple"
expect_health 40 "max health unchanged by the relic apple"
echo "effects after eating: $(ctl effects | jq -c '.effects.active')"
for eff in resistance strength haste; do
    [ "$(effect_count "$eff")" -eq 1 ] || fail "expected one active $eff after the relic apple, got $(effect_count "$eff")"
    amp=$(effect_field "$eff" amplifier)
    [ "$amp" = "1" ] || fail "$eff amplifier is $amp, expected 1 (level II)"
    dur=$(effect_field "$eff" duration)
    case "$dur" in ''|*[!0-9-]*) fail "$eff duration unreadable: $dur";; esac
    [ "$dur" -gt 900 ] || fail "$eff duration is $dur ticks, expected ~1200 right after eating"
    echo "effect: $eff amplifier $amp duration $dur"
done

say "relic apple: a stick after clearing effects heals nothing and applies nothing"
ctl command "effect clear @s" >/dev/null
ctl wait 4
hit
hit
expect_current_health 24 "damaged to 24 before the stick control"
ctl give minecraft:stick 1 >/dev/null || fail "cannot give the stick"
ctl wait 4
select_item minecraft:stick
use_held
expect_current_health 24 "a stick heals nothing after the relic apple"
[ "$(item_count bhc:relic_apple)" -eq 1 ] || fail "the stick use disturbed the relic apple count"
for eff in resistance strength haste; do
    [ "$(effect_count "$eff")" -eq 0 ] || fail "the stick use applied $eff"
done
clear_item minecraft:stick

say "relic apple: a creative use keeps the apple"
heal_full
expect_current_health 40 "topped up before the creative relic apple"
ctl command "gamemode creative" >/dev/null
ctl wait 4
select_item bhc:relic_apple
use_held
expect_current_health 40 "creative full health unchanged by the relic apple"
[ "$(item_count bhc:relic_apple)" -eq 1 ] || fail "a creative relic-apple use consumed the apple"
echo "creative: relic apple count stayed 1"

# Relic food (0.2.10, path (b) fallback): upstream's apple is a food item
# (`BaseItem(20, 0.8f)`: nutrition 20, saturation modifier 0.8, always
# edible) and `finishUsingItem` starts with `LivingEntity.eat(...)`. The
# port calls the pin's `player_feed` from the same finish hook. Drain food
# and saturation with the hunger effect (the aquaculture precedent), then
# eat: food must return to exactly 20 and saturation to the 20 cap
# (0 + 20×0.8×2 = 32, clamped to the food level).
say "relic apple food: eating restores food 20 and saturation to the cap"
food_now() { ctl state | jq -r '.player.food'; }
sat_now() { ctl state | jq -r '.player.saturation'; }
ctl command "gamemode survival" >/dev/null
ctl wait 4
ctl command "difficulty normal" >/dev/null
ctl command "effect clear @s" >/dev/null
ctl command "effect give @s minecraft:hunger 30 255" >/dev/null
for _ in $(seq 1 80); do
    [ "$(food_now)" -le 14 ] && break
    ctl wait 5
done
ctl command "effect clear @s" >/dev/null
for _ in $(seq 1 40); do
    awk -v s="$(sat_now)" 'BEGIN { exit !(s <= 0.001) }' && break
    ctl wait 5
done
ctl wait 20
before_food=$(food_now)
echo "drained: food $before_food saturation $(sat_now)"
awk -v f="$before_food" 'BEGIN { exit !(f <= 14) }' \
    || fail "the hunger drain left food $before_food, expected at most 14 before eating"
ctl give bhc:relic_apple 1 >/dev/null || fail "cannot give the relic apple"
ctl wait 4
select_item bhc:relic_apple
use_held
after_food=$(food_now)
after_sat=$(sat_now)
echo "after eating: food $after_food saturation $after_sat"
[ "$after_food" = "20" ] || fail "food after the relic apple is $after_food, expected exactly 20"
awk -v s="$after_sat" 'BEGIN { exit !(s >= 19.9 && s <= 20.001) }' \
    || fail "saturation after the relic apple is $after_sat, expected the 20 cap"

# Starting-health base tweak (0.2.6, path (a)): upstream
# `StartingHealthHandler.setStartingHealth` sets MAX_HEALTH's base value to
# `startingHealth` on join when `allowStartingHealthTweaks` is on (default
# off, 20). The pin has `LivingRef::set_attribute_base`, so the port applies
# the configured base from `player_tick_post` while the tweak is enabled.
# This leg rewrites bhc.conf mid-run (the config service reloads it): with
# 12 red canisters still carried (+20), base 30 must read back as base 30 and
# effective max 50; clearing the canisters leaves the base alone at 30; and
# switching the tweak back off leaves the saved base at 30 (upstream writes
# on join only — it never restores 20).
say "starting health: base 30 from config, canisters add on top, base persists when the tweak goes off"
ctl command "gamemode survival" >/dev/null
ctl wait 4
expect_health 40 "starting-health leg baseline (tweak still off, 12 red canisters)"
base_value() {
    ctl command "attribute @s minecraft:max_health base get" \
        | jq -r '.chat | join(" ")' \
        | grep -oE 'is -?[0-9]+(\.[0-9]+)?' | head -1 | awk '{print $2}' | cut -d. -f1
}
cat > "$SCRATCH/config/bhc.conf" <<'EOF'
heart_stack_size = 10
mob_drops = true
heart_drop_amount = 2
red_heart_drop_chance = 1.0
yellow_heart_drop_chance = 1.0
green_heart_drop_chance = 1.0
blue_heart_drop_chance = 1.0
heart_eating = true
red_heart_heal = 20
yellow_heart_heal = 40
green_heart_heal = 60
blue_heart_heal = 80
allow_starting_health_tweaks = true
starting_health = 30
EOF
ctl wait 30
expect_health 50 "starting-health base 30 plus 12 red canisters (+20) at effective max 50"
got_base=$(base_value)
[ "$got_base" = "30" ] || fail "max_health base read back ${got_base:-nothing}, expected the configured 30"
echo "max health base $got_base (starting_health = 30 from config)"
clear_item "$RED"
expect_health 30 "base alone after clearing the canisters"
cat > "$SCRATCH/config/bhc.conf" <<'EOF'
heart_stack_size = 10
mob_drops = true
heart_drop_amount = 2
red_heart_drop_chance = 1.0
yellow_heart_drop_chance = 1.0
green_heart_drop_chance = 1.0
blue_heart_drop_chance = 1.0
heart_eating = true
red_heart_heal = 20
yellow_heart_heal = 40
green_heart_heal = 60
blue_heart_heal = 80
allow_starting_health_tweaks = false
starting_health = 30
EOF
ctl wait 30
expect_health 30 "saved base persists at 30 with the tweak off again"
got_base=$(base_value)
[ "$got_base" = "30" ] || fail "max_health base after switching the tweak off read back ${got_base:-nothing}, expected the persisted 30"

# Heart patches (0.2.8): instant use — heal the tier amount, +1 damage, the
# item cooldown blocks an immediate second use, and the 20th red use breaks
# the patch (durability 20, red_patch_cooldown forced to 0 for the spam).
# Held damage/max_damage read back through `ctl inventory`'s `.held`.
say "heart patches: blue heals 20 at once and takes 1 damage, cooldown blocks a second use, red breaks at 20 uses"
held_damage() { ctl inventory | jq -r '.held.damage // 0'; }
held_max_damage() { ctl inventory | jq -r '.held.max_damage // 0'; }
ctl command "gamemode survival" >/dev/null
ctl wait 4
# The relic apple's Resistance II is still running and would soften the
# measurement hits; clear it so each instant_damage hit is exactly 6.
ctl command "effect clear @s" >/dev/null
ctl wait 4
heal_full
expect_current_health 30 "patch leg baseline full at base 30"
hit
hit
expect_current_health 18 "damaged to 18 before the blue patch"
ctl give bhc:blue_heart_patch 1 >/dev/null || fail "cannot give the blue patch"
ctl wait 4
select_item bhc:blue_heart_patch
echo "held blue patch: $(ctl inventory | jq -c '.held')"
[ "$(held_damage)" -eq 0 ] || fail "a fresh blue patch already carries damage"
[ "$(held_max_damage)" -eq 50 ] || fail "blue patch max_damage is $(held_max_damage), expected its durability 50"
use_held
expect_current_health 30 "blue patch heals 20 clamped (18 -> 30)"
[ "$(held_damage)" -eq 1 ] || fail "the blue patch took $(held_damage) damage, expected exactly 1"
echo "blue patch: healed 20 clamped, held damage 1 of 50"
ctl use-item --hold 0.4 >/dev/null 2>&1 || true
ctl wait 6
expect_current_health 30 "on-cooldown second blue use heals nothing (already full)"
[ "$(held_damage)" -eq 1 ] || fail "the on-cooldown use damaged the patch to $(held_damage), expected still 1"
echo "cooldown: second immediate use left damage at 1"
clear_item bhc:blue_heart_patch
cat > "$SCRATCH/config/bhc.conf" <<'EOF'
red_patch_cooldown = 0
EOF
ctl wait 30
ctl give bhc:red_heart_patch 1 >/dev/null || fail "cannot give the red patch"
ctl wait 4
select_item bhc:red_heart_patch
[ "$(held_max_damage)" -eq 20 ] || fail "red patch max_damage is $(held_max_damage), expected its durability 20"
# Taps, not holds: at cooldown 0 a held right-click re-fires the instant use
# several times per hold (measured: 9 damage after one 1.7 s hold).
for i in $(seq 1 19); do
    ctl use-item >/dev/null 2>&1 || fail "cannot tap-use the red patch (use $i)"
    ctl wait 3
    got_dmg=$(held_damage)
    [ "$got_dmg" -eq "$i" ] || fail "red patch after use $i carries damage $got_dmg, expected $i"
done
echo "red patch: damage 19 after 19 uses at cooldown 0"
ctl use-item >/dev/null 2>&1 || fail "cannot tap-use the red patch (use 20)"
ctl wait 6
[ "$(item_count bhc:red_heart_patch)" -eq 0 ] \
    || fail "the red patch survived its 20th use (damage $(held_damage)), expected it to break"
echo "red patch: broke on the 20th use (durability 20)"

belt_leg

echo "PASS: all twenty-five item ids are giveable and an unknown one is refused, a zombie dropped 2 configured red hearts, a cow dropped none and a warden dropped 2 red + 2 yellow + 2 blue, with gamerule mob_drops=false the same zombie death added no heart and with it true it added 2 again, one red heart smelted into one bhc:red_heart_melted at 100 ticks (not before, input consumed) and the other three tiers at their own 200/300/400 ticks while a stick made nothing, the carried recipe crafted one canister from 4 iron + 1 bone and consumed them while the empty canister added no health, every heart recipe crafted one heart from eight of its melted hearts plus any c:hearts heart (seven crafted nothing) and all six tier recipes traded nine lower melted hearts for one higher and one higher for nine lower, both relic_apple patterns crafted one bhc:relic_apple, 3 bones + a wither skeleton skull crafted 6 bhc:wither_bone and one wither bone crafted 6 bone meal, the coloured canister chain crafted red then yellow then green then blue canisters (the red step without its wither bone crafted nothing) and the soul smithing crafted one bhc:soul_heart_canister from a blue canister + totem with a heart template (a stick template crafted nothing), 1 red 22, 2 red 24, +blue 26, -blue 24, 12 red capped at 40, clear 20, 24 survived respawn + relaunch, a red heart healed exactly 20 (16 -> 36) and was consumed, a stick healed nothing, creative kept its heart, and a full-health survival use still consumed one; max health never rose from eating, a relic apple at 16/40 healed exactly 20 (16 -> 36) and was consumed with Resistance II, Strength II and Haste II at amplifier 1 and ~1200 ticks read back (a stick after effect clear healed nothing and applied nothing) and a creative relic-apple use kept the apple, with max health unchanged throughout, the starting-health tweak set the max-health base to the configured 30 (canisters adding on top to 50, the base alone reading 30 after clearing them, and the saved base persisting at 30 with the tweak off), wither skeletons dropped exactly one bhc:wither_bone at bone_drop_rate=1.0 and none at 0.0 (a zombie dropped neither extra), and a warden dropped exactly one echo shard at echo_shard_drop_rate=1.0 beside its unchanged heart table and none at 0.0, a blue heart patch healed 20 at once (18 -> 30 clamped) taking exactly 1 damage of its 50 durability with an immediate second use blocked by its cooldown, and a red patch broke on its 20th use at cooldown 0, and eating a relic apple after a hunger drain restored food to exactly 20 with saturation at the 20 cap (nutrition 20, modifier 0.8), and the four heartpulse belts applied HeartPulseHandler's worn modifiers (red/yellow/green/blue multipliers 1-4: movement speed +12% x multiplier, step height +0.4, jump strength +0.08 x multiplier, the highest carried tier winning with no stacking, a stick changing nothing and clearing removing them), the red belt cancelled a 5-block fall while no belt and a stick took the 2 damage and the belt did not cancel a 7-block fall (4 damage)"
