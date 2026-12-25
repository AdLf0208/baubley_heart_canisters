// Baubley Heart Canisters for Horizon — the pure health core.
//
// Ported from Baubley Heart Canisters 1.21.1-1.4.3
// (Traverse-Joe/Baubley-Heart-Canisters, MIT) for Minecraft 1.21.1 NeoForge.
// Upstream source read for behaviour only; this is a clean-room Rust rewrite.
//
// Upstream stores one canister stack per colour in the Heart Amulet's
// `bhc:hearts` component and grants 2 health points per stored canister
// (`HealthModifier.java:161,184-206`). Slice 1 defers Curios and the amulet:
// the player's carried main inventory stands in for the amulet slots. Each
// colour is capped by upstream's `heartStackSize` (default 10,
// `ConfigHandler.java:27-29`). Slice 3 adds the miniature hearts' own use:
// eating one heals `HeartType.healAmount` (red 20, yellow 40, green 60, blue
// 80, `HeartType.java:4-8`, `ItemHeart.java:55-68`), clamped to max health,
// and consumes one unless the player is creative. Miniature hearts never grant
// max health; only the canisters do, through the amulet formula above.
// Nothing here touches the game; the glue scans the inventory and applies the
// modifier, and calls [`use_heart`] on a heart's right click.

/// Upstream's modifier id (`HealthModifier.java:19`).
pub const HEALTH_MODIFIER_ID: &str = "bhc:extra_health";

/// Upstream `heartStackSize` default and allowed range
/// (`ConfigHandler.java:27-29`).
pub const HEART_STACK_SIZE_DEFAULT: u32 = 10;
pub const HEART_STACK_SIZE_MAX: u32 = 99;

/// Health points one stored canister grants (`HealthModifier.java:161`).
pub const HEALTH_PER_CANISTER: i32 = 2;

/// Upstream's `drops.json` defaults (`BaubleyHeartCanisters.java:75-78`):
/// red from hostile mobs, yellow from bosses, green from the dragon, blue from
/// the warden. Each entry is one miniature heart with a per-entry chance.
pub const RED_HEART_CHANCE_DEFAULT: f64 = 0.15;
pub const YELLOW_HEART_CHANCE_DEFAULT: f64 = 1.0;
pub const GREEN_HEART_CHANCE_DEFAULT: f64 = 1.0;
pub const BLUE_HEART_CHANCE_DEFAULT: f64 = 1.0;

/// One `ItemStack(heart)` per successful entry (`DropHandler.java:114-119`).
pub const HEART_DROP_AMOUNT_DEFAULT: u32 = 1;
pub const HEART_DROP_AMOUNT_MAX: u32 = 64;

/// Upstream's extra-drop rates (`ConfigHandler$General`, 1.5.0 jar):
/// `boneDropRate` defineInRange(0.18, 0.0, 1.0) and `echoShardDropRate`
/// defineInRange(0.5, 0.0, 1.0) — `DropHandler.onEntityDrop` rolls
/// `random.nextDouble() < rate` for each.
pub const BONE_DROP_RATE_DEFAULT: f64 = 0.18;
pub const ECHO_SHARD_DROP_RATE_DEFAULT: f64 = 0.5;

/// The two extra-drop items: this mod's wither bone and vanilla's echo shard.
pub const WITHER_BONE_ITEM: &str = "bhc:wither_bone";
pub const ECHO_SHARD_ITEM: &str = "minecraft:echo_shard";

/// Upstream `HeartType`'s heal amounts (`HeartType.java:4-8`): eating a
/// miniature heart restores these health points
/// (`ItemHeart.java:55-68`).
pub const RED_HEART_HEAL: i32 = 20;
pub const YELLOW_HEART_HEAL: i32 = 40;
pub const GREEN_HEART_HEAL: i32 = 60;
pub const BLUE_HEART_HEAL: i32 = 80;

/// Upstream's `ItemHeart.getUseDuration` (`ItemHeart.java:37-53`): a
/// miniature heart is eaten over 30 ticks. The pin's `use_duration` hook
/// (API 90) is what makes the chew real instead of an instant use.
pub const HEART_USE_TICKS: i32 = 30;

/// The port's upper bound for a configured heal amount. Upstream hardcodes
/// the four values; this cap only keeps a typo from healing absurdly.
pub const MINI_HEART_HEAL_MAX: i32 = 1000;

/// Where the glue keeps the server settings (upstream uses a NeoForge config).
pub const CONFIG_FILE: &str = "bhc.conf";

/// Upstream's `startingHealth` default (`ConfigHandler$BHCServer`, 1.5.0 jar):
/// the `MAX_HEALTH` base value the starting-health tweak installs.
pub const STARTING_HEALTH_DEFAULT: i32 = 20;

/// The port's clamp for a configured `starting_health`. Upstream defines the
/// value with no range and the handler only requires `> 0`; vanilla's
/// `max_health` attribute range tops out at 1024, and the pin's
/// `set_attribute_base` clamps to the attribute's range regardless, so this
/// bound only keeps a typo from storing an absurd number.
pub const STARTING_HEALTH_MAX: i32 = 1024;

/// The five canister colours, in upstream's slot order
/// (`HeartAmuletContainer.java:17-21`, `SoulHeartAmuletContainer.java:17-21`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Red,
    Yellow,
    Green,
    Blue,
    Soul,
}

impl Tier {
    /// Every canister tier, upstream slot order.
    pub const ALL: [Tier; 5] = [Tier::Red, Tier::Yellow, Tier::Green, Tier::Blue, Tier::Soul];

    /// The registry id of this tier's canister.
    pub fn item_id(self) -> &'static str {
        match self {
            Tier::Red => "bhc:red_heart_canister",
            Tier::Yellow => "bhc:yellow_heart_canister",
            Tier::Green => "bhc:green_heart_canister",
            Tier::Blue => "bhc:blue_heart_canister",
            Tier::Soul => "bhc:soul_heart_canister",
        }
    }

    /// The tier a registry id names, or None for any other item.
    pub fn from_item(item: &str) -> Option<Tier> {
        Tier::ALL.into_iter().find(|tier| tier.item_id() == item)
    }

    /// The tier's index in [`Tier::ALL`].
    pub fn index(self) -> usize {
        match self {
            Tier::Red => 0,
            Tier::Yellow => 1,
            Tier::Green => 2,
            Tier::Blue => 3,
            Tier::Soul => 4,
        }
    }
}

/// The four miniature hearts upstream drops from mobs
/// (`RegistryHandler.java:32-35`, `DropHandler.java:58-65`). Soul has no
/// miniature item, so it is not a drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MiniHeart {
    Red,
    Yellow,
    Green,
    Blue,
}

impl MiniHeart {
    /// Every droppable heart, upstream's `getEntityDrops` order.
    pub const ALL: [MiniHeart; 4] = [
        MiniHeart::Red,
        MiniHeart::Yellow,
        MiniHeart::Green,
        MiniHeart::Blue,
    ];

