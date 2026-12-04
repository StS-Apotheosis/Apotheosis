//! Java: com/megacrit/cardcrawl/rooms/MonsterRoomElite.java — the constructor is
//! `Room::monster_room_elite`; `applyEmeraldEliteBuff` (the burning elite, behind the final act),
//! `onPlayerEntry`, `dropReward` (the elite relic and the emerald key), the private
//! `addEmeraldKey`, `returnRandomRelicTier` and `getCardRarity`.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::increase_max_hp_action::IncreaseMaxHpAction;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::{CardRarity, RelicTier};
use crate::generated::ids::{PowerId, RelicId};
use crate::monsters::monster_group;
use crate::rewards::reward_item::RewardItem;
use crate::rooms::abstract_room;
use crate::{cov, rng, site};

/// `applyEmeraldEliteBuff()` (:28-56), the room's override of the base's empty body, which
/// `preBattlePrep` calls after the monsters' `usePreBattleAction` when the final act is available
/// and the current node holds the emerald key (J:characters/AbstractPlayer.java:1838-1840):
/// `mapRng.random(0, 3)` picks one buff for every monster of the group, each queued at the
/// bottom, in group order: 0 Strength `actNum + 1`; 1 `IncreaseMaxHpAction(m, 0.25F, true)`;
/// 2 Metallicize `actNum * 2 + 2`; 3 RegenerateMonster `1 + actNum * 2` (each power built at the
/// queueing, as Java's `new` inside the loop).
pub fn apply_emerald_elite_buff(g: &mut Game) {
    // :30 `Settings.isFinalActAvailable && AbstractDungeon.getCurrMapNode().hasEmeraldKey`.
    if !(g.final_act.available && crate::map::curr_node_has_emerald_key(g)) {
        return;
    }
    cov!(g, crate::coverage::Cov::EmeraldEliteBuffed);
    let roll = rng!(
        g,
        MapRng.random_range(0, 3),
        site!("MonsterRoomElite#applyEmeraldEliteBuff")
    );
    let act = g.act_num;
    // `new StrengthPower(m, n)` and the others: each class's constructor, which core code takes
    // from the class (`PowerClass::ctor`).
    let ctor = |id| crate::powers::ctor(id).expect("the buff's power classes offer it");
    let mut mi = 0;
    while let Some(m) = g.mons.ref_at(mi) {
        mi += 1;
        let me = Creature::Monster(m);
        let a = match roll {
            0 => {
                let n = act.wrapping_add(1);
                let p = ctor(PowerId::Strength).call(me, n);
                Action::ApplyPower(ApplyPowerAction::new(g, Some(me), Some(me), p, n))
            }
            1 => Action::IncreaseMaxHp(IncreaseMaxHpAction::new(m, 0.25, true)),
            2 => {
                let n = act.wrapping_mul(2).wrapping_add(2);
                let p = ctor(PowerId::Metallicize).call(me, n);
                Action::ApplyPower(ApplyPowerAction::new(g, Some(me), Some(me), p, n))
            }
            3 => {
                let n = 1i32.wrapping_add(act.wrapping_mul(2));
                let p = ctor(PowerId::Regenerate).call(me, n);
                Action::ApplyPower(ApplyPowerAction::new(g, Some(me), Some(me), p, n))
            }
            _ => unreachable!("mapRng.random(0, 3)"),
        };
        add_to_bottom(g, a);
    }
}

/// `onPlayerEntry()` (:57-66): as `MonsterRoom`'s, from the elite list
/// (`getEliteMonsterForRoomCreation`).
pub fn on_player_entry(g: &mut Game) {
    // playBGM: audio
    // monsters == null in a fresh room: getEliteMonsterForRoomCreation() + init()
    abstract_dungeon::get_elite_monster_for_room_creation(g);
    monster_group::init(g);
    g.room.combat_start_pending = true;
}

/// `dropReward()` (:70-80): a relic of the tier `returnRandomRelicTier` rolls (the Endless
/// MimicInfestation blight is off), a second non-campfire one with Black Star, then
/// `addEmeraldKey()`.
pub fn drop_reward(g: &mut Game) {
    let tier = return_random_relic_tier(g);
    abstract_room::add_relic_to_rewards(g, tier);
    if abstract_player::has_relic(g, RelicId::BlackStar) {
        let tier = return_random_relic_tier(g);
        abstract_room::add_noncamp_relic_to_rewards(g, tier);
    }
    add_emerald_key(g);
}

/// `addEmeraldKey()` (:84-88): with the final act available, the emerald key not held, a reward
/// already in the room and the current node holding the key, an EMERALD_KEY item after the
/// others (`new RewardItem(rewards.get(last), EMERALD_KEY)`: its constructor ignores the item it
/// is given, J:rewards/RewardItem.java:78-82, so the key links to nothing).
fn add_emerald_key(g: &mut Game) {
    if g.final_act.available
        && !g.final_act.emerald
        && !g.room.rewards.is_empty()
        && crate::map::curr_node_has_emerald_key(g)
    {
        g.room.rewards.push(RewardItem::emerald_key());
    }
}

/// The private `returnRandomRelicTier()` (:90-100): `relicRng.random(0, 99)`, below 50 COMMON,
/// above 82 RARE, else UNCOMMON (50/33/17; the Elite Swarm mod's +10 is off).
fn return_random_relic_tier(g: &mut Game) -> RelicTier {
    let roll = rng!(
        g,
        RelicRng.random_range(0, 99),
        site!("MonsterRoomElite#returnRandomRelicTier")
    );
    if roll < 50 {
        RelicTier::Common
    } else if roll > 82 {
        RelicTier::Rare
    } else {
        RelicTier::Uncommon
    }
}

/// `getCardRarity(roll)` (:102-105): RARE under the Elite Swarm mod (off), else the base body with
/// this room's 10/40 base chances.
pub fn get_card_rarity(g: &mut Game, roll: i32) -> CardRarity {
    abstract_room::get_card_rarity_base(g, roll, true)
}
