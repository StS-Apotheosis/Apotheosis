//! Java: com/megacrit/cardcrawl/actions/watcher/ForeignInfluenceAction.java   [CALLS(suspend)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::abstract_card::{self, CardAt};
use crate::game::Game;
use crate::generated::enums::{CardRarity, CardType};
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::helpers::card_library;
use crate::screens::card_reward_screen;
use crate::vfx::card_manip::{
    show_card_and_add_to_discard_effect, show_card_and_add_to_hand_effect,
};
use crate::vfx::{self};
use crate::{rng, site};

/// `ForeignInfluenceAction` (a leaf action: `Action::ForeignInfluence`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForeignInfluenceAction {
    pub base: ActionBase,
    /// `boolean retrieveCard` (:14).
    pub retrieve_card: bool,
    /// `boolean upgraded` (:15).
    pub upgraded: bool,
}

impl ForeignInfluenceAction {
    /// `new ForeignInfluenceAction(upgraded)` (:17-21).
    pub fn new(upgraded: bool) -> Self {
        ForeignInfluenceAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            // the field's initialiser (:14)
            retrieve_card: false,
            upgraded,
        }
    }
}

/// `generateCardChoices()` (:53-83): three attacks of any colour, distinct by `cardID`, in draw
/// order, each `tmp.makeCopy()` of the library's instance (a card no pile holds). Per pass of
/// the loop: the rarity roll `cardRandomRng.random(99)` (:58), then
/// `CardLibrary.getAnyColorCard(ATTACK, rarity)` (:68), which moves `cardRandomRng` once more
/// (its shuffle) and `cardRng` once (its pick): **a duplicate costs the three reads and is
/// drawn again** (:70-79).
///
/// `None` when the episode stopped here (`content_missing`): a pick whose class is not ported
/// (`abstract_card::content_gate`, before anything of the class runs: the pick comes from the
/// card library, not from the in-combat pools' choke point, and the chosen card enters the hand
/// through the effects directly; `docs/PORTING.md` step 7). `getAnyColorCard` returns a card
/// for an ATTACK of each of the three rarities (the library holds attacks of each: Java would
/// throw on `tmp.cardID` otherwise).
fn generate_card_choices(g: &mut Game) -> Option<[CardRef; 3]> {
    let mut derp: [Option<CardRef>; 3] = [None; 3];
    let mut n = 0;
    while n != 3 {
        let mut dupe = false;
        let roll = rng!(
            g,
            CardRandomRng.random(99),
            site!("ForeignInfluenceAction#generateCardChoices")
        );
        let card_rarity = if roll < 55 {
            CardRarity::Common
        } else if roll < 85 {
            CardRarity::Uncommon
        } else {
            CardRarity::Rare
        };
        let Some(tmp) = card_library::get_any_color_card(g, CardType::Attack, card_rarity) else {
            // Java: a NullPointerException at :71 or :78. The library is static and holds
            // attacks of each rarity, so this is not reached.
            crate::content_missing(g, "ForeignInfluenceAction: getAnyColorCard returned null");
            return None;
        };
        // Not Java (the content gate, module docs of the function).
        if !abstract_card::content_gate(g, tmp) {
            return None;
        }
        for c in derp[..n].iter().flatten() {
            if g.cards[*c].id == tmp {
                dupe = true;
                break;
            }
        }
        if !dupe {
            // :78 derp.add(tmp.makeCopy())
            let c = card_library::get_card_make_copy_in(g, tmp);
            derp[n] = Some(g.cards.push(c));
            n += 1;
        }
    }
    Some(derp.map(|c| c.expect("three cards drawn")))
}

impl LeafActionClass for ForeignInfluenceAction {
    /// Everything it creates is ported: the any-colour pick and the reward screen's discovery
    /// mode are core, and every attack the pick can return is a ported class (each pick passes
    /// the content gate all the same).
    const PORTED: bool = true;
}

impl ActionClass for ForeignInfluenceAction {
    const CLASS: &'static str = "actions.watcher.ForeignInfluenceAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 48 instances.
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("retrieveCard", FieldType::Bool),
        FieldDecl::new("upgraded", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:24-51). **The choices are generated once**, in the first call's branch
    /// (:25-27; DiscoveryAction generates on every call), so the number of calls the tick gives
    /// the action moves no stream.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_FAST {
            // :26 customCombatOpen(generateCardChoices(), CardRewardScreen.TEXT[1], true): the
            // header is text; skippable.
            let Some(choices) = generate_card_choices(g) else {
                return;
            };
            card_reward_screen::custom_combat_open(g, &choices, true);
            self.base.tick_duration();
        } else {
            if !self.retrieve_card {
                if let Some(d) = g.ui.card_reward.discovery_card {
                    // :31-34
                    let mut dis_card =
                        abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(d));
                    if self.upgraded {
                        abstract_card::set_cost_for_turn(&mut dis_card, 0);
                    }
                    // :36 disCard.current_x: display
                    let c = g.cards.push(dis_card);
                    if g.player.hand.len() < 10 {
                        // :38 the three-argument ShowCardAndAddToHandEffect (CTOR: into the
                        // hand now; the coordinates are display)
                        show_card_and_add_to_hand_effect::new(g, c);
                    } else {
                        // :40 the three-argument ShowCardAndAddToDiscardEffect (DEFERRED:
                        // `disCard` into the discard pile now, the effect holds a copy)
                        let e = show_card_and_add_to_discard_effect::new_copy(g, c);
                        vfx::add_to_effect_list(g, e);
                    }
                    // :43
                    g.ui.card_reward.discovery_card = None;
                }
                // :46
                self.retrieve_card = true;
            }
            // :49
            self.base.tick_duration();
        }
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![Value::Bool(self.retrieve_card), Value::Bool(self.upgraded)]
    }
}
