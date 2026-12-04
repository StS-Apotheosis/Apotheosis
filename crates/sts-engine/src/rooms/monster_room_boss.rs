//! Java: com/megacrit/cardcrawl/rooms/MonsterRoomBoss.java — the constructor is
//! `Room::monster_room_boss`; `getCardRarity` (:30-33, always RARE) is the boss arm of
//! `abstract_room::get_card_rarity`.

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::monsters::monster_group;

/// `onPlayerEntry()` (:17-30): the group is always built (`getBoss()`, no `monsters == null`
/// check), `bossList.remove(0)`, then `init()` and the combat-start window.
pub fn on_player_entry(g: &mut Game) {
    abstract_dungeon::get_boss(g);
    // logger, metricData.path_taken.add("BOSS"), music.silenceBGM(): logging, metrics, audio
    crate::world::mark(g, crate::world::WorldRead::BossList); // not Java: crate::world
    let head = g.boss_list.remove(0);
    g.det.boss.note_removed(head); // not Java: the determinizer's record (`crate::determinize`)
    // monsters != null: getEncounter always returns a group
    monster_group::init(g);
    g.room.combat_start_pending = true;
}
