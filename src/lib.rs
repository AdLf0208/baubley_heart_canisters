//! Baubley Heart Canisters — the one `impl Hooks` at the crate root.
//!
//! A carried canister stack raises the carrier's maximum health by two points
//! (`HealthModifier.java:161`), each colour capped by `heart_stack_size`; the miniature hearts
//! are eaten over 30 ticks and heal their tier's amount (`ItemHeart.java:38-69`); mobs drop
//! them through `loot_drops` with upstream's `drops.json` defaults.
//!
//! The same shape the retired `.hnmod` had, one hook per moment:
//!
//! | Retired injection | SDK |
//! |---|---|
//! | `server_about_to_start` reading `config/bhc.conf` by hand | `register_configs` + `config_loading`/`config_reloading` (the game writes and reads the file) |
//! | `player_tick` (acting player only) | `player_tick_post`, once per player (host and guests alike) |
//! | `use_duration` / `use_animation` global hooks | an [`ItemPart`] on the four miniature hearts |
//! | `living_entity_use_item_finish` writing health + the hand | the same hook, with `event.result` carrying the consumed stack |
//! | `loot_drops` reading the mob table for a category | the same hook, with `EntityRef::classification` |
//! | `player_respawned` re-applying the modifier | dropped: `player_tick_post` names every player and runs after a respawn |
//! | `server_tick` resending a guest's inventory | dropped: `event.result` is what the engine hands back |
//!
//! The rules themselves live in [`runtime`], byte-identical to the retired bundle's
//! `runtime.rs` and tested by `cargo test` without the game.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use mod_api::{
    self, ActiveEffect, AttributeModifier, AttributeOperation, ClientHost, Config as ModConfig,
    ConfigFile, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, EquipmentSlot, GameMode,
    GameRuleValue, Hand, Hooks, Host, HostSide, HostTransaction, Identifier, InteractionResult,
    ItemKey, ItemPart, ItemPlace, ItemResource, ItemStack, LevelReadError,
    LivingEntityUseItemFinishEvent, LootDropsEvent, MenuClickedEvent, MenuClosedEvent, MenuReplace,
    MenuSlotBacking, MobCategory, ModifierLifetime, PlaceProvider, PlayerRef, PlayerTickPostEvent,
    RandomSource, RegisterConfigsEvent, Registrar, RegistrationContext, ServerHost, Transaction,
    UseAnimation, UseAnimationEvent, UseDurationEvent, UseItemEvent,
};

#[cfg(not(target_arch = "wasm32"))]
use mod_api::{InventorySlot, InventorySlotDefinition, ModPlace};

pub mod runtime;

use runtime::{
    CONFIG_FILE, Carried, HEALTH_MODIFIER_ID, MiniHeart, PlayerMode, RELIC_APPLE_ITEM,
    RELIC_EFFECT_TICKS, RELIC_EFFECTS, RELIC_USE_TICKS, ServerConfig, extra_drops, format_config,
    heart_drops, heart_use_duration, next_health, parse_config, patch_item_id,
    starting_health_base, use_heart, use_patch, use_relic_apple,
};

/// The attribute the canisters raise (`HealthModifier.java:19,171`).
const MAX_HEALTH: &str = "minecraft:max_health";

/// The inventory slots the retired bundle counted: the main inventory (0–35) and the off hand
/// (40), not the armour or body slots a canister can never sit in.
const COUNTED_SLOTS: std::ops::RangeInclusive<u32> = 0..=35;
const OFF_HAND_SLOT: u32 = 40;

/// The session state the hooks, item Parts and inventory slots share: the server settings,
/// plus the mapping from a mod-place key to the player's amulet container slot.
type Shared = Arc<Mutex<State>>;

#[derive(Default)]
struct State {
    /// Upstream's defaults until the game hands the file back at `config_loading`.
    config: ServerConfig,
    /// Keys handed to `PlaceProvider` by `InventorySlot::place`: key -> (uuid, player slot,
    /// container slot). Populated on every slot resolution/sync, so it needs no save file.
    amulet_places: HashMap<u64, (u128, i32, usize)>,
    /// The open amulet windows: (uuid, window) -> the player slot of the amulet it shows.
    windows: HashMap<(u128, i32), i32>,
}

impl State {
    fn config(&self) -> ServerConfig {
        self.config.clone()
    }
}

#[derive(Default)]
struct Mod {
    state: Shared,
}

impl Mod {
    fn config(&self) -> ServerConfig {
        lock(&self.state).config()
    }

    /// `ModConfigEvent.Loading`/`Reloading`: keep the text this mod's server file holds.
    fn read_config(&self, file: &ConfigFile) {
        if file.mod_id != "bhc" || file.file != CONFIG_FILE {
            return;
        }
        lock(&self.state).config = parse_config(&file.text);
    }
}

