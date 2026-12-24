//! Vanilla 26.3 data-driven trades: `AbstractVillager.addOffersFromTradeSet` and
//! `VillagerTrade.getOffer`, read from the `trade_set` / `villager_trade` registries.

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{AdditionalTradeCostImpl, StoredEnchantmentsImpl};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::Taggable;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::java::client::play::MerchantOffer;
use serde_json::Value;

use crate::data::datapack::trade_loader::{ResolvedTradeSet, TradeRegistry};
use crate::entity::EntityBase;
use crate::world::World;
use crate::world::loot::{LootContextParameters, LootRng, LootSession, with_session};

static VANILLA_TRADES: LazyLock<TradeRegistry> = LazyLock::new(TradeRegistry::vanilla);

fn trade_set(world: &World, key: &str) -> Option<ResolvedTradeSet> {
    world.server.upgrade().map_or_else(
        || VANILLA_TRADES.resolve_trade_set(key),
        |server| server.datapack_manager.get_trade_set(key),
    )
}

fn item(id: &str) -> Option<&'static Item> {
    Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id))
}

/// `ItemStackTemplate.create()` / an `ItemCost` stack: `id`, `count` and `components`.
fn stack_of(
    session: &mut LootSession<'_, '_>,
    item: &'static Item,
    count: i32,
    template: &Value,
) -> ItemStack {
    let stack = ItemStack::new(count.clamp(0, i32::from(u8::MAX)) as u8, item);
    match template.get("components") {
        Some(components) => session.modify(
            stack,
            &serde_json::json!({ "function": "minecraft:set_components", "components": components }),
        ),
        None => stack,
    }
}

/// Vanilla `TradeCost.toItemCost(context, extra)`: the count, plus `extra`, clamped to the
/// item's default max stack size; `None` below one (the trade is dropped).
fn item_cost(session: &mut LootSession<'_, '_>, cost: &Value, extra: i32) -> Option<ItemStack> {
    let item = item(cost.get("id")?.as_str()?)?;
    let count = match cost.get("count") {
        Some(count) => session.int(count)?,
        None => 1,
    };
    let max = i32::from(ItemStack::new(1, item).get_max_stack_size());
    let count = count.saturating_add(extra).clamp(0, max);
    if count < 1 {
        return None;
    }
    Some(stack_of(session, item, count, cost))
}