    /// The registry id of this heart.
    pub fn item_id(self) -> &'static str {
        match self {
            MiniHeart::Red => "bhc:red_heart",
            MiniHeart::Yellow => "bhc:yellow_heart",
            MiniHeart::Green => "bhc:green_heart",
            MiniHeart::Blue => "bhc:blue_heart",
        }
    }

    /// The heart a registry id names, or None for any other item.
    pub fn from_item(item: &str) -> Option<MiniHeart> {
        MiniHeart::ALL
            .into_iter()
            .find(|heart| heart.item_id() == item)
    }

    /// The health points upstream's `HeartType.healAmount` restores
    /// (`HeartType.java:4-8`).
    pub fn heal_amount(self) -> i32 {
        match self {
            MiniHeart::Red => RED_HEART_HEAL,
            MiniHeart::Yellow => YELLOW_HEART_HEAL,
            MiniHeart::Green => GREEN_HEART_HEAL,
            MiniHeart::Blue => BLUE_HEART_HEAL,
        }
    }

    /// The `config/bhc.conf` key for this heart's configured heal amount.
    pub fn heal_config_key(self) -> &'static str {
        match self {
            MiniHeart::Red => "red_heart_heal",
            MiniHeart::Yellow => "yellow_heart_heal",
            MiniHeart::Green => "green_heart_heal",
            MiniHeart::Blue => "blue_heart_heal",
        }
    }

    /// The heart a heal config key names, or None for another key.
    pub fn from_heal_config_key(key: &str) -> Option<MiniHeart> {
        MiniHeart::ALL
            .into_iter()
            .find(|heart| heart.heal_config_key() == key)
    }

    /// The `config/bhc.conf` key for this colour's patch heal amount
    /// (upstream `redPatchHealAmount` etc.).
    pub fn patch_heal_config_key(self) -> &'static str {
        match self {
            MiniHeart::Red => "red_patch_heal_amount",
            MiniHeart::Yellow => "yellow_patch_heal_amount",
            MiniHeart::Green => "green_patch_heal_amount",
            MiniHeart::Blue => "blue_patch_heal_amount",
        }
    }

    /// The patch tier a patch-heal config key names, or None for another key.
    pub fn from_patch_heal_config_key(key: &str) -> Option<MiniHeart> {
        MiniHeart::ALL
            .into_iter()
            .find(|heart| heart.patch_heal_config_key() == key)
    }

    /// The `config/bhc.conf` key for this colour's patch cooldown in seconds
    /// (upstream `redPatchCooldown` etc.).
    pub fn patch_cooldown_config_key(self) -> &'static str {
        match self {
            MiniHeart::Red => "red_patch_cooldown",
            MiniHeart::Yellow => "yellow_patch_cooldown",
            MiniHeart::Green => "green_patch_cooldown",
            MiniHeart::Blue => "blue_patch_cooldown",
        }
    }

    /// The patch tier a patch-cooldown config key names, or None for another key.
    pub fn from_patch_cooldown_config_key(key: &str) -> Option<MiniHeart> {
        MiniHeart::ALL
            .into_iter()
            .find(|heart| heart.patch_cooldown_config_key() == key)
    }

    /// The `config/bhc.conf` key for this heart's chance.
    pub fn config_key(self) -> &'static str {
        match self {
            MiniHeart::Red => "red_heart_drop_chance",
            MiniHeart::Yellow => "yellow_heart_drop_chance",
            MiniHeart::Green => "green_heart_drop_chance",
            MiniHeart::Blue => "blue_heart_drop_chance",
        }
    }

    /// The heart a config key names, or None for another key.
    pub fn from_config_key(key: &str) -> Option<MiniHeart> {
        MiniHeart::ALL
            .into_iter()
            .find(|heart| heart.config_key() == key)
    }

    /// The heart's index in [`MiniHeart::ALL`].
    pub fn index(self) -> usize {
        match self {
            MiniHeart::Red => 0,
            MiniHeart::Yellow => 1,
            MiniHeart::Green => 2,
            MiniHeart::Blue => 3,
        }
    }

    /// The entity group upstream's default `drops.json` ties this heart to
    /// (`BaubleyHeartCanisters.java:75-78`).
    pub fn default_group(self) -> DropGroup {
        match self {
            MiniHeart::Red => DropGroup::Hostile,
            MiniHeart::Yellow => DropGroup::Boss,
            MiniHeart::Green => DropGroup::Dragon,
            MiniHeart::Blue => DropGroup::Warden,
        }
    }
}

/// The entity groups upstream's default `drops.json` names
/// (`DropHandler.java:88-109`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropGroup {
    /// A monster that is not a boss (`Monster`, except bosses but the warden).
    Hostile,
    /// A boss tag member other than the dragon.
    Boss,
    /// The ender dragon.
    Dragon,
    /// `minecraft:warden`, upstream's explicit blue-heart entry.
    Warden,
}

/// What kind of entity a mob kind is for upstream's drop groups
/// (`DropHandler.java:88-109`). The pin names mobs by kind, so the glue reads
/// the entity type's category (`monster`, `creature`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobClass {
    Passive,
    Hostile,
    Boss,
    Dragon,
    Other,
}

/// Classify a mob by its id and its entity type's category. Upstream's boss
/// set is the `c:bosses` tag: the wither, the warden and the ender dragon;
/// the dragon is considered separately and the warden still counts as a
/// monster (`DropHandler.java:94-107`).
#[must_use]
pub fn class_of(kind: &str, category: &str) -> MobClass {
    match kind {
        "minecraft:ender_dragon" => MobClass::Dragon,
        "minecraft:wither" | "minecraft:warden" => MobClass::Boss,
        "minecraft:player" => MobClass::Other,
        _ if category == "monster" => MobClass::Hostile,
        _ => MobClass::Passive,
    }
}

/// Whether a mob belongs to the group an entry names. The warden is both a
/// monster (red) and a boss (yellow) upstream, and its explicit blue entry
/// always matches (`DropHandler.java:85-109`).
#[must_use]
pub fn group_matches(group: DropGroup, kind: &str, class: MobClass) -> bool {
    match group {
        DropGroup::Hostile => class == MobClass::Hostile || kind == "minecraft:warden",
        DropGroup::Boss => class == MobClass::Boss,
        DropGroup::Dragon => class == MobClass::Dragon,
        DropGroup::Warden => kind == "minecraft:warden",
    }
}

/// Clamp a configured drop rate to upstream's `defineInRange(…, 0.0, 1.0)`;
/// a non-finite value turns the entry off, as `set_chance` does.
fn clamp_rate(rate: f64) -> f64 {
    if rate.is_finite() {
        rate.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Upstream's `addWithPercent`: `(int)(chance * 100)` and
/// `random.nextInt(100) < percent` (`DropHandler.java:114-119`). The caller
/// supplies the 0..100 draw, so tests are deterministic.
#[must_use]
pub fn roll(chance: f64, next_percent: u32) -> bool {
    let chance = if chance.is_finite() {
        chance.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent = (chance * 100.0) as u32;
    next_percent < percent
}

/// What upstream's `Player.isCreative()` decides for a finished heart
/// (`ItemHeart.java:57-59`): a creative player keeps the item, everyone else
/// consumes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerMode {
    Creative,
    Other,
}

impl PlayerMode {
    /// The mode of a game-mode number (0 survival, 1 creative, 2 adventure,
    /// 3 spectator).
    #[must_use]
    pub fn of(game_mode: i32) -> Self {
        if game_mode == 1 {
            PlayerMode::Creative
        } else {
            PlayerMode::Other
        }
    }

    /// Whether a finished use consumes one of the item.
    #[must_use]
    pub fn consumes(self) -> bool {
        self == PlayerMode::Other
    }
}

/// `LivingEntity.heal(amount)` as upstream uses it: add the health points and
/// clamp to the current maximum. Never touches the maximum itself.
#[must_use]
pub fn heal_health(health: f32, max_health: f32, amount: i32) -> f32 {
    let max = max_health.max(0.0);
    (health.max(0.0) + amount as f32).clamp(0.0, max)
}

/// What eating one miniature heart does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeartUse {
    /// The health after `heal_health`.
    pub health: f32,
    /// Whether one of the item leaves the inventory.
    pub consume: bool,
}

/// The `MAX_HEALTH` base value the starting-health tweak installs, or None
/// when it must not write: upstream's `StartingHealthHandler` applies only
/// when `allowStartingHealthTweaks` is on and `startingHealth > 0` (both
/// default to off / 20). When None the port never touches the base, so a
/// base installed earlier stays saved — as upstream's join-time write does.
#[must_use]
pub fn starting_health_base(config: &ServerConfig) -> Option<f64> {
    if config.allow_starting_health_tweaks && config.starting_health > 0 {
        Some(f64::from(config.starting_health))
    } else {
        None
    }
}

/// One miniature heart's use, or None when the port's `heart_eating` switch is
/// off. Upstream heals `HeartType.healAmount` and consumes one unless the
/// player is creative (`ItemHeart.java:55-68`); it grants no permanent hearts.
#[must_use]
pub fn use_heart(
    heart: MiniHeart,
    health: f32,
    max_health: f32,
    mode: PlayerMode,
    config: &ServerConfig,
) -> Option<HeartUse> {
    if !config.heart_eating {
        return None;
    }
    Some(HeartUse {
        health: heal_health(health, max_health, config.heart_heal(heart)),
        consume: mode.consumes(),
    })
}

/// The relic apple's registry id (`RegistryHandler`, 1.5.0 jar): carried since
/// 0.2.4 as the coloured-canister chain's ingredient, eaten since 0.2.5.
pub const RELIC_APPLE_ITEM: &str = "bhc:relic_apple";

/// `ItemRelicApple.finishUsingItem` heals 20 (`heal(20.0f)`), on top of the
/// food component's nutrition/saturation from `BaseItem(20, 0.8f)`.
pub const RELIC_APPLE_HEAL: i32 = 20;

/// The apple's food values from `BaseItem(20, 0.8f)`: nutrition 20 and
/// saturation modifier 0.8, applied by `LivingEntity.eat` (the `eat()` call
/// `finishUsingItem` makes first) — the glue feeds them via the pin's
/// `player_feed` alongside the heal.
pub const RELIC_NUTRITION: i32 = 20;
pub const RELIC_SATURATION_MODIFIER: f32 = 0.8;

/// Vanilla's default use duration for a food item (`Item.getUseDuration`):
/// the relic apple's `food` component makes it 32 ticks, not the miniature
/// hearts' explicit 30.
pub const RELIC_USE_TICKS: i32 = 32;

/// `MobEffectInstance` duration upstream adds for each relic-apple effect:
/// 1200 ticks (60 s) at amplifier 1, for all three.
pub const RELIC_EFFECT_TICKS: i32 = 1200;

/// The amplifier of every relic-apple effect: 1 is level II in vanilla's
/// amplifier-from-0 convention (`iconst_1` in the 1.5.0 bytecode, for
/// Resistance, Strength and Haste alike).
pub const RELIC_EFFECT_AMPLIFIER: i32 = 1;

/// The effects eating a relic apple applies, in upstream's application order:
/// `DAMAGE_RESISTANCE`, `DAMAGE_BOOST` (strength) and `DIG_SPEED` (haste),
/// each `RELIC_EFFECT_TICKS` at `RELIC_EFFECT_AMPLIFIER`.
pub const RELIC_EFFECTS: [(&str, i32); 3] = [
    ("minecraft:resistance", RELIC_EFFECT_AMPLIFIER),
    ("minecraft:strength", RELIC_EFFECT_AMPLIFIER),
    ("minecraft:haste", RELIC_EFFECT_AMPLIFIER),
];

/// What eating one relic apple does to a player's health and hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelicUse {
    /// The health after healing `RELIC_APPLE_HEAL`, clamped to max.
    pub health: f32,
    /// Whether one apple leaves the inventory (everyone but creative).
    pub consume: bool,
    /// The food nutrition `eat()` restores (`RELIC_NUTRITION`).
    pub nutrition: i32,
    /// The saturation modifier `eat()` applies (`RELIC_SATURATION_MODIFIER`).
    pub saturation_modifier: f32,
}