/// The state lock is only ever held for a field read or write; poison means another hook
/// panicked while holding it, and continuing with a half-written config would be worse.
fn lock(state: &Shared) -> std::sync::MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Attach the 30-tick eat to the four miniature hearts: the use time and the eat pose.
    fn register(&self, r: &mut dyn Registrar, _context: &RegistrationContext) {
        for heart in MiniHeart::ALL {
            let item = r.item_key(heart.item_id());
            r.item_part(
                item,
                MiniHeartPart {
                    heart,
                    state: Arc::clone(&self.state),
                },
            );
        }
        // The relic apple is eaten like a miniature heart but on vanilla's
        // 32-tick food duration, with no config switch (upstream's always-edible
        // food; `ItemRelicApple`/`BaseItem(20, 0.8f)`).
        let relic_apple = r.item_key(RELIC_APPLE_ITEM);
        r.item_part(relic_apple, RelicApplePart);
        // One instant-use Part per heart patch (`ItemHeartPatch.use`).
        for heart in MiniHeart::ALL {
            let patch = r.item_key(patch_item_id(heart));
            r.item_part(
                patch,
                PatchPart {
                    heart,
                    state: Arc::clone(&self.state),
                },
            );
        }
        // The two amulets are real item containers (four and five canister slots,
        // `HeartAmuletContainer.java:11,17-21`, `SoulHeartAmuletContainer.java:11,17-21`).
        // Their slots are exposed on the survival inventory through ee172b7's
        // mod inventory-slot surface instead of Curios + a bespoke GUI.
        let heart_amulet = r.item_key(HEART_AMULET_ITEM);
        r.item_container(&heart_amulet, |_: &dyn Host| Some(4));
        let soul_amulet = r.item_key(SOUL_AMULET_ITEM);
        r.item_container(&soul_amulet, |_: &dyn Host| Some(5));
        r.place_provider(
            AMULET_PROVIDER,
            Arc::new(AmuletPlaceProvider {
                state: Arc::clone(&self.state),
            }),
        );
        for amulet in [heart_amulet, soul_amulet] {
            let state = Arc::clone(&self.state);
            r.item_part(amulet, AmuletPart { state });
        }
        // Only a native mod can add slots to the inventory; the window above works everywhere.
        #[cfg(not(target_arch = "wasm32"))]
        for index in 0..CANISTER_FOR_SLOT.len() {
            r.inventory_slot(
                &format!("bhc:heart_slot_{index}"),
                InventorySlotDefinition::new(Arc::new(AmuletSlot {
                    index,
                    state: Arc::clone(&self.state),
                }))
                .with_position([180, 44 + (index as i16) * 18]),
            )
            .expect("bhc owns its amulet inventory slots");
        }
    }

    /// The server settings live in `config/bhc.conf`, upstream's path
    /// (`BaubleyHeartCanisters.java:54-60`): the game writes the defaults when the file is
    /// missing and hands the text back at `config_loading`.
    fn register_configs(&self, _host: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        let config = ModConfig::new(
            "bhc",
            ConfigKind::Server,
            &format_config(&ServerConfig::default()),
        )
        .file(CONFIG_FILE);
        event.configs.push(config);
    }

    fn config_loading(&self, _host: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        self.read_config(event.config);
    }

    fn config_reloading(&self, _host: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        self.read_config(event.config);
    }

    /// A click in an amulet's window, which moves nothing by itself.
    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        let slot = lock(&self.state)
            .windows
            .get(&(event.uuid, event.window))
            .copied();
        if let Some(slot) = slot {
            amulet_clicked(host, event, slot);
        }
    }

    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        lock(&self.state)
            .windows
            .remove(&(event.uuid, event.window));
    }

    /// After each player's tick: count the canisters they carry and keep the max-health
    /// modifier in step. It runs for every player, so the LAN guest the retired bundle had to
    /// find in the hub is covered, and a respawn without the modifier gets it back.
    fn player_tick_post(&self, host: HostSide, event: &mut PlayerTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        let Some(carried) = amulet_or_carried_canisters(&mut *host, event.player) else {
            return;
        };
        apply_health(host, event.player, &carried, &self.config());
    }

    /// `LivingEntityUseItemEvent.Finish`: heal the acting player by the tier's amount and hand
    /// back one fewer heart unless they are creative (`ItemHeart.java:55-68`). The engine puts
    /// `event.result` in the hand and syncs it, so no inventory resend is needed.
    fn living_entity_use_item_finish(
        &self,
        host: HostSide,
        event: &mut LivingEntityUseItemFinishEvent<'_>,
    ) {
        let HostSide::Server(host) = host else {
            return;
        };
        // Only a player has the health and game mode this reads; a mob's use has no page in
        // upstream's item.
        if event.entity.is_some() {
            return;
        }
        let stack = event.stack;
        let item_id = stack.item().id(&*host);
        let heart = MiniHeart::from_item(&item_id);
        let relic_apple = item_id == RELIC_APPLE_ITEM;
        if heart.is_none() && !relic_apple {
            return;
        }
        let Some(player) = host.players().acting_player() else {
            return;
        };
        let Some(living) = host.living(player.entity()) else {
            return;
        };
        let max_health = living.max_health(&*host).unwrap_or(20.0);
        let health = living.health(&*host).unwrap_or(max_health);
        let mode = if player.game_mode(&*host) == Some(GameMode::Creative) {
            PlayerMode::Creative
        } else {
            PlayerMode::Other
        };
        if let Some(heart) = heart {
            let Some(outcome) = use_heart(heart, health, max_health, mode, &self.config()) else {
                return;
            };
            if (outcome.health - health).abs() > f32::EPSILON {
                living.set_health(host, outcome.health);
            }
            if outcome.consume {
                *event.result = one_less(stack);
            }
            return;
        }
        // `ItemRelicApple.finishUsingItem`: `eat()` first (its food half
        // feeds below; the shrink unless creative), then Resistance /
        // Strength / Haste for 1200 ticks at amplifier 1, then `heal(20)`.
        // The apple stays a plain item whose effects this hook owns (the
        // miniature-heart shape), so `eat()`'s nutrition/saturation are
        // applied explicitly through `player_feed` rather than a food
        // component the vanilla path would also fire.
        let outcome = use_relic_apple(health, max_health, mode);
        // `eat()`'s food half: nutrition 20 at saturation modifier 0.8
        // (`BaseItem(20, 0.8f)`), before the effects and the heal.
        let _ = player.feed(host, outcome.nutrition, outcome.saturation_modifier);
        for (effect_id, amplifier) in RELIC_EFFECTS {
            if let Some(key) = host.effect_key(effect_id) {
                let effect =
                    ActiveEffect::new(key, RELIC_EFFECT_TICKS, amplifier, false, true, true);
                let _ = living.add_effect(host, &effect);
            }
        }
        if (outcome.health - health).abs() > f32::EPSILON {
            living.set_health(host, outcome.health);
        }
        if outcome.consume {
            *event.result = one_less(stack);
        }
    }

    /// A mob's drops are rolled: add the configured miniature hearts from upstream's
    /// `drops.json` defaults (`DropHandler.java:32-119`). Only a mob death's loot is touched: a
    /// block break names no mob, a player's use sets `used`, and a leashed mob's lead drop names
    /// the mob without a death's damage source.
    ///
    /// The world's `mob_drops` rule is read here, not trusted to the engine: the engine clears
    /// the mob's loot table when the rule is off but still dispatches this hook and spawns what
    /// it returns, so a drop table of the port's own would ignore `/gamerule mob_drops false`.
    fn loot_drops(&self, host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
        let context = event.context;
        let Some((entity, kind)) = context.entity else {
            return;
        };
        if drop_call(true, context.used, context.damage_source.is_some()) != DropCall::MobDeath {
            return;
        }
        let config = self.config();
        if !config.mob_drops || config.heart_drop_amount == 0 {
            return;
        }
        let Some(level) = host.level(context.dimension) else {
            return;
        };
        if !mob_loot_allowed(level.game_rule(&*host, MOB_DROPS_RULE)) {
            return;
        }
        let category = host
            .entity(entity)
            .and_then(|dead| dead.classification(&*host))
            .map_or("", category_name);
        let drawn = level.with_random(&mut *host, |random| {
            let mut next_percent =
                || u32::try_from(random.next_int_bound(100).unwrap_or(0)).unwrap_or(0);
            let hearts = heart_drops(kind, category, &config, &mut next_percent);
            // `DropHandler.onEntityDrop`'s extra drops ride the same death:
            // a wither skeleton's wither bone and a warden's echo shard,
            // each one stack, rolled after the heart table from the same
            // level random. (Upstream spawns them beside the event's drops;
            // here they join `event.drops`, under the same mob_drops config
            // and world-rule gates the heart table already honours.)
            let extras = extra_drops(kind, &config, &mut next_percent);
            (hearts, extras)
        });
        let Some((drops, extras)) = drawn else {
            return;
        };
        event.drops.extend(
            drops
                .into_iter()
                .filter_map(|drop| item_stack(&*host, drop.heart.item_id(), drop.count)),
        );
        event.drops.extend(
            extras
                .into_iter()
                .filter_map(|drop| item_stack(&*host, drop.item, drop.count)),
        );
    }
}

