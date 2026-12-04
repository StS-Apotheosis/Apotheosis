//! Java: com/megacrit/cardcrawl/actions/watcher/LessonLearnedAction.java   [CALLS(multi)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType, MasterCard};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::abstract_card::{self, CardAt};
use crate::cards::damage_info::DamageInfo;
use crate::characters::abstract_player;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::generated::ui_consts::ACTION_DUR_MED;
use crate::monsters::{self, monster_group};
use crate::{rng, site};

/// `LessonLearnedAction` (a leaf action: `Action::LessonLearned`).
#[derive(Clone, Debug, PartialEq)]
pub struct LessonLearnedAction {
    pub base: ActionBase,
    /// `DamageInfo info` (:17).
    pub info: DamageInfo,
    /// `AbstractCard theCard` (:18). A card of `player.masterDeck` (:35, :42): held by its
    /// `uid` (`MasterCard`, canonical type `card`).
    pub the_card: MasterCard,
}

impl LessonLearnedAction {
    /// `new LessonLearnedAction(target, info)` (:20-25).
    pub fn new(target: Option<Creature>, info: DamageInfo) -> Self {
        let mut base = ActionBase::default();
        base.set_values_info(target, &info); // :22
        base.action_type = Some(ActionType::Damage); // :23
        base.duration = ACTION_DUR_MED; // :24
        LessonLearnedAction {
            base,
            info,
            the_card: MasterCard(None),
        }
    }
}

impl LeafActionClass for LessonLearnedAction {
    /// Ported in full (the patch of wave unit W-t29-31, landed by S10b's leaf unit).
    const PORTED: bool = true;
}

impl ActionClass for LessonLearnedAction {
    const CLASS: &'static str = "actions.watcher.LessonLearnedAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 29 instances.
    const CALLS: Calls = Calls::Multi;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("info", FieldType::DamageInfo),
        FieldDecl::new("theCard", FieldType::Card),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:28-59). No `shouldCancelAction`: the hit lands whatever the target's
    /// state. A kill (`isDying` or `currentHealth <= 0`, not half dead, not a Minion) upgrades
    /// one master-deck card that `canUpgrade()`, picked on `miscRng`; the cards in the combat's
    /// piles are other objects and do not change.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_MED
            && let Some(t) = self.base.target
        {
            // :30 FlashAtkImgEffect: cosmetic
            // :31 `target.damage(info)` may write the info object: it is ours.
            match t {
                Creature::Player => abstract_player::damage(g, &mut self.info),
                Creature::Monster(m) => monsters::damage(g, m, &mut self.info),
            }
            let m = t
                .monster()
                .expect("LessonLearnedAction casts its target to AbstractMonster");
            let k = &g.mons.get(m).c;
            // :32
            if (k.is_dying || k.hp <= 0) && !k.half_dead && !has_power(g, t, PowerId::Minion) {
                // :33-39 `possibleCards`: the master deck's cards that can upgrade, in deck
                // order (counted, then indexed: no list is built).
                let n = g
                    .player
                    .master_deck
                    .iter()
                    .filter(|c| abstract_card::can_upgrade(c))
                    .count();
                // :41
                if n > 0 {
                    // :42
                    let r = rng!(
                        g,
                        MiscRng.random_range(0, n as i32 - 1),
                        site!("LessonLearnedAction#update")
                    );
                    let i = g
                        .player
                        .master_deck
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| abstract_card::can_upgrade(c))
                        .nth(r as usize)
                        .map(|(i, _)| i)
                        .expect("the draw is below the count");
                    self.the_card = MasterCard(Some(g.player.master_deck[i].uid));
                    abstract_card::upgrade_in(g, CardAt::Master(i)); // :43
                    // :44 bottledCardUpgradeCheck: the bottled relics' descriptions
                    // (J:characters/AbstractPlayer.java:2484-2496), text.
                }
            }
            // :48-50
            if monster_group::are_monsters_basically_dead(g) {
                game_action_manager::clear_post_combat_actions(g);
            }
        }
        self.base.tick_duration(); // :53
        // :54-58
        if self.base.is_done && self.the_card.0.is_some() {
            // UpgradeShineEffect, ShowCardBrieflyEffect: cosmetic
            // :57 WaitAction(ACTION_DUR_MED): its queue slot.
            game_action_manager::add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.damage_info(&self.info),
            cx.master_card_opt(self.the_card.0),
        ]
    }

    /// The card objects the action holds, in `FIELDS` order: none of the arena (`theCard` is
    /// a master-deck card, which the traversal's step 1 reaches).
    fn visit_cards(&self, _g: &Game, _v: &mut dyn FnMut(CardRef)) {}
}