/// One relic apple's finish (`ItemRelicApple.finishUsingItem`): heal 20 by
/// `LivingEntity.heal`, clamped to max, and consume one unless creative —
/// `eat()`'s shrink rule. The three `RELIC_EFFECTS` are applied by the glue
/// from the same outcome; there is no `heart_eating`-style port switch,
/// because upstream's apple is always edible (`alwaysEdible` food) and the
/// miniature hearts' switch was this port's own addition.
#[must_use]
pub fn use_relic_apple(health: f32, max_health: f32, mode: PlayerMode) -> RelicUse {
    RelicUse {
        health: heal_health(health, max_health, RELIC_APPLE_HEAL),
        consume: mode.consumes(),
        nutrition: RELIC_NUTRITION,
        saturation_modifier: RELIC_SATURATION_MODIFIER,
    }
}

/// How long a miniature heart is used for, or None when `heart_eating` is off
/// (the item then starts no use at all). The `heart` argument is the item the
/// caller matched; it keeps the call site self-documenting and leaves room for
/// per-tier use times upstream does not have today.
#[must_use]
pub fn heart_use_duration(_heart: MiniHeart, config: &ServerConfig) -> Option<i32> {
    config.heart_eating.then_some(HEART_USE_TICKS)
}

/// One heart entry that dropped, and how many of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeartDrop {
    pub heart: MiniHeart,
    pub count: u32,
}

/// The hearts a mob of `kind`/`category` drops under `config`. One roll per
/// heart entry whose group matches, in upstream's red/yellow/green/blue order.
/// `next_percent` is called once per matching entry with upstream's bound 100.
#[must_use]
pub fn heart_drops(
    kind: &str,
    category: &str,
    config: &ServerConfig,
    mut next_percent: impl FnMut() -> u32,
) -> Vec<HeartDrop> {
    if !config.mob_drops || config.heart_drop_amount == 0 {
        return Vec::new();
    }
    let class = class_of(kind, category);
    let mut drops = Vec::new();
    for heart in MiniHeart::ALL {
        if group_matches(heart.default_group(), kind, class)
            && roll(config.chance(heart), next_percent())
        {
            drops.push(HeartDrop {
                heart,
                count: config.heart_drop_amount,
            });
        }
    }
    drops
}

/// One extra drop beside the heart table, and how many of it (always one
/// upstream: `spawnAtLocation(item, 1)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtraDrop {
    pub item: &'static str,
    pub count: u32,
}

/// The extra drops a mob of `kind` yields under `config`
/// (`DropHandler.onEntityDrop`): a wither skeleton rolls `bone_drop_rate`
/// for one wither bone, a warden rolls `echo_shard_drop_rate` for one echo
/// shard. `next_percent` is called once, only for the matching source kind,
/// with upstream's bound-100 draw shape (the same truncated-percent roll as
/// the heart table). Upstream also skips the bone when Tinkers' Construct is
/// loaded (its own wither-bone replacement owns it there); no such mod exists
/// in this port's world, so the roll always applies here.
#[must_use]
pub fn extra_drops(
    kind: &str,
    config: &ServerConfig,
    mut next_percent: impl FnMut() -> u32,
) -> Vec<ExtraDrop> {
    if !config.mob_drops {
        return Vec::new();
    }
    let (item, rate) = match kind {
        "minecraft:wither_skeleton" => (WITHER_BONE_ITEM, config.bone_drop_rate),
        "minecraft:warden" => (ECHO_SHARD_ITEM, config.echo_shard_drop_rate),
        _ => return Vec::new(),
    };
    if roll(rate, next_percent()) {
        vec![ExtraDrop { item, count: 1 }]
    } else {
        Vec::new()
    }
}

/// Upstream's heart-patch defaults (`ConfigHandler$General` +
/// `RegistryHandler`, 1.5.0 jar). Heal amounts are in half-hearts in the
/// config comment ("2 = 1 full heart") and passed straight to
/// `LivingEntity.heal`, so they are health points: red 2, yellow 6, green 10,
/// blue 20. Cooldowns are seconds (×20 ticks when applied). Durabilities are
/// uses before the patch breaks (the content template's `max_damage`).
pub const PATCH_HEAL_DEFAULTS: [i32; 4] = [2, 6, 10, 20];
pub const PATCH_COOLDOWN_DEFAULTS: [i32; 4] = [5, 10, 20, 30];
pub const PATCH_DURABILITY: [u32; 4] = [20, 25, 30, 50];

/// Port clamps for patch config values (upstream defines both in
/// `0..=i32::MAX`); these bounds only keep a typo from absurd values, in the
/// same shape as `MINI_HEART_HEAL_MAX`.
pub const PATCH_HEAL_MAX: i32 = 1000;
pub const PATCH_COOLDOWN_MAX: i32 = 3600;

/// The registry id of `heart`'s health patch.
#[must_use]
pub fn patch_item_id(heart: MiniHeart) -> &'static str {
    match heart {
        MiniHeart::Red => "bhc:red_heart_patch",
        MiniHeart::Yellow => "bhc:yellow_heart_patch",
        MiniHeart::Green => "bhc:green_heart_patch",
        MiniHeart::Blue => "bhc:blue_heart_patch",
    }
}

/// The patch tier a registry id names, or None for any other item.
#[must_use]
pub fn patch_from_item(item: &str) -> Option<MiniHeart> {
    MiniHeart::ALL
        .into_iter()
        .find(|heart| patch_item_id(*heart) == item)
}

/// What one patch use does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchUse {
    /// The health after healing the tier amount, clamped to max.
    pub health: f32,
    /// The item cooldown to start, in ticks (config seconds × 20).
    pub cooldown_ticks: i32,
    /// Whether this use wears the patch out (damage reaching durability);
    /// creative players never break one, as upstream checks `isCreative`.
    pub breaks: bool,
}

/// One heart patch's instant use (`ItemHeartPatch.use`), or None while the
/// item is on cooldown. Upstream heals the tier amount, adds its cooldown,
/// takes one damage, and shrinks the stack when the damage reaches the
/// patch's durability (unless creative). The caller supplies the stack's
/// current damage and cooldown state; the glue writes both back.
#[must_use]
pub fn use_patch(
    heart: MiniHeart,
    health: f32,
    max_health: f32,
    mode: PlayerMode,
    damage: u32,
    on_cooldown: bool,
    config: &ServerConfig,
) -> Option<PatchUse> {
    if on_cooldown {
        return None;
    }
    let damage_after = damage.saturating_add(1);
    Some(PatchUse {
        health: heal_health(health, max_health, config.patch_heal(heart)),
        cooldown_ticks: config.patch_cooldown_seconds(heart).saturating_mul(20),
        breaks: mode.consumes() && damage_after >= PATCH_DURABILITY[heart.index()],
    })
}