/// The 30-tick chew and the eat pose of one miniature heart (`ItemHeart.java:38-52`). One Part
/// carries both, because an item takes one Part of a kind.
struct MiniHeartPart {
    heart: MiniHeart,
    state: Shared,
}

#[mod_api::horizon_part]
impl ItemPart for MiniHeartPart {
    /// `Item.getUseDuration`: 30 ticks while `heart_eating` is on; with it off the heart starts
    /// no use at all, so it is inert without a veto.
    fn use_duration(&self, _host: &dyn Host, event: &mut UseDurationEvent<'_>) {
        let config = lock(&self.state).config();
        if let Some(ticks) = heart_use_duration(self.heart, &config) {
            event.duration = ticks;
        }
    }

    /// `Item.getUseAnimation`: the first-person eat pose (`UseAnim.EAT`).
    fn use_animation(&self, _host: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Eat;
    }
}

/// The relic apple's food chew and eat pose. Upstream's apple carries a
/// `food` component (`BaseItem(20, 0.8f)`, always edible), so vanilla's
/// default food duration (32 ticks) and eat animation apply; unlike the
/// miniature hearts there is no `heart_eating` switch for it. One Part
/// carries both, as the hearts' does.
struct RelicApplePart;

#[mod_api::horizon_part]
impl ItemPart for RelicApplePart {
    /// Vanilla food `getUseDuration`: 32 ticks.
    fn use_duration(&self, _host: &dyn Host, event: &mut UseDurationEvent<'_>) {
        event.duration = RELIC_USE_TICKS;
    }