/// Whether an enchantment of `stack`'s `stored_enchantments` is in the holder set `set`.
fn has_stored_enchantment_in(stack: &ItemStack, set: &Value) -> bool {
    let Some(stored) = stack.get_data_component::<StoredEnchantmentsImpl>() else {
        return false;
    };
    let names: Vec<&str> = match set {
        Value::String(name) => vec![name.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    stored.enchantment.iter().any(|(enchantment, _)| {
        names.iter().any(|name| {
            name.strip_prefix('#').map_or_else(
                || enchantment.registry_key() == name.strip_prefix("minecraft:").unwrap_or(name),
                |tag| enchantment.is_tagged_with(tag) == Some(true),
            )
        })
    })
}

/// Vanilla `VillagerTrade.getOffer`.
pub fn get_offer(session: &mut LootSession<'_, '_>, trade: &Value) -> Option<MerchantOffer> {
    if let Some(predicate) = trade.get("merchant_predicate")
        && !session.test(predicate)
    {
        return None;
    }
    let gives = trade.get("gives")?;
    let count = match gives.get("count") {
        Some(count) => i32::try_from(count.as_i64()?).ok()?,
        None => 1,
    };
    let mut output = stack_of(session, item(gives.get("id")?.as_str()?)?, count, gives);
    if let Some(modifier) = trade.get("given_item_modifier") {
        output = session.modify(output, modifier);
        if output.is_empty() {
            return None;
        }
    }
    // `ItemStack.remove(ADDITIONAL_TRADE_COST)`.
    let mut extra = output
        .get_data_component::<AdditionalTradeCostImpl>()
        .map_or(0, |cost| cost.cost);
    output
        .patch
        .retain(|(component, _)| *component != DataComponent::AdditionalTradeCost);
    if let Some(set) = trade.get("double_trade_price_enchantments")
        && has_stored_enchantment_in(&output, set)
    {
        extra = extra.saturating_mul(2);
    }
    let cost_a = item_cost(session, trade.get("wants")?, extra)?;
    let cost_b = match trade.get("additional_wants") {
        Some(wants) => Some(item_cost(session, wants, 0)?),
        None => None,
    };
    let max_uses = match trade.get("max_uses") {
        Some(value) => session.int(value)?,
        None => 4,
    }
    .max(1);
    let xp = match trade.get("xp") {
        Some(value) => session.int(value)?,
        None => 1,
    }
    .max(0);
    let price_multiplier = match trade.get("reputation_discount") {
        Some(value) => session.float(value)?,
        None => 0.0,
    };
    Some(MerchantOffer {
        base_cost_a: ItemStackSerializer(Cow::Owned(cost_a)),
        output: ItemStackSerializer(Cow::Owned(output)),
        cost_b: cost_b.map(|stack| ItemStackSerializer(Cow::Owned(stack))),
        reward_exp: true,
        uses: 0,
        max_uses,
        xp,
        special_price: 0,
        price_multiplier,
        demand: 0,
    })
}

/// `TradeSet.calculateNumberOfTrades` offers, trades picked at random, without repeats unless allowed; a trade
/// whose `getOffer` is null does not count.
fn roll(session: &mut LootSession<'_, '_>, set: &ResolvedTradeSet) -> Vec<MerchantOffer> {
    let amount = session.int(&set.amount).unwrap_or(0);
    let mut remaining: Vec<&Value> = set.trades.iter().collect();
    let mut rolled = Vec::new();
    while (rolled.len() as i32) < amount && !remaining.is_empty() {
        let index = session.next_int(remaining.len() as i32) as usize;
        let offer = get_offer(session, remaining[index]);
        // Vanilla `addOffersFromItemListings` only drops the trades that give nothing.
        if !set.allow_duplicates || offer.is_none() {
            remaining.remove(index);
        }
        rolled.extend(offer);
    }
    rolled
}

/// Vanilla `AbstractVillager.addOffersFromTradeSet` for the trade set `key`.
///
/// `amount` offers, trades picked at random without repeats, from a loot context at the merchant (its
/// `random_sequence`, `this` = the merchant, additional costs allowed).
///
/// Bukkit `VillagerAcquireTradeEvent` runs on each new offer (`existing` offers come first); a
/// cancelled one is dropped but still used its slot.
pub fn add_offers_from_trade_set(
    world: &Arc<World>,
    merchant: &dyn EntityBase,
    key: &str,
    offers: &mut Vec<MerchantOffer>,
) {
    let Some(set) = trade_set(world, key) else {
        return;
    };
    let params = LootContextParameters {
        world: Some(world),
        this_entity: Some(merchant),
        position: Some(merchant.get_entity().pos.load()),
        additional_cost_allowed: true,
        ..Default::default()
    };
    let rolled = LootRng::new(set.random_sequence.as_deref(), 0, Some(world))
        .with(|rng| with_session(rng, &params, |session| roll(session, &set)));
    for offer in rolled {
        let mut event =
            crate::plugin::api::events::entity::villager_acquire_trade::VillagerAcquireTradeEvent {
                entity_id: merchant.get_entity().entity_id,
                recipe_index: offers.len() as i32,
                cancelled: false,
            };
        if !world.fire_plugin_event(&mut event) {
            offers.push(offer);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use pumpkin_util::random::RandomGenerator;
    use pumpkin_util::random::legacy_rand::LegacyRand;

    fn session_roll<T>(seed: u64, f: impl FnOnce(&mut LootSession<'_, '_>) -> T) -> T {
        let params = LootContextParameters {
            additional_cost_allowed: true,
            ..Default::default()
        };
        let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(seed));
        with_session(&mut rng, &params, f)
    }

    fn trade(id: &str) -> Value {
        VANILLA_TRADES.trade(id).unwrap().clone()
    }

    #[test]
    fn wandering_trader_rolls_two_two_and_five_offers() {
        for seed in 0..16 {
            let count: usize = ["buying", "uncommon", "common"]
                .iter()
                .map(|set| {
                    let set = VANILLA_TRADES
                        .resolve_trade_set(&format!("minecraft:wandering_trader/{set}"))
                        .unwrap();
                    session_roll(seed, |session| roll(session, &set)).len()
                })
                .sum();
            assert_eq!(count, 9);
        }
    }

    #[test]
    fn simple_offer_reads_costs_and_defaults() {
        let offer = session_roll(1, |session| {
            get_offer(session, &trade("minecraft:armorer/1/emerald_iron_boots"))
        })
        .unwrap();
        assert_eq!(offer.base_cost_a.0.item, &Item::EMERALD);
        assert_eq!(offer.base_cost_a.0.item_count, 4);
        assert_eq!(offer.output.0.item, &Item::IRON_BOOTS);
        assert_eq!(offer.max_uses, 12);
        assert_eq!(offer.xp, 1);
        assert!((offer.price_multiplier - 0.2).abs() < 1e-6);
    }

    #[test]
    fn enchanted_book_costs_its_additional_trade_cost() {
        for seed in 0..32 {
            let offer = session_roll(seed, |session| {
                get_offer(
                    session,
                    &trade("minecraft:librarian/1/emerald_and_book_enchanted_book"),
                )
            })
            .unwrap();
            assert_eq!(offer.output.0.item, &Item::ENCHANTED_BOOK);
            assert!(
                offer
                    .output
                    .0
                    .get_data_component::<AdditionalTradeCostImpl>()
                    .is_none()
            );
            assert!(offer.base_cost_a.0.item_count >= 1);
            assert_eq!(offer.cost_b.unwrap().0.item, &Item::BOOK);
        }
    }

    #[test]
    fn water_bottle_cost_carries_its_components() {
        let offer = session_roll(1, |session| {
            get_offer(
                session,
                &trade("minecraft:wandering_trader/water_bottle_emerald"),
            )
        })
        .unwrap();
        assert!(
            offer
                .base_cost_a
                .0
                .get_data_component::<pumpkin_data::data_component_impl::PotionContentsImpl>()
                .is_some()
        );
    }

    #[test]
    fn map_trade_without_a_world_is_dropped() {
        // No merchant: the variant predicate fails. No world: no map, `filtered` discards.
        let explorer = trade("minecraft:cartographer/2/emerald_and_compass_explorer_jungle_map");
        assert!(session_roll(1, |session| get_offer(session, &explorer)).is_none());
    }

    #[test]
    fn dyed_armor_gets_a_colour() {
        let offer = session_roll(3, |session| {
            get_offer(
                session,
                &trade("minecraft:leatherworker/1/emerald_dyed_leather_chestplate"),
            )
        })
        .unwrap();
        assert!(
            offer
                .output
                .0
                .get_data_component::<pumpkin_data::data_component_impl::DyedColorImpl>()
                .is_some()
        );
    }
}