/// The server settings this slice understands. Defaults are upstream's.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerConfig {
    /// The maximum stack size for heart canisters, and so the maximum number
    /// of canisters of one colour that count (`ConfigHandler.java:27-29`).
    pub heart_stack_size: u32,
    /// Whether mobs drop miniature hearts. Upstream has no switch; this slice
    /// adds one so a server can turn the drop table off. The world's
    /// `/gamerule mob_drops` is a second switch the engine applies by clearing
    /// the loot table; the glue reads it too, because the engine still calls the
    /// drop hook when it is off.
    pub mob_drops: bool,
    /// How many of a heart one successful entry drops.
    pub heart_drop_amount: u32,
    /// Whether miniature hearts can be eaten. Upstream has no switch; this
    /// port adds one so a server can turn the heal off.
    pub heart_eating: bool,
    /// Whether the starting-health tweak may write the `MAX_HEALTH` base
    /// (`allowStartingHealthTweaks`, default false upstream).
    pub allow_starting_health_tweaks: bool,
    /// The base value the tweak installs (`startingHealth`, default 20),
    /// clamped to `0..=STARTING_HEALTH_MAX` when parsed.
    pub starting_health: i32,
    /// Chance a wither skeleton drops a wither bone (`boneDropRate`).
    pub bone_drop_rate: f64,
    /// Chance a warden drops an echo shard (`echoShardDropRate`).
    pub echo_shard_drop_rate: f64,
    /// One patch heal amount per [`MiniHeart`], indexed by [`MiniHeart::index`].
    patch_heals: [i32; 4],
    /// One patch cooldown per [`MiniHeart`] in seconds, indexed likewise.
    patch_cooldowns: [i32; 4],
    /// One chance per [`MiniHeart`], indexed by [`MiniHeart::index`].
    chances: [f64; 4],
    /// One heal amount per [`MiniHeart`], indexed by [`MiniHeart::index`].
    heals: [i32; 4],
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            heart_stack_size: HEART_STACK_SIZE_DEFAULT,
            mob_drops: true,
            heart_drop_amount: HEART_DROP_AMOUNT_DEFAULT,
            heart_eating: true,
            allow_starting_health_tweaks: false,
            starting_health: STARTING_HEALTH_DEFAULT,
            bone_drop_rate: BONE_DROP_RATE_DEFAULT,
            echo_shard_drop_rate: ECHO_SHARD_DROP_RATE_DEFAULT,
            patch_heals: PATCH_HEAL_DEFAULTS,
            patch_cooldowns: PATCH_COOLDOWN_DEFAULTS,
            chances: [
                RED_HEART_CHANCE_DEFAULT,
                YELLOW_HEART_CHANCE_DEFAULT,
                GREEN_HEART_CHANCE_DEFAULT,
                BLUE_HEART_CHANCE_DEFAULT,
            ],
            heals: [
                MiniHeart::Red.heal_amount(),
                MiniHeart::Yellow.heal_amount(),
                MiniHeart::Green.heal_amount(),
                MiniHeart::Blue.heal_amount(),
            ],
        }
    }
}

impl ServerConfig {
    /// The chance a matching mob drops `heart`.
    #[must_use]
    pub fn chance(&self, heart: MiniHeart) -> f64 {
        self.chances[heart.index()]
    }

    /// Set `heart`'s chance, clamped to 0..=1. A non-finite value turns the
    /// entry off.
    pub fn set_chance(&mut self, heart: MiniHeart, chance: f64) {
        let chance = if chance.is_finite() {
            chance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.chances[heart.index()] = chance;
    }

    /// The health points eating `heart` restores.
    #[must_use]
    pub fn heart_heal(&self, heart: MiniHeart) -> i32 {
        self.heals[heart.index()]
    }

    /// Set `heart`'s heal amount, clamped to 0..=[`MINI_HEART_HEAL_MAX`].
    pub fn set_heart_heal(&mut self, heart: MiniHeart, amount: i64) {
        self.heals[heart.index()] = amount.clamp(0, i64::from(MINI_HEART_HEAL_MAX)) as i32;
    }

    /// The health points using `heart`'s patch restores.
    #[must_use]
    pub fn patch_heal(&self, heart: MiniHeart) -> i32 {
        self.patch_heals[heart.index()]
    }

    /// Set `heart`'s patch heal amount, clamped to 0..=[`PATCH_HEAL_MAX`].
    pub fn set_patch_heal(&mut self, heart: MiniHeart, amount: i64) {
        self.patch_heals[heart.index()] = amount.clamp(0, i64::from(PATCH_HEAL_MAX)) as i32;
    }

    /// `heart`'s patch cooldown in seconds.
    #[must_use]
    pub fn patch_cooldown_seconds(&self, heart: MiniHeart) -> i32 {
        self.patch_cooldowns[heart.index()]
    }

    /// Set `heart`'s patch cooldown, clamped to 0..=[`PATCH_COOLDOWN_MAX`] seconds.
    pub fn set_patch_cooldown(&mut self, heart: MiniHeart, seconds: i64) {
        self.patch_cooldowns[heart.index()] =
            seconds.clamp(0, i64::from(PATCH_COOLDOWN_MAX)) as i32;
    }
}

/// Parse `config/bhc.conf`: `key = value` lines, `#` comments. Unknown keys and
/// badly typed values keep their defaults; numbers are clamped.
#[must_use]
pub fn parse_config(text: &str) -> ServerConfig {
    let mut config = ServerConfig::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "heart_stack_size" => {
                if let Ok(value) = value.parse::<i64>() {
                    config.heart_stack_size =
                        value.clamp(0, i64::from(HEART_STACK_SIZE_MAX)) as u32;
                }
            }
            "mob_drops" => {
                if let Ok(value) = value.parse::<bool>() {
                    config.mob_drops = value;
                }
            }
            "heart_drop_amount" => {
                if let Ok(value) = value.parse::<i64>() {
                    config.heart_drop_amount =
                        value.clamp(0, i64::from(HEART_DROP_AMOUNT_MAX)) as u32;
                }
            }
            "heart_eating" => {
                if let Ok(value) = value.parse::<bool>() {
                    config.heart_eating = value;
                }
            }
            "allow_starting_health_tweaks" => {
                if let Ok(value) = value.parse::<bool>() {
                    config.allow_starting_health_tweaks = value;
                }
            }
            "starting_health" => {
                if let Ok(value) = value.parse::<i64>() {
                    config.starting_health = value.clamp(0, i64::from(STARTING_HEALTH_MAX)) as i32;
                }
            }
            "bone_drop_rate" => {
                if let Ok(value) = value.parse::<f64>() {
                    config.bone_drop_rate = clamp_rate(value);
                }
            }
            "echo_shard_drop_rate" => {
                if let Ok(value) = value.parse::<f64>() {
                    config.echo_shard_drop_rate = clamp_rate(value);
                }
            }
            _ => {
                if let Some(heart) = MiniHeart::from_config_key(key)
                    && let Ok(chance) = value.parse::<f64>()
                {
                    config.set_chance(heart, chance);
                } else if let Some(heart) = MiniHeart::from_heal_config_key(key)
                    && let Ok(amount) = value.parse::<i64>()
                {
                    config.set_heart_heal(heart, amount);
                } else if let Some(heart) = MiniHeart::from_patch_heal_config_key(key)
                    && let Ok(amount) = value.parse::<i64>()
                {
                    config.set_patch_heal(heart, amount);
                } else if let Some(heart) = MiniHeart::from_patch_cooldown_config_key(key)
                    && let Ok(seconds) = value.parse::<i64>()
                {
                    config.set_patch_cooldown(heart, seconds);
                }
            }
        }
    }
    config
}

/// Write the config in the format `parse_config` reads.
#[must_use]
pub fn format_config(config: &ServerConfig) -> String {
    format!(
        "# Baubley Heart Canisters (Horizon) — server settings.\n\
         # Maximum canisters of one colour that count, and the canister stack size upstream used.\n\
         heart_stack_size = {}\n\
         # Miniature hearts mobs drop (upstream's drops.json defaults).\n\
         # The world's /gamerule mob_drops must be on as well.\n\
         mob_drops = {}\n\
         heart_drop_amount = {}\n\
         red_heart_drop_chance = {}\n\
         yellow_heart_drop_chance = {}\n\
         green_heart_drop_chance = {}\n\
         blue_heart_drop_chance = {}\n\
         # Miniature hearts: eating heals these health points (upstream's HeartType).\n\
         heart_eating = {}\n\
         red_heart_heal = {}\n\
         yellow_heart_heal = {}\n\
         green_heart_heal = {}\n\
         blue_heart_heal = {}\n\
         # Starting health: with the tweak on, the max-health base is set to\n\
         # starting_health (upstream writes it on join; the saved base then\n\
         # persists even if the tweak is later turned off).\n\
         allow_starting_health_tweaks = {}\n\
         starting_health = {}\n\
         # Extra drops beside the heart table (upstream defaults): a wither\n\
         # skeleton rolls bone_drop_rate for a wither bone, a warden rolls\n\
         # echo_shard_drop_rate for an echo shard.\n\
         bone_drop_rate = {}\n\
         echo_shard_drop_rate = {}\n\
         # Heart patches: instant heal (health points) and cooldown in\n\
         # seconds, per colour (upstream defaults 2/6/10/20 and 5/10/20/30).\n\
         red_patch_heal_amount = {}\n\
         yellow_patch_heal_amount = {}\n\
         green_patch_heal_amount = {}\n\
         blue_patch_heal_amount = {}\n\
         red_patch_cooldown = {}\n\
         yellow_patch_cooldown = {}\n\
         green_patch_cooldown = {}\n\
         blue_patch_cooldown = {}\n",
        config.heart_stack_size,
        config.mob_drops,
        config.heart_drop_amount,
        config.chance(MiniHeart::Red),
        config.chance(MiniHeart::Yellow),
        config.chance(MiniHeart::Green),
        config.chance(MiniHeart::Blue),
        config.heart_eating,
        config.heart_heal(MiniHeart::Red),
        config.heart_heal(MiniHeart::Yellow),
        config.heart_heal(MiniHeart::Green),
        config.heart_heal(MiniHeart::Blue),
        config.allow_starting_health_tweaks,
        config.starting_health,
        config.bone_drop_rate,
        config.echo_shard_drop_rate,
        config.patch_heal(MiniHeart::Red),
        config.patch_heal(MiniHeart::Yellow),
        config.patch_heal(MiniHeart::Green),
        config.patch_heal(MiniHeart::Blue),
        config.patch_cooldown_seconds(MiniHeart::Red),
        config.patch_cooldown_seconds(MiniHeart::Yellow),
        config.patch_cooldown_seconds(MiniHeart::Green),
        config.patch_cooldown_seconds(MiniHeart::Blue),
    )
}