    /// The food component's eat animation (`UseAnim.EAT`).
    fn use_animation(&self, _host: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Eat;
    }
}

/// One heart patch's instant use (`ItemHeartPatch.use`): heal the tier amount
/// at once, take one damage, start the item cooldown, and break at the
/// patch's durability unless creative. The server decides; the client only
/// ends its click, or it would go on to use the off hand's item as well.
struct PatchPart {
    heart: MiniHeart,
    state: Shared,
}

#[mod_api::horizon_part]
impl ItemPart for PatchPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Consume);
        };
        let player = host.player(event.player)?;
        let living = host.living(player.entity())?;
        let group = host.item_cooldown_group(event.stack);
        let on_cooldown = player.has_item_cooldown(&*host, &group).unwrap_or(false);
        let max_health = living.max_health(&*host).unwrap_or(20.0);
        let health = living.health(&*host).unwrap_or(max_health);
        let mode = if player.game_mode(&*host) == Some(GameMode::Creative) {
            PlayerMode::Creative
        } else {
            PlayerMode::Other
        };
        let damage = event.stack.damage();
        let config = lock(&self.state).config();
        let outcome = use_patch(
            self.heart,
            health,
            max_health,
            mode,
            damage,
            on_cooldown,
            &config,
        )?;
        if (outcome.health - health).abs() > f32::EPSILON {
            living.set_health(host, outcome.health);
        }
        let _ = player.set_item_cooldown(host, &group, outcome.cooldown_ticks);
        let slot = match event.hand {
            Hand::Main => EquipmentSlot::MainHand,
            Hand::Off => EquipmentSlot::OffHand,
        };
        if outcome.breaks {
            if living.set_equipment(host, slot, None).is_err() {
                return None;
            }
        } else {
            let mut next = event.stack.clone();
            next.set_damage(damage.saturating_add(1));
            if living.set_equipment(host, slot, Some(next)).is_err() {
                return None;
            }
        }
        Some(InteractionResult::SuccessServer)
    }
}

/// The canisters one player carries, from their main inventory and off hand. The server's slot
/// list is the authority for a host and a guest alike.
fn carried_canisters(host: &dyn Host, player: PlayerRef) -> Option<Carried> {
    let slots = player.inventory_slots(host)?;
    let items: Vec<(String, u32)> = slots
        .iter()
        .filter(|(slot, _)| COUNTED_SLOTS.contains(slot) || *slot == OFF_HAND_SLOT)
        .map(|(_, stack)| (stack.item().id(host), stack.count()))
        .collect();
    Some(Carried::from_stacks(
        items.iter().map(|(item, count)| (item.as_str(), *count)),
    ))
}

