//! Java: com/megacrit/cardcrawl/helpers/EventHelper.java — the `?` room's roll (`roll(eventRng)`,
//! :90-196) and its chances (`resetProbabilities`, :198-204; `game::EventChances`). `getEvent`
//! and the event table are track D's.

use crate::characters::abstract_player::{get_relic, has_relic};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::rooms::RoomClass;
use crate::site;

/// `EventHelper.RoomResult` (:225-231).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomResult {
    Event,
    Elite,
    Treasure,
    Shop,
    Monster,
}

/// `roll(eventRng)` (:90-196) on the stream `eventRng` names (the caller makes it the
/// duplicate, `nextRoomTransition` :1886-1890): one `random()` float; Tiny Chest's counter
/// (every 4th roll forces TREASURE); the 100-slot table (ELITE only under the "DeadlyEvents" mod,
/// so never: `eliteSize = 0`; MONSTER, SHOP (0 from a shop room), TREASURE in that order after
/// `fillIndex` 0, the rest EVENT; `(int)(CHANCE * 100.0F)` sizes, javap: `fmul 100.0f`, `f2i`);
/// Juzu Bracelet turns MONSTER into EVENT; then the chances move (`+= 0.1F`/`0.03F`/`0.02F` floats).
/// The Endless "MimicInfestation" blight branch is off. `saveFilePreviousChances` is the save's.
pub fn roll(g: &mut Game, stream: crate::rng::Stream, label: &'static str) -> RoomResult {
    let roll = crate::draw::random_f_as(g, stream, label, site!("EventHelper#roll"));
    let mut force_chest = false;
    if has_relic(g, RelicId::TinyChest) {
        let i = get_relic(g, RelicId::TinyChest).expect("hasRelic");
        g.player.relics[i].counter += 1;
        if g.player.relics[i].counter == 4 {
            g.player.relics[i].counter = 0;
            // flash: display
            force_chest = true;
        }
    }
    // logger: the chances
    let possible = result_table(&g.event_chances, g.room.class == RoomClass::ShopRoom);
    let mut choice = possible[(roll * 100.0) as usize];
    if force_chest {
        choice = RoomResult::Treasure;
    }
    let ch = &mut g.event_chances;
    if choice == RoomResult::Elite {
        ch.elite = 0.0;
        // DeadlyEvents: 0.1F
    } else {
        ch.elite += 0.1;
    }
    if choice == RoomResult::Monster {
        if has_relic(g, RelicId::JuzuBracelet) {
            // flash: display
            choice = RoomResult::Event;
        }
        g.event_chances.monster = 0.1;
    } else {
        g.event_chances.monster += 0.1;
    }
    let ch = &mut g.event_chances;
    if choice == RoomResult::Shop {
        ch.shop = 0.03;
    } else {
        ch.shop += 0.03;
    }
    // Settings.isEndless && hasBlight("MimicInfestation"): off.
    if choice == RoomResult::Treasure {
        ch.treasure = 0.02;
    } else {
        ch.treasure += 0.02;
        // DeadlyEvents: += 0.02F
    }
    choice
}

/// `roll`'s 100-slot table (:119-141) for chances `ch`, rolled from a shop room when `in_shop`
/// (`shopSize = 0`, :121-124): `(int)(CHANCE * 100.0F)` slots of MONSTER, then SHOP, then
/// TREASURE from `fillIndex` 0, the rest EVENT (ELITE only under "DeadlyEvents": `eliteSize` 0).
/// The slot `(int)(roll * 100.0F)` is the result before Tiny Chest and Juzu Bracelet. A pure
/// function of public state: [`crate::next_rooms`] reads the `?` roll's distribution from it.
pub fn result_table(ch: &crate::game::EventChances, in_shop: bool) -> [RoomResult; 100] {
    // `eliteSize` is set only under the "DeadlyEvents" mod (and zeroed below floor 6).
    let monster_size = (ch.monster * 100.0) as i32;
    let shop_size = if in_shop { 0 } else { (ch.shop * 100.0) as i32 };
    let treasure_size = (ch.treasure * 100.0) as i32;
    let mut fill_index: i32 = 0;
    let mut possible = [RoomResult::Event; 100];
    // Arrays.fill(possibleResults, min(99, from), min(100, from + size), result): a half-open
    // range clamped to the array (`from > to` throws in Java; sizes are small enough never to).
    let mut fill = |from: i32, size: i32, r: RoomResult| {
        let lo = from.min(99);
        let hi = (from + size).min(100);
        for slot in &mut possible[lo as usize..hi as usize] {
            *slot = r;
        }
    };
    // DeadlyEvents: two ELITE fills of `eliteSize` 0.
    fill(fill_index, monster_size, RoomResult::Monster);
    fill_index += monster_size;
    fill(fill_index, shop_size, RoomResult::Shop);
    fill_index += shop_size;
    fill(fill_index, treasure_size, RoomResult::Treasure);
    possible
}