/// A snapshot of the canisters a player carries: one count per tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    counts: [u32; 5],
}

impl Carried {
    pub fn new() -> Self {
        Self::default()
    }

    /// Count one stack of `item` if it is a canister. Returns whether it was.
    pub fn add_stack(&mut self, item: &str, count: u32) -> bool {
        let Some(tier) = Tier::from_item(item) else {
            return false;
        };
        let slot = &mut self.counts[tier.index()];
        *slot = slot.saturating_add(count);
        true
    }

    /// Build a loadout from `(item id, stack count)` pairs, ignoring anything
    /// that is not a heart canister.
    #[must_use]
    pub fn from_stacks<'a>(stacks: impl IntoIterator<Item = (&'a str, u32)>) -> Self {
        let mut carried = Self::new();
        for (item, count) in stacks {
            carried.add_stack(item, count);
        }
        carried
    }

    /// The carried count of one tier.
    #[must_use]
    pub fn count(&self, tier: Tier) -> u32 {
        self.counts[tier.index()]
    }

    /// The counted canisters of one tier after the per-colour cap.
    #[must_use]
    pub fn capped_count(&self, tier: Tier, cap: u32) -> u32 {
        self.count(tier).min(cap)
    }

    /// All counted canisters, each colour capped by `config.heart_stack_size`.
    #[must_use]
    pub fn capped_total(&self, config: &ServerConfig) -> u32 {
        Tier::ALL
            .into_iter()
            .map(|tier| self.capped_count(tier, config.heart_stack_size))
            .sum()
    }

    /// The max-health bonus in health points (`HealthModifier.java:161`).
    #[must_use]
    pub fn health_bonus(&self, config: &ServerConfig) -> i32 {
        let total = self.capped_total(config);
        i32::try_from(total)
            .unwrap_or(i32::MAX)
            .saturating_mul(HEALTH_PER_CANISTER)
    }
}