/// Apply (or update) this mod's max-health modifier and keep the current health the same
/// distance below the maximum, as `updatePlayerHealth` does (`HealthModifier.java:149-182`).
/// The modifier is saved with the player, as upstream's `addPermanentModifier` does. A transient
/// one is gone when the player is loaded again: the game cuts their health to 20, and giving the
/// canisters' share back on top healed them.
fn apply_health(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    carried: &Carried,
    config: &ServerConfig,
) {
    let Some(living) = host.living(player.entity()) else {
        return;
    };
    // The starting-health tweak (`StartingHealthHandler`): while enabled,
    // the `MAX_HEALTH` base is the configured value — written here, before
    // the bonus modifier is read, so effective max is base + bonus. Upstream
    // writes on join only; this port re-checks every tick and writes only
    // when the base differs, which covers joins and config reloads alike
    // and never touches the base while the tweak is off (a base installed
    // earlier stays saved, as upstream's does).
    if let Some(base) = starting_health_base(config)
        && living.attribute_base(&*host, MAX_HEALTH) != Some(base)
    {
        let _ = living.set_attribute_base(host, MAX_HEALTH, base);
    }
    let Some(old_max) = living.attribute_value(&*host, MAX_HEALTH) else {
        return;
    };
    let old_health = living.health(&*host).unwrap_or(old_max as f32);
    let Some(modifier) = health_modifier(f64::from(carried.health_bonus(config))) else {
        return;
    };
    let present = living
        .attribute_modifiers(&*host, MAX_HEALTH)
        .unwrap_or_default();
    let present = present
        .iter()
        .find(|known| known.id == modifier.id)
        .map_or(0.0, |known| known.amount);
    if (present - modifier.amount).abs() < f64::EPSILON {
        return;
    }
    if !living.replace_attribute_modifier(host, MAX_HEALTH, modifier, ModifierLifetime::Permanent) {
        return;
    }
    let new_max = living
        .attribute_value(&*host, MAX_HEALTH)
        .unwrap_or(old_max) as f32;
    let new_health = next_health(old_health, old_max as f32, new_max);
    if (new_health - old_health).abs() > f32::EPSILON {
        living.set_health(host, new_health);
    }
}

/// Upstream's modifier (`HealthModifier.java:19,171`): `bhc:extra_health`, `ADD_VALUE`.
fn health_modifier(amount: f64) -> Option<AttributeModifier> {
    let id = Identifier::parse(HEALTH_MODIFIER_ID).ok()?;
    Some(AttributeModifier::new(
        id,
        amount,
        AttributeOperation::AddValue,
    ))
}

/// The stack after eating one of it: `None` when the last one goes (`stack.consume(1)`).
fn one_less(stack: &ItemStack) -> Option<ItemStack> {
    stack.clone().shrink(1)
}

/// A default-component stack of `count` `item`, the shape upstream's `new ItemStack(heart)` has.
fn item_stack(host: &dyn Host, item: &str, count: u32) -> Option<ItemStack> {
    let id = Identifier::parse(item).ok()?;
    let key: ItemKey = host.item_key(&id)?;
    ItemStack::new(key, count)
}

/// The category name the pure core reads. It tests `monster` and nothing else
/// (`runtime::class_of`), as upstream's `instanceof Monster` does (`DropHandler.java:88-109`).
fn category_name(category: MobCategory) -> &'static str {
    match category {
        MobCategory::Monster => "monster",
        _ => "other",
    }
}

/// The registered provider of the amulet's canister slots (`ItemPlace::Mod`).
const AMULET_PROVIDER: &str = "bhc:amulet";
/// Upstream's plain amulet has four colour slots; the soul amulet adds a fifth
/// (`HeartAmuletContainer.java:11,17-21`, `SoulHeartAmuletContainer.java:11,17-21`).
const HEART_AMULET_ITEM: &str = "bhc:heart_amulet";
const SOUL_AMULET_ITEM: &str = "bhc:soul_heart_amulet";
/// One canister colour per amulet slot, in upstream's slot order.
const CANISTER_FOR_SLOT: [&str; 5] = [
    "bhc:red_heart_canister",
    "bhc:yellow_heart_canister",
    "bhc:green_heart_canister",
    "bhc:blue_heart_canister",
    "bhc:soul_heart_canister",
];

/// How many canister slots an amulet item declares, or `None` for other items.
fn amulet_slot_count(item: &str) -> Option<usize> {
    match item {
        HEART_AMULET_ITEM => Some(4),
        SOUL_AMULET_ITEM => Some(5),
        _ => None,
    }
}

/// Whether mod inventory slot `index` accepts `item`. Each slot holds its own
/// colour's canister, matching upstream's fixed container slots.
fn slot_accepts(index: usize, item: &str) -> bool {
    CANISTER_FOR_SLOT
        .get(index)
        .is_some_and(|want| *want == item)
}

/// `Inventory`'s slot numbers to `ItemPlace::PlayerSlot` numbers (`native_player_inventory.rs`).
fn inv_number_to_place(slot: u32) -> Option<i32> {
    match slot {
        0..=35 => Some(slot as i32),
        40 => Some(-106),
        _ => None,
    }
}

