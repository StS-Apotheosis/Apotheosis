//! Java: com/megacrit/cardcrawl/actions/unique/RitualDaggerAction.java   [CALLS(first)]
//!
//! Ritual Dagger's hit: a kill (`isDying` or `currentHealth <= 0`, not half dead, not a Minion)
//! grows `misc` by `increaseAmount` on every card with the dagger's uuid: the master deck's (then
//! `applyPowers`, `baseDamage = misc`, `isDamageModified = false`) and every combat copy
//! `GetAllInBattleInstances` finds (`applyPowers`, `baseDamage = misc`). Java int arithmetic
//! (javap: `iadd`, wraps).
//!
//! `UUID uuid` is the card's uuid (`Card::uuid`), declared with the `uuid` canonical type
//! (canonical_state.md §13): the dump writes the uuid class of the cards holding it, as Java's
//! unseeded `UUID.randomUUID()` values cannot be compared.

use crate::actions::game_action_manager;
use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card;
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::helpers::get_all_in_battle_instances;
use crate::monsters::{self, monster_group};

/// The literal duration (`0.1F`, :22, :28).
const DURATION: f32 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct RitualDaggerAction {
    pub base: ActionBase,
    pub increase_amount: i32,
    pub info: DamageInfo,
    /// `UUID uuid`: the card's `Card::uuid`.
    pub uuid: u32,
}

impl RitualDaggerAction {
    /// `new RitualDaggerAction(target, info, incAmount, targetUUID)` (:17-24): `setValues(target,
    /// info)`, DAMAGE, duration 0.1F.
    pub fn new(target: Option<Creature>, info: DamageInfo, inc_amount: i32, uuid: u32) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info);
        base.action_type = Some(ActionType::Damage);
        base.duration = DURATION;
        RitualDaggerAction {
            base,
            increase_amount: inc_amount,
            info,
            uuid,
        }
    }
}

impl ActionClass for RitualDaggerAction {
    const CLASS: &'static str = "actions.unique.RitualDaggerAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("increaseAmount", FieldType::Int),
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("uuid", FieldType::Uuid),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:26-54). No `shouldCancelAction`: the hit lands whatever the target's state,
    /// as FeedAction's.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION
            && let Some(t) = self.base.target
        {
            // FlashAtkImgEffect: cosmetic
            // `target.damage(info)` may write the info object (IntangiblePlayer): it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let k = g.core(t);
            if (k.is_dying || k.hp <= 0) && !k.half_dead && !has_power(g, t, PowerId::Minion) {
                let inc = self.increase_amount;
                // :32-39, an enhanced-for over the master deck (its body changes no list).
                for i in 0..g.player.master_deck.len() {
                    if g.player.master_deck[i].uuid == self.uuid {
                        let c = &mut g.player.master_deck[i];
                        c.misc = c.misc.wrapping_add(inc);
                        abstract_card::apply_powers_master_deck(g, i);
                        let c = &mut g.player.master_deck[i];
                        c.base_damage = c.misc;
                        c.is_damage_modified = false;
                    }
                }
                // :41-45, over the set (the reusable scratch list: no allocation).
                let mut cards = std::mem::take(&mut g.scratch.cards);
                get_all_in_battle_instances::get(g, self.uuid, &mut cards);
                for &c in &cards {
                    g.cards[c].misc = g.cards[c].misc.wrapping_add(inc);
                    abstract_card::apply_powers(g, c);
                    g.cards[c].base_damage = g.cards[c].misc;
                }
                cards.clear();
                g.scratch.cards = cards;
            }
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Int(self.increase_amount as i64),
            cx.damage_info(&self.info),
            cx.uuid(self.uuid),
        ]
    }
}