/// Upstream keeps the current health at the same gap below max
/// (`HealthModifier.java:155,172-180`): health moves by the max-health delta,
/// clamped to the valid range.
#[must_use]
pub fn next_health(old_health: f32, old_max: f32, new_max: f32) -> f32 {
    (old_health + (new_max - old_max)).clamp(0.0, new_max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ServerConfig {
        ServerConfig::default()
    }

    #[test]
    fn defaults_match_upstream() {
        let c = config();
        assert_eq!(c.heart_stack_size, HEART_STACK_SIZE_DEFAULT);
        assert_eq!(c.heart_stack_size, 10);
        assert!(c.mob_drops);
        assert_eq!(c.heart_drop_amount, 1);
        assert_eq!(c.chance(MiniHeart::Red), 0.15);
        assert_eq!(c.chance(MiniHeart::Yellow), 1.0);
        assert_eq!(c.chance(MiniHeart::Green), 1.0);
        assert_eq!(c.chance(MiniHeart::Blue), 1.0);
    }

    #[test]
    fn config_parses_and_clamps() {
        let c = parse_config(
            "# server settings\n\
             heart_stack_size = 4\n\
             unknown = 9\n",
        );
        assert_eq!(c.heart_stack_size, 4);
        assert_eq!(
            parse_config("heart_stack_size = nope\n").heart_stack_size,
            10
        );
        assert_eq!(parse_config("heart_stack_size = -3\n").heart_stack_size, 0);
        assert_eq!(
            parse_config("heart_stack_size = 5000\n").heart_stack_size,
            HEART_STACK_SIZE_MAX
        );
        assert_eq!(parse_config("").heart_stack_size, 10);
    }

    #[test]
    fn config_round_trips_through_the_written_defaults() {
        let c = ServerConfig::default();
        assert_eq!(parse_config(&format_config(&c)), c);
        let c = parse_config("heart_stack_size = 3\n");
        assert_eq!(parse_config(&format_config(&c)), c);
    }

    #[test]
    fn tier_ids_map_exactly() {
        assert_eq!(Tier::from_item("bhc:red_heart_canister"), Some(Tier::Red));
        assert_eq!(Tier::from_item("bhc:soul_heart_canister"), Some(Tier::Soul));
        for tier in Tier::ALL {
            assert_eq!(Tier::from_item(tier.item_id()), Some(tier), "{tier:?}");
        }
        for other in [
            "bhc:red_heart",
            "bhc:canister",
            "minecraft:stick",
            "bhc:red_heart_canister2",
            "",
        ] {
            assert_eq!(Tier::from_item(other), None, "{other}");
        }
    }

    #[test]
    fn one_canister_is_one_heart() {
        let c = config();
        let carried = Carried::from_stacks([("bhc:red_heart_canister", 1)]);
        assert_eq!(carried.count(Tier::Red), 1);
        assert_eq!(carried.capped_total(&c), 1);
        assert_eq!(carried.health_bonus(&c), 2);
    }

    #[test]
    fn two_canisters_add_four_health() {
        let c = config();
        let carried = Carried::from_stacks([("bhc:red_heart_canister", 2)]);
        assert_eq!(carried.health_bonus(&c), 4);
    }

    #[test]
    fn every_colour_counts_including_soul() {
        let c = config();
        let carried = Carried::from_stacks([
            ("bhc:red_heart_canister", 1),
            ("bhc:yellow_heart_canister", 1),
            ("bhc:green_heart_canister", 1),
            ("bhc:blue_heart_canister", 1),
            ("bhc:soul_heart_canister", 1),
        ]);
        assert_eq!(carried.capped_total(&c), 5);
        assert_eq!(carried.health_bonus(&c), 10);
    }

    #[test]
    fn each_colour_is_capped_by_the_config() {
        let c = config();
        let carried = Carried::from_stacks([
            ("bhc:red_heart_canister", 12),
            ("bhc:blue_heart_canister", 3),
        ]);
        assert_eq!(carried.capped_count(Tier::Red, c.heart_stack_size), 10);
        assert_eq!(carried.capped_count(Tier::Blue, c.heart_stack_size), 3);
        assert_eq!(carried.capped_total(&c), 13);
        assert_eq!(carried.health_bonus(&c), 26);
    }

    #[test]
    fn multiple_stacks_of_one_colour_share_the_cap() {
        let c = config();
        let carried =
            Carried::from_stacks([("bhc:red_heart_canister", 7), ("bhc:red_heart_canister", 5)]);
        assert_eq!(carried.count(Tier::Red), 12);
        assert_eq!(carried.capped_total(&c), 10);
        assert_eq!(carried.health_bonus(&c), 20);
    }

    #[test]
    fn a_smaller_config_cap_reduces_the_bonus() {
        let c = parse_config("heart_stack_size = 3\n");
        let carried = Carried::from_stacks([("bhc:red_heart_canister", 8)]);
        assert_eq!(carried.health_bonus(&c), 6);
    }

    #[test]
    fn a_zero_cap_turns_the_bonus_off() {
        let c = parse_config("heart_stack_size = 0\n");
        let carried = Carried::from_stacks([("bhc:red_heart_canister", 8)]);
        assert_eq!(carried.capped_total(&c), 0);
        assert_eq!(carried.health_bonus(&c), 0);
    }

    #[test]
    fn non_canister_items_are_ignored() {
        let c = config();
        let mut carried = Carried::new();
        assert!(!carried.add_stack("minecraft:stick", 64));
        assert!(!carried.add_stack("bhc:red_heart", 4));
        assert!(!carried.add_stack("bhc:canister", 1));
        assert!(carried.add_stack("bhc:red_heart_canister", 2));
        assert_eq!(carried.health_bonus(&c), 4);
    }

    #[test]
    fn health_keeps_the_gap_below_max_on_gain() {
        assert_eq!(next_health(20.0, 20.0, 24.0), 24.0);
        assert_eq!(next_health(15.0, 20.0, 24.0), 19.0);
        assert_eq!(next_health(24.0, 20.0, 24.0), 24.0);
    }

    #[test]
    fn health_keeps_the_gap_below_max_on_loss() {
        assert_eq!(next_health(24.0, 24.0, 20.0), 20.0);
        assert_eq!(next_health(22.0, 24.0, 20.0), 18.0);
    }

    #[test]
    fn health_is_clamped_to_the_new_range() {
        assert_eq!(next_health(0.0, 20.0, 4.0), 0.0);
        assert_eq!(next_health(2.0, 20.0, 4.0), 0.0);
        assert_eq!(next_health(50.0, 20.0, 24.0), 24.0);
        assert_eq!(next_health(19.5, 20.0, 24.0), 23.5);
    }

    #[test]
    fn modifier_id_matches_upstream() {
        assert_eq!(HEALTH_MODIFIER_ID, "bhc:extra_health");
    }

    #[test]
    fn mob_drop_config_parses_and_clamps() {
        let c = parse_config(
            "mob_drops = false\n\
             heart_drop_amount = 3\n\
             red_heart_drop_chance = 0.5\n\
             blue_heart_drop_chance = 4.0\n\
             green_heart_drop_chance = -1\n\
             yellow_heart_drop_chance = nope\n",
        );
        assert!(!c.mob_drops);
        assert_eq!(c.heart_drop_amount, 3);
        assert_eq!(c.chance(MiniHeart::Red), 0.5);
        assert_eq!(c.chance(MiniHeart::Blue), 1.0);
        assert_eq!(c.chance(MiniHeart::Green), 0.0);
        assert_eq!(c.chance(MiniHeart::Yellow), 1.0);

        let d = parse_config(
            "mob_drops = maybe\n\
             heart_drop_amount = -1\n\
             red_heart_drop_chance = 0.25\n",
        );
        assert!(d.mob_drops);
        assert_eq!(d.heart_drop_amount, 0);
        assert_eq!(d.chance(MiniHeart::Red), 0.25);
        assert_eq!(
            parse_config("heart_drop_amount = 5000\n").heart_drop_amount,
            HEART_DROP_AMOUNT_MAX
        );
    }

    #[test]
    fn config_round_trips_mob_drop_settings() {
        let c = parse_config(
            "mob_drops = false\n\
             heart_drop_amount = 2\n\
             red_heart_drop_chance = 0.33\n",
        );
        assert_eq!(parse_config(&format_config(&c)), c);
    }

    #[test]
    fn miniature_heart_ids_match_upstream() {
        assert_eq!(MiniHeart::Red.item_id(), "bhc:red_heart");
        assert_eq!(MiniHeart::Yellow.item_id(), "bhc:yellow_heart");
        assert_eq!(MiniHeart::Green.item_id(), "bhc:green_heart");
        assert_eq!(MiniHeart::Blue.item_id(), "bhc:blue_heart");
    }

    #[test]
    fn mob_classes_follow_upstream_categories_and_bosses() {
        assert_eq!(class_of("minecraft:zombie", "monster"), MobClass::Hostile);
        assert_eq!(class_of("minecraft:cow", "creature"), MobClass::Passive);
        assert_eq!(
            class_of("minecraft:armadillo", "creature"),
            MobClass::Passive
        );
        assert_eq!(class_of("minecraft:wither", "monster"), MobClass::Boss);
        assert_eq!(class_of("minecraft:warden", "monster"), MobClass::Boss);
        assert_eq!(
            class_of("minecraft:ender_dragon", "monster"),
            MobClass::Dragon
        );
        assert_eq!(class_of("minecraft:player", "misc"), MobClass::Other);
    }

    #[test]
    fn default_groups_match_upstream_drops_json() {
        assert_eq!(MiniHeart::Red.default_group(), DropGroup::Hostile);
        assert_eq!(MiniHeart::Yellow.default_group(), DropGroup::Boss);
        assert_eq!(MiniHeart::Green.default_group(), DropGroup::Dragon);
        assert_eq!(MiniHeart::Blue.default_group(), DropGroup::Warden);
    }

    #[test]
    fn chance_rolls_use_upstream_truncated_percent() {
        assert!(!roll(0.0, 0));
        assert!(roll(0.15, 14));
        assert!(!roll(0.15, 15));
        assert!(roll(0.155, 14));
        assert!(!roll(0.155, 15));
        assert!(roll(1.0, 99));
        assert!(!roll(f64::NAN, 0));
    }

    fn all_mobs_config(amount: u32) -> ServerConfig {
        parse_config(&format!(
            "mob_drops = true\n\
             heart_drop_amount = {amount}\n\
             red_heart_drop_chance = 1.0\n\
             yellow_heart_drop_chance = 1.0\n\
             green_heart_drop_chance = 1.0\n\
             blue_heart_drop_chance = 1.0\n"
        ))
    }

    fn percents(values: &[u32]) -> impl FnMut() -> u32 + '_ {
        let mut values = values.iter().copied();
        move || values.next().unwrap_or(99)
    }

    #[test]
    fn a_zombie_drops_the_configured_red_hearts() {
        let c = all_mobs_config(2);
        let drops = heart_drops("minecraft:zombie", "monster", &c, percents(&[0]));
        assert_eq!(
            drops,
            vec![HeartDrop {
                heart: MiniHeart::Red,
                count: 2,
            }]
        );
    }

    #[test]
    fn a_cow_drops_no_hearts_and_rolls_nothing() {
        let c = all_mobs_config(1);
        let mut rolled = false;
        let drops = heart_drops("minecraft:cow", "creature", &c, || {
            rolled = true;
            0
        });
        assert!(drops.is_empty());
        assert!(!rolled);
    }

    #[test]
    fn a_dragon_drops_only_the_green_heart() {
        let c = all_mobs_config(1);
        let drops = heart_drops("minecraft:ender_dragon", "monster", &c, percents(&[0]));
        assert_eq!(
            drops,
            vec![HeartDrop {
                heart: MiniHeart::Green,
                count: 1,
            }]
        );
    }

    #[test]
    fn a_wither_drops_only_the_yellow_heart() {
        let c = all_mobs_config(1);
        let drops = heart_drops("minecraft:wither", "monster", &c, percents(&[0]));
        assert_eq!(
            drops,
            vec![HeartDrop {
                heart: MiniHeart::Yellow,
                count: 1,
            }]
        );
    }

    #[test]
    fn a_warden_drops_red_yellow_and_blue_like_the_upstream_entries() {
        let c = all_mobs_config(1);
        let drops = heart_drops("minecraft:warden", "monster", &c, percents(&[0, 0, 0]));
        assert_eq!(
            drops,
            vec![
                HeartDrop {
                    heart: MiniHeart::Red,
                    count: 1,
                },
                HeartDrop {
                    heart: MiniHeart::Yellow,
                    count: 1,
                },
                HeartDrop {
                    heart: MiniHeart::Blue,
                    count: 1,
                },
            ]
        );
    }

    #[test]
    fn a_fifteen_percent_chance_drops_below_fifteen_only() {
        let c = parse_config("red_heart_drop_chance = 0.15\n");
        assert_eq!(
            heart_drops("minecraft:zombie", "monster", &c, percents(&[14])).len(),
            1
        );
        assert!(heart_drops("minecraft:zombie", "monster", &c, percents(&[15])).is_empty());
    }

    #[test]
    fn a_disabled_config_drops_nothing_and_rolls_nothing() {
        let c = parse_config(
            "mob_drops = false\n\
             red_heart_drop_chance = 1.0\n",
        );
        let mut rolled = false;
        let drops = heart_drops("minecraft:zombie", "monster", &c, || {
            rolled = true;
            0
        });
        assert!(drops.is_empty());
        assert!(!rolled);
    }

    #[test]
    fn a_zero_amount_drops_nothing() {
        let c = all_mobs_config(0);
        let drops = heart_drops("minecraft:zombie", "monster", &c, percents(&[0]));
        assert!(drops.is_empty());
    }

    #[test]
    fn miniature_hearts_heal_upstream_amounts() {
        let c = config();
        assert_eq!(MiniHeart::Red.heal_amount(), 20);
        assert_eq!(MiniHeart::Yellow.heal_amount(), 40);
        assert_eq!(MiniHeart::Green.heal_amount(), 60);
        assert_eq!(MiniHeart::Blue.heal_amount(), 80);
        assert_eq!(c.heart_heal(MiniHeart::Red), 20);
        assert_eq!(c.heart_heal(MiniHeart::Yellow), 40);
        assert_eq!(c.heart_heal(MiniHeart::Green), 60);
        assert_eq!(c.heart_heal(MiniHeart::Blue), 80);
    }

    #[test]
    fn heal_config_parses_clamps_and_round_trips() {
        let c = parse_config(
            "heart_eating = false\n\
             red_heart_heal = 3\n\
             blue_heart_heal = -4\n\
             green_heart_heal = 5000\n\
             yellow_heart_heal = nope\n",
        );
        assert!(!c.heart_eating);
        assert_eq!(c.heart_heal(MiniHeart::Red), 3);
        assert_eq!(c.heart_heal(MiniHeart::Blue), 0);
        assert_eq!(c.heart_heal(MiniHeart::Green), MINI_HEART_HEAL_MAX);
        assert_eq!(c.heart_heal(MiniHeart::Yellow), 40);
        assert_eq!(parse_config(&format_config(&c)), c);
        assert!(parse_config("heart_eating = maybe\n").heart_eating);
    }

    #[test]
    fn mini_heart_ids_are_not_canisters() {
        for heart in MiniHeart::ALL {
            assert_eq!(MiniHeart::from_item(heart.item_id()), Some(heart));
            assert_eq!(Tier::from_item(heart.item_id()), None);
        }
        for other in [
            "bhc:red_heart_canister",
            "bhc:soul_heart_canister",
            "bhc:canister",
            "minecraft:stick",
            "bhc:red_heart2",
            "",
        ] {
            assert_eq!(MiniHeart::from_item(other), None, "{other}");
        }
    }

    #[test]
    fn healing_adds_the_amount_and_clamps_to_max() {
        assert_eq!(heal_health(10.0, 20.0, 20), 20.0);
        assert_eq!(heal_health(2.0, 40.0, 20), 22.0);
        assert_eq!(heal_health(20.0, 20.0, 20), 20.0);
        assert_eq!(heal_health(0.0, 20.0, 0), 0.0);
        assert_eq!(heal_health(5.0, 100.0, 1000), 100.0);
    }

    #[test]
    fn eating_a_heart_heals_but_never_raises_max_health() {
        let c = config();
        let outcome = use_heart(MiniHeart::Red, 10.0, 20.0, PlayerMode::Other, &c)
            .expect("hearts are edible by default");
        assert_eq!(outcome.health, 20.0);
        assert!(outcome.consume);
        // The outcome has no max-health field: a miniature heart cannot grant
        // permanent hearts (upstream only heals in `ItemHeart.finishUsingItem`).
    }

    #[test]
    fn a_creative_player_keeps_the_heart() {
        let c = config();
        let outcome = use_heart(MiniHeart::Blue, 5.0, 60.0, PlayerMode::Creative, &c)
            .expect("hearts are edible by default");
        assert_eq!(outcome.health, 60.0);
        assert!(!outcome.consume);
    }

    #[test]
    fn a_survival_player_consumes_the_heart_at_full_health_like_upstream() {
        let c = config();
        let outcome = use_heart(MiniHeart::Yellow, 20.0, 20.0, PlayerMode::Other, &c)
            .expect("hearts are edible by default");
        assert_eq!(outcome.health, 20.0);
        assert!(outcome.consume);
    }

    #[test]
    fn heart_eating_off_makes_a_heart_inert() {
        let c = parse_config("heart_eating = false\n");
        assert_eq!(
            use_heart(MiniHeart::Red, 2.0, 20.0, PlayerMode::Other, &c),
            None
        );
    }

    #[test]
    fn player_mode_only_creative_keeps_used_items() {
        assert_eq!(PlayerMode::of(1), PlayerMode::Creative);
        assert!(!PlayerMode::of(1).consumes());
        for mode in [0, 2, 3] {
            assert_eq!(PlayerMode::of(mode), PlayerMode::Other);
            assert!(PlayerMode::of(mode).consumes());
        }
    }

    #[test]
    fn a_heart_use_lasts_thirty_ticks() {
        assert_eq!(heart_use_duration(MiniHeart::Red, &config()), Some(30));
    }

    #[test]
    fn heart_eating_off_starts_no_use() {
        let c = parse_config("heart_eating = false\n");
        assert_eq!(heart_use_duration(MiniHeart::Red, &c), None);
    }

    #[test]
    fn a_relic_apple_heals_twenty_and_clamps_to_max() {
        let outcome = use_relic_apple(16.0, 40.0, PlayerMode::Other);
        assert_eq!(outcome.health, 36.0);
        assert!(outcome.consume);
        assert_eq!(use_relic_apple(30.0, 40.0, PlayerMode::Other).health, 40.0);
        assert_eq!(use_relic_apple(40.0, 40.0, PlayerMode::Other).health, 40.0);
    }

    #[test]
    fn a_creative_player_keeps_the_relic_apple() {
        let outcome = use_relic_apple(16.0, 40.0, PlayerMode::Creative);
        assert_eq!(outcome.health, 36.0);
        assert!(!outcome.consume);
    }

    #[test]
    fn a_relic_apple_applies_resistance_strength_and_haste_at_level_two() {
        // `ItemRelicApple.finishUsingItem` (1.5.0 jar): DAMAGE_RESISTANCE,
        // DAMAGE_BOOST and DIG_SPEED, each 1200 ticks at amplifier 1.
        assert_eq!(
            RELIC_EFFECTS,
            [
                ("minecraft:resistance", 1),
                ("minecraft:strength", 1),
                ("minecraft:haste", 1),
            ]
        );
        assert_eq!(RELIC_EFFECT_TICKS, 1200);
    }

    #[test]
    fn a_relic_apple_also_feeds_twenty_at_point_eight_saturation() {
        // `BaseItem(20, 0.8f)`: nutrition 20, saturation modifier 0.8 — the
        // values `LivingEntity.eat` applies before the heal/effects.
        let outcome = use_relic_apple(10.0, 40.0, PlayerMode::Other);
        assert_eq!(outcome.nutrition, RELIC_NUTRITION);
        assert_eq!(outcome.nutrition, 20);
        assert_eq!(outcome.saturation_modifier, RELIC_SATURATION_MODIFIER);
        assert_eq!(outcome.saturation_modifier, 0.8);
        let creative = use_relic_apple(10.0, 40.0, PlayerMode::Creative);
        assert_eq!(creative.nutrition, 20);
    }

    #[test]
    fn a_relic_apple_is_a_food_use_of_thirty_two_ticks() {
        // `BaseItem(20, 0.8f)` gives the apple a food component, and vanilla's
        // default food use duration is 32 ticks.
        assert_eq!(RELIC_APPLE_ITEM, "bhc:relic_apple");
        assert_eq!(RELIC_USE_TICKS, 32);
        assert_eq!(RELIC_APPLE_HEAL, 20);
        assert_eq!(MiniHeart::from_item(RELIC_APPLE_ITEM), None);
        assert_eq!(Tier::from_item(RELIC_APPLE_ITEM), None);
    }

    #[test]
    fn starting_health_tweak_is_off_by_default_like_upstream() {
        let c = config();
        assert!(!c.allow_starting_health_tweaks);
        assert_eq!(c.starting_health, STARTING_HEALTH_DEFAULT);
        assert_eq!(c.starting_health, 20);
        assert_eq!(starting_health_base(&c), None);
    }

    #[test]
    fn starting_health_base_needs_the_tweak_on_and_a_positive_value() {
        // `StartingHealthHandler`: apply only when the tweak is allowed and
        // `startingHealth > 0`; the value becomes the attribute base.
        let on = parse_config("allow_starting_health_tweaks = true\nstarting_health = 30\n");
        assert_eq!(starting_health_base(&on), Some(30.0));
        let zero = parse_config("allow_starting_health_tweaks = true\nstarting_health = 0\n");
        assert_eq!(starting_health_base(&zero), None);
        let negative = parse_config("allow_starting_health_tweaks = true\nstarting_health = -5\n");
        assert_eq!(starting_health_base(&negative), None);
        let off = parse_config("allow_starting_health_tweaks = false\nstarting_health = 30\n");
        assert_eq!(starting_health_base(&off), None);
    }

    #[test]
    fn starting_health_parses_clamps_and_round_trips() {
        let huge = parse_config("starting_health = 5000\n");
        assert_eq!(huge.starting_health, STARTING_HEALTH_MAX);
        assert_eq!(parse_config("starting_health = nope\n").starting_health, 20);
        let c = parse_config("allow_starting_health_tweaks = true\nstarting_health = 30\n");
        assert_eq!(parse_config(&format_config(&c)), c);
        assert_eq!(parse_config(&format_config(&config())), config());
    }

    #[test]
    fn extra_drop_rates_default_to_upstreams() {
        let c = config();
        assert_eq!(c.bone_drop_rate, BONE_DROP_RATE_DEFAULT);
        assert_eq!(c.bone_drop_rate, 0.18);
        assert_eq!(c.echo_shard_drop_rate, ECHO_SHARD_DROP_RATE_DEFAULT);
        assert_eq!(c.echo_shard_drop_rate, 0.5);
    }

    #[test]
    fn a_wither_skeleton_drops_one_wither_bone_below_the_rate() {
        // `DropHandler.onEntityDrop`: WitherSkeleton, nextDouble() < boneDropRate.
        let c = config();
        assert_eq!(
            extra_drops("minecraft:wither_skeleton", &c, percents(&[17])),
            vec![ExtraDrop {
                item: WITHER_BONE_ITEM,
                count: 1
            }]
        );
        assert!(extra_drops("minecraft:wither_skeleton", &c, percents(&[18])).is_empty());
    }

    #[test]
    fn a_warden_drops_one_echo_shard_below_the_rate() {
        let c = config();
        assert_eq!(
            extra_drops("minecraft:warden", &c, percents(&[49])),
            vec![ExtraDrop {
                item: ECHO_SHARD_ITEM,
                count: 1
            }]
        );
        assert!(extra_drops("minecraft:warden", &c, percents(&[50])).is_empty());
    }

    #[test]
    fn non_source_mobs_roll_no_extra_drop() {
        let c = config();
        for kind in ["minecraft:zombie", "minecraft:cow", "minecraft:skeleton"] {
            let mut rolled = false;
            let drops = extra_drops(kind, &c, || {
                rolled = true;
                0
            });
            assert!(drops.is_empty(), "{kind}");
            assert!(!rolled, "{kind} must not draw");
        }
    }

    #[test]
    fn rate_one_always_drops_and_rate_zero_never_does() {
        let full = parse_config("bone_drop_rate = 1.0\necho_shard_drop_rate = 1.0\n");
        assert_eq!(
            extra_drops("minecraft:wither_skeleton", &full, percents(&[99])).len(),
            1
        );
        assert_eq!(
            extra_drops("minecraft:warden", &full, percents(&[99])).len(),
            1
        );
        let none = parse_config("bone_drop_rate = 0.0\necho_shard_drop_rate = 0.0\n");
        assert!(extra_drops("minecraft:wither_skeleton", &none, percents(&[0])).is_empty());
        assert!(extra_drops("minecraft:warden", &none, percents(&[0])).is_empty());
    }

    #[test]
    fn a_disabled_drop_table_rolls_no_extra_drop() {
        let c = parse_config("mob_drops = false\nbone_drop_rate = 1.0\n");
        let mut rolled = false;
        let drops = extra_drops("minecraft:wither_skeleton", &c, || {
            rolled = true;
            0
        });
        assert!(drops.is_empty());
        assert!(!rolled);
    }

    #[test]
    fn extra_drop_rates_parse_clamp_and_round_trip() {
        let c = parse_config("bone_drop_rate = 2.0\necho_shard_drop_rate = -1\n");
        assert_eq!(c.bone_drop_rate, 1.0);
        assert_eq!(c.echo_shard_drop_rate, 0.0);
        assert_eq!(parse_config("bone_drop_rate = nope\n").bone_drop_rate, 0.18);
        assert_eq!(parse_config(&format_config(&c)), c);
    }

    #[test]
    fn patch_defaults_match_upstream() {
        // `ConfigHandler$General` + `RegistryHandler` (1.5.0 jar): heal in
        // half-hearts (2 = 1 full heart), cooldown seconds, durability uses.
        let c = config();
        assert_eq!(c.patch_heal(MiniHeart::Red), 2);
        assert_eq!(c.patch_heal(MiniHeart::Yellow), 6);
        assert_eq!(c.patch_heal(MiniHeart::Green), 10);
        assert_eq!(c.patch_heal(MiniHeart::Blue), 20);
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Red), 5);
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Yellow), 10);
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Green), 20);
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Blue), 30);
        assert_eq!(PATCH_DURABILITY[MiniHeart::Red.index()], 20);
        assert_eq!(PATCH_DURABILITY[MiniHeart::Yellow.index()], 25);
        assert_eq!(PATCH_DURABILITY[MiniHeart::Green.index()], 30);
        assert_eq!(PATCH_DURABILITY[MiniHeart::Blue.index()], 50);
        assert_eq!(patch_item_id(MiniHeart::Red), "bhc:red_heart_patch");
        assert_eq!(
            patch_from_item("bhc:blue_heart_patch"),
            Some(MiniHeart::Blue)
        );
        assert_eq!(patch_from_item("bhc:blue_heart"), None);
    }

    #[test]
    fn a_patch_heals_instantly_and_starts_its_cooldown() {
        let c = config();
        let outcome = use_patch(MiniHeart::Blue, 18.0, 40.0, PlayerMode::Other, 0, false, &c)
            .expect("a ready patch applies");
        assert_eq!(outcome.health, 38.0);
        assert_eq!(outcome.cooldown_ticks, 600);
        assert!(!outcome.breaks);
        // Clamped at max, like every heal here.
        let capped = use_patch(MiniHeart::Blue, 39.0, 40.0, PlayerMode::Other, 0, false, &c)
            .expect("still applies at full health, as upstream's heal does");
        assert_eq!(capped.health, 40.0);
    }

    #[test]
    fn a_patch_on_cooldown_does_nothing() {
        let c = config();
        assert_eq!(
            use_patch(MiniHeart::Red, 10.0, 40.0, PlayerMode::Other, 0, true, &c),
            None
        );
    }

    #[test]
    fn a_patch_breaks_at_its_durability_unless_creative() {
        let c = config();
        // Red durability 20: the 20th use (damage 19 -> 20) breaks it.
        let last = use_patch(MiniHeart::Red, 10.0, 40.0, PlayerMode::Other, 19, false, &c)
            .expect("the breaking use still heals");
        assert!(last.breaks);
        let creative = use_patch(
            MiniHeart::Red,
            10.0,
            40.0,
            PlayerMode::Creative,
            19,
            false,
            &c,
        )
        .expect("creative use applies");
        assert!(!creative.breaks);
        let early = use_patch(MiniHeart::Red, 10.0, 40.0, PlayerMode::Other, 18, false, &c)
            .expect("early use applies");
        assert!(!early.breaks);
    }

    #[test]
    fn patch_config_parses_clamps_and_round_trips() {
        let c = parse_config(
            "red_patch_cooldown = 0\nblue_patch_heal_amount = 5000\ngreen_patch_cooldown = -3\n",
        );
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Red), 0);
        assert_eq!(c.patch_heal(MiniHeart::Blue), PATCH_HEAL_MAX);
        assert_eq!(c.patch_cooldown_seconds(MiniHeart::Green), 0);
        assert_eq!(
            parse_config("red_patch_heal_amount = nope\n").patch_heal(MiniHeart::Red),
            2
        );
        assert_eq!(parse_config(&format_config(&c)), c);
    }

    #[test]
    fn the_four_heartpulse_belts_name_their_heart_types() {
        assert_eq!(belt_item_id(MiniHeart::Red), "bhc:red_heartpulse_belt");
        assert_eq!(
            belt_item_id(MiniHeart::Yellow),
            "bhc:yellow_heartpulse_belt"
        );
        assert_eq!(belt_item_id(MiniHeart::Green), "bhc:green_heartpulse_belt");
        assert_eq!(belt_item_id(MiniHeart::Blue), "bhc:blue_heartpulse_belt");
        for heart in MiniHeart::ALL {
            assert_eq!(belt_from_item(belt_item_id(heart)), Some(heart));
        }
        assert_eq!(belt_from_item("bhc:red_heart_canister"), None);
        assert_eq!(belt_from_item("minecraft:stick"), None);
    }

    #[test]
    fn the_belt_multipliers_are_upstreams_heart_type_multipliers() {
        // `HeartType.java`: RED(20,1), YELLOW(40,2), GREEN(60,3), BLUE(80,4), SOUL(0,0).
        assert_eq!(belt_multiplier(MiniHeart::Red), 1);
        assert_eq!(belt_multiplier(MiniHeart::Yellow), 2);
        assert_eq!(belt_multiplier(MiniHeart::Green), 3);
        assert_eq!(belt_multiplier(MiniHeart::Blue), 4);
    }

    #[test]
    fn the_belt_bonuses_match_heart_pulse_handler() {
        // `HeartPulseHandler.applyMovementSpeed`: 0.12 * multiplier, add_multiplied_base;
        // `applyStepHeight`: 0.4, add_value; `applyJumpStrength`: 0.08 * multiplier, add_value.
        assert!((belt_movement_speed_bonus(1) - 0.12).abs() < 1e-9);
        assert!((belt_movement_speed_bonus(4) - 0.48).abs() < 1e-9);
        assert!((belt_step_height_bonus() - 0.4).abs() < 1e-9);
        assert!((belt_jump_strength_bonus(1) - 0.08).abs() < 1e-9);
        assert!((belt_jump_strength_bonus(4) - 0.32).abs() < 1e-9);
    }

    #[test]
    fn the_highest_carried_belt_wins_and_a_stick_is_no_belt() {
        // Upstream has one Curios belt slot, so carrying several never stacks:
        // the best belt carried supplies the multiplier.
        let with_stick = [
            "minecraft:stick",
            "bhc:yellow_heartpulse_belt",
            "bhc:red_heartpulse_belt",
        ];
        assert_eq!(carried_belt(with_stick), Some(MiniHeart::Yellow));
        let two = ["bhc:blue_heartpulse_belt", "bhc:green_heartpulse_belt"];
        assert_eq!(carried_belt(two), Some(MiniHeart::Blue));
        assert_eq!(carried_belt(["minecraft:stick"]), None);
        assert_eq!(carried_belt(std::iter::empty()), None);
    }

    #[test]
    fn a_belt_cancels_a_fall_of_at_most_six_blocks() {
        // `HeartPulseHandler.onLivingFall`: distance <= 6.0f -> setCanceled(true).
        assert!(belt_cancels_fall(3.0));
        assert!(belt_cancels_fall(6.0));
        assert!(!belt_cancels_fall(6.01));
        assert!(!belt_cancels_fall(7.0));
        assert!(!belt_cancels_fall(f64::NAN));
    }

    #[test]
    fn the_belt_modifier_ids_and_attribute_ids_are_upstreams() {
        assert_eq!(
            BELT_MOVEMENT_SPEED_MODIFIER_ID,
            "bhc:heartpulse_movement_speed"
        );
        assert_eq!(BELT_STEP_HEIGHT_MODIFIER_ID, "bhc:heartpulse_step_height");
        assert_eq!(
            BELT_JUMP_STRENGTH_MODIFIER_ID,
            "bhc:heartpulse_jump_strength"
        );
        assert_eq!(MOVEMENT_SPEED_ATTRIBUTE, "minecraft:movement_speed");
        assert_eq!(STEP_HEIGHT_ATTRIBUTE, "minecraft:step_height");
        assert_eq!(JUMP_STRENGTH_ATTRIBUTE, "minecraft:jump_strength");
    }
}