/// A stable key for one player's amulet container slot. Re-deriving the same key on
/// every slot sync keeps the server's advertised bindings stable.
#[cfg(not(target_arch = "wasm32"))]
fn slot_key(uuid: u128, inv_slot: i32, container_slot: usize) -> u64 {
    let mut x = (uuid as u64)
        ^ ((uuid >> 64) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(inv_slot as u32).wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ (container_slot as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The first amulet stack a player carries, with its `ItemPlace::PlayerSlot` number.
/// The amulet's container lives in the stack's own `minecraft:container` component,
/// so its canisters are saved with the player and every write is journaled.
fn find_amulet(host: &dyn Host, player: PlayerRef) -> Option<(i32, ItemStack)> {
    let slots = player.inventory_slots(host)?;
    slots.iter().find_map(|(slot, stack)| {
        let id = stack.item().id(host);
        amulet_slot_count(&id)?;
        Some((inv_number_to_place(*slot)?, stack.clone()))
    })
}

/// The canisters that grant health: the worn amulet's container slots when an
/// amulet is carried, else the carried inventory/off-hand stand-in.
fn amulet_or_carried_canisters(host: &mut dyn ServerHost, player: PlayerRef) -> Option<Carried> {
    if let Some((inv_slot, amulet)) = find_amulet(&*host, player) {
        let count = amulet_slot_count(&amulet.item().id(&*host))?;
        let items: Vec<(String, u32)> = (0..count)
            .filter_map(|slot| {
                let stack = canister_place(player.uuid(), inv_slot, slot).stack(host)?;
                Some((stack.item().id(&*host), stack.count()))
            })
            .collect();
        return Some(Carried::from_stacks(
            items.iter().map(|(item, count)| (item.as_str(), *count)),
        ));
    }
    carried_canisters(&*host, player)
}

/// Canister slot `slot` of the amulet in `inv_slot` of a player.
fn canister_place(player: u128, inv_slot: i32, slot: usize) -> ItemPlace {
    ItemPlace::Nested {
        parent: Box::new(ItemPlace::PlayerSlot {
            player,
            slot: inv_slot,
        }),
        slot,
    }
}

/// What the window of the amulet in `inv_slot` shows; None when no amulet lies there (any more).
fn amulet_contents(
    host: &mut dyn ServerHost,
    player: u128,
    inv_slot: i32,
) -> Option<Vec<Option<ItemStack>>> {
    let amulet = ItemPlace::PlayerSlot {
        player,
        slot: inv_slot,
    }
    .stack(host)?;
    let count = amulet_slot_count(&amulet.item().id(&*host))?;
    Some(
        (0..count)
            .map(|slot| canister_place(player, inv_slot, slot).stack(host))
            .collect(),
    )
}

/// The amulet opened by a right click ("Right click to open!"): one slot per colour.
struct AmuletPart {
    state: Shared,
}

#[mod_api::horizon_part]
impl ItemPart for AmuletPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return Some(InteractionResult::Consume);
        };
        let inv_slot = match event.hand {
            Hand::Main => i32::try_from(host.player(event.player)?.selected_slot(&*host)?).ok()?,
            Hand::Off => inv_number_to_place(OFF_HAND_SLOT)?,
        };
        let items = amulet_contents(host, event.player, inv_slot)?;
        let title = host.hover_name_text(event.stack).ok()?;
        let window = host
            .open_hopper_menu(event.player, title, items, MenuReplace::CloseFirst)
            .ok()??;
        lock(&self.state)
            .windows
            .insert((event.player, window), inv_slot);
        Some(InteractionResult::Consume)
    }
}

/// A click on a canister moves it to the other side: out of its amulet slot into the inventory, or
/// from the inventory into the slot of its colour, as much as fits. Any other click does nothing,
/// so the amulet itself stays where it is while it is open.
fn amulet_clicked(host: &mut dyn ServerHost, event: &MenuClickedEvent, inv_slot: i32) {
    const PICKUP: i32 = 0;
    const QUICK_MOVE: i32 = 1;
    let Some(player) = host.player(event.uuid) else {
        return;
    };
    let Some(count) = amulet_contents(host, event.uuid, inv_slot).map(|shown| shown.len()) else {
        return;
    };
    let backing = usize::try_from(event.slot).ok().and_then(|slot| {
        host.menu(event.uuid, event.window)?
            .slot_backing(&*host, slot)
    });
    let from = match backing {
        Some(MenuSlotBacking::Native(slot)) if slot < count => {
            canister_place(event.uuid, inv_slot, slot)
        }
        Some(MenuSlotBacking::Player(slot)) => {
            let Some(slot) = u32::try_from(slot).ok().and_then(inv_number_to_place) else {
                return;
            };
            ItemPlace::PlayerSlot {
                player: event.uuid,
                slot,
            }
        }
        _ => return,
    };
    let Some(stack) = from
        .stack(host)
        .filter(|_| matches!(event.mode, PICKUP | QUICK_MOVE))
    else {
        return;
    };
    let resource = ItemResource::of(&stack);
    let _ = host.transaction(|host, tx| {
        let moved = if let ItemPlace::Nested { .. } = from {
            player.give_stack(host, stack.clone()).map_err(|_| ())?;
            stack.count()
        } else {
            let id = stack.item().id(&*host);
            let slot = (0..count).find(|&slot| slot_accepts(slot, &id)).ok_or(())?;
            let to = ItemPlace::Strict(Box::new(canister_place(event.uuid, inv_slot, slot)));
            to.insert(host, tx, &resource, stack.count())
        };
        // An abort takes the whole move back.
        if moved > 0 && from.extract(host, tx, &resource, moved) == moved {
            Ok(())
        } else {
            Err(())
        }
    });
    if let Some(items) = amulet_contents(host, event.uuid, inv_slot) {
        let _ = host.menu_set_items(event.uuid, event.window, items);
    }
}

