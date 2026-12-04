//! Java: com/megacrit/cardcrawl/rooms/MonsterRoom.java

use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::monsters::monster_group;

/// `dropReward()` (:24-31): a relic only under the Vintage daily mod (off), for a plain monster
/// room. Nothing otherwise; `MonsterRoomBoss` inherits it. Its private `returnRandomRelicTier`
/// (:33-40, 50/35/15) runs only there.
pub fn drop_reward(_g: &mut Game) {
    // ModHelper.isModEnabled("Vintage"): off
}

/// `onPlayerEntry()` (:42-51): the monster group is created and initialised (`init()` rolls
/// each monster's first move), and `waitTimer = 0.1F` opens the combat-start window, which is
/// the `combat_start_pending` gate here (R-GATE).
pub fn on_player_entry(g: &mut Game) {
    // playBGM: audio
    // monsters == null in a fresh room: getMonsterForRoomCreation() + init()
    abstract_dungeon::get_monster_for_room_creation(g);
    monster_group::init(g);
    g.room.combat_start_pending = true;
}