/// Resolve a mod-place key to the journaled `Nested` item place in the amulet stack.
fn resolve_amulet_place(host: &dyn ServerHost, state: &Shared, key: u64) -> Option<ItemPlace> {
    let (uuid, inv_slot, container_slot) = lock(state).amulet_places.get(&key).copied()?;
    let _ = host
        .players()
        .server_players()
        .into_iter()
        .find(|player| player.uuid() == uuid)?;
    Some(canister_place(uuid, inv_slot, container_slot))
}

/// The amulet slot's backing place: a journaled slot inside the player's amulet stack.
struct AmuletPlaceProvider {
    state: Shared,
}

impl PlaceProvider for AmuletPlaceProvider {
    fn stack(&self, host: &mut dyn ServerHost, key: u64) -> Option<ItemStack> {
        resolve_amulet_place(&*host, &self.state, key)?.stack(host)
    }

    fn insert(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        key: u64,
        resource: &ItemResource,
        amount: u32,
    ) -> u32 {
        let Some(place) = resolve_amulet_place(&*host, &self.state, key) else {
            return 0;
        };
        place.insert(host, tx, resource, amount)
    }

    fn extract(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        key: u64,
        resource: &ItemResource,
        amount: u32,
    ) -> u32 {
        let Some(place) = resolve_amulet_place(&*host, &self.state, key) else {
            return 0;
        };
        place.extract(host, tx, resource, amount)
    }
}

/// One mod-owned survival-inventory slot of the worn amulet (`MenusRegistrar::inventory_slot`).
#[cfg(not(target_arch = "wasm32"))]
struct AmuletSlot {
    index: usize,
    state: Shared,
}

#[cfg(not(target_arch = "wasm32"))]
impl InventorySlot for AmuletSlot {
    fn place(&self, host: &mut dyn ServerHost, player: PlayerRef) -> Option<ModPlace> {
        let (inv_slot, amulet) = find_amulet(&*host, player)?;
        let id = amulet.item().id(&*host);
        if self.index >= amulet_slot_count(&id)? {
            return None;
        }
        let key = slot_key(player.uuid(), inv_slot, self.index);
        lock(&self.state)
            .amulet_places
            .insert(key, (player.uuid(), inv_slot, self.index));
        Some(ModPlace::new(AMULET_PROVIDER, key))
    }

    fn may_place(&self, host: &dyn Host, _player: PlayerRef, stack: &ItemStack) -> bool {
        slot_accepts(self.index, &stack.item().id(host))
    }
}

/// The world's `mob_drops` game rule (`/gamerule mob_drops`, on by default), by name because a
/// vanilla rule has no registered key a mod can hold.
const MOB_DROPS_RULE: &str = "minecraft:mob_drops";

/// Whether the world's `mob_drops` rule lets a death yield loot. The engine applies the rule by
/// clearing the mob's loot table, but it still dispatches `loot_drops` and spawns whatever the
/// hook adds, so a drop table of the port's own has to read the rule itself.
///
/// Only an explicit `false` refuses. `true` obviously allows; an unknown rule, a non-boolean
/// value and an unreadable level also allow, because the rule is on by default and the mod's own
/// `mob_drops` setting is what the player has explicitly configured.
fn mob_loot_allowed(rule: Result<Option<GameRuleValue>, LevelReadError>) -> bool {
    !matches!(rule, Ok(Some(GameRuleValue::Bool(false))))
}

/// Which `loot_drops` call this is. Upstream's table answers a mob's death and nothing else:
/// a player's use (shears, a brush) sets `used`; a block break names no mob; and a leashed mob's
/// lead drop names the mob without a death's damage source (`LootDrops::damage_source` is
/// "None for non-death drops").
///
/// The mob's own loot table is **not** a test: `LootDrops::table` is empty when the mob has
/// none, and the ender dragon's is empty — yet the dragon is one of upstream's four shipped
/// entries (`BaubleyHeartCanisters.java:75-78`), so an empty table must still roll the green
/// heart. The e2e's dragon leg is what caught this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DropCall {
    /// A mob died: the only call the heart table answers.
    MobDeath,
    /// A block break, a player's use, or a leashed mob's lead drop.
    NotADeath,
}

fn drop_call(mob: bool, used: bool, death: bool) -> DropCall {
    if mob && !used && death {
        DropCall::MobDeath
    } else {
        DropCall::NotADeath
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modifier_is_upstreams_id_and_operation() {
        let modifier = health_modifier(20.0).expect("bhc:extra_health is a valid identifier");
        assert_eq!(
            modifier.id,
            Identifier::parse("bhc:extra_health").expect("the id parses")
        );
        assert_eq!(modifier.operation, AttributeOperation::AddValue);
        assert_eq!(modifier.amount, 20.0);
    }

    #[test]
    fn only_monsters_are_hostile_to_the_drop_table() {
        assert_eq!(category_name(MobCategory::Monster), "monster");
        for category in [
            MobCategory::Creature,
            MobCategory::Ambient,
            MobCategory::WaterCreature,
        ] {
            assert_ne!(category_name(category), "monster", "{category:?}");
        }
    }

    #[test]
    fn a_mob_death_is_the_only_call_the_drop_table_answers() {
        assert_eq!(drop_call(true, false, true), DropCall::MobDeath);
        // A leashed mob's lead drop names the mob but is not a death.
        assert_eq!(drop_call(true, false, false), DropCall::NotADeath);
        // A player's use (shears, a brush) sets `used`.
        assert_eq!(drop_call(true, true, true), DropCall::NotADeath);
        // A block break names no mob.
        assert_eq!(drop_call(false, false, true), DropCall::NotADeath);
    }

    #[test]
    fn the_worlds_mob_drops_rule_refuses_the_table_only_when_it_is_off() {
        // `/gamerule mob_drops false` clears the mob's loot table, but the engine still
        // dispatches `loot_drops` and spawns whatever the hook adds, so the hook has to read
        // the rule: an explicit `false` is the one answer that refuses.
        assert!(!mob_loot_allowed(Ok(Some(GameRuleValue::Bool(false)))));
        assert!(mob_loot_allowed(Ok(Some(GameRuleValue::Bool(true)))));
        // Anything else keeps the mod's own `mob_drops` setting as the switch: the rule is on
        // by default, and a transient read failure must not stop every drop.
        assert!(mob_loot_allowed(Ok(None)));
        assert!(mob_loot_allowed(Ok(Some(GameRuleValue::Int(0)))));
        for error in [LevelReadError::Stale, LevelReadError::Unavailable] {
            assert!(mob_loot_allowed(Err(error)), "{error:?}");
        }
    }

    #[test]
    fn the_amulet_declares_upstreams_four_and_five_canister_slots() {
        assert_eq!(amulet_slot_count("bhc:heart_amulet"), Some(4));
        assert_eq!(amulet_slot_count("bhc:soul_heart_amulet"), Some(5));
        assert_eq!(amulet_slot_count("bhc:red_heart_canister"), None);
        assert_eq!(amulet_slot_count("minecraft:stick"), None);
    }

    #[test]
    fn each_amulet_slot_accepts_only_its_own_colour_canister() {
        let colours = [
            "bhc:red_heart_canister",
            "bhc:yellow_heart_canister",
            "bhc:green_heart_canister",
            "bhc:blue_heart_canister",
            "bhc:soul_heart_canister",
        ];
        for (index, colour) in colours.iter().enumerate() {
            assert!(slot_accepts(index, colour), "slot {index} accepts {colour}");
            for (other_index, other) in colours.iter().enumerate() {
                if index != other_index {
                    assert!(
                        !slot_accepts(index, other),
                        "slot {index} must refuse {other}"
                    );
                }
            }
            assert!(!slot_accepts(index, "minecraft:stick"));
        }
        assert!(!slot_accepts(5, "bhc:soul_heart_canister"));
    }

    #[test]
    fn an_amulet_place_key_is_stable_and_slot_scoped() {
        let a = slot_key(0x1234_5678_9ABC_DEF0_1111_2222_3333_4444, 7, 2);
        assert_eq!(a, slot_key(0x1234_5678_9ABC_DEF0_1111_2222_3333_4444, 7, 2));
        assert_ne!(a, slot_key(0x1234_5678_9ABC_DEF0_1111_2222_3333_4444, 8, 2));
        assert_ne!(a, slot_key(0x1234_5678_9ABC_DEF0_1111_2222_3333_4444, 7, 3));
        assert_ne!(a, slot_key(0x9999_5678_9ABC_DEF0_1111_2222_3333_4444, 7, 2));
    }

    #[test]
    fn inventory_numbers_map_to_player_place_numbers() {
        assert_eq!(inv_number_to_place(0), Some(0));
        assert_eq!(inv_number_to_place(35), Some(35));
        assert_eq!(inv_number_to_place(40), Some(-106));
        for slot in [36, 37, 38, 39, 41, 42, 43] {
            assert_eq!(inv_number_to_place(slot), None, "slot {slot}");
        }
    }
}
