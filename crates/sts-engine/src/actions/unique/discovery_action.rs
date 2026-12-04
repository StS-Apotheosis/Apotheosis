//! Java: com/megacrit/cardcrawl/actions/unique/DiscoveryAction.java   [CALLS(suspend)]
//!
//! A choice of three distinct random cards (the Attack, Skill and Power potions: of one type, from
//! the combat pools; the Discovery card: of any type; the Colorless Potion: colorless), on the card
//! reward screen in its discovery mode (`customCombatOpen`), skippable when a type is given. The
//! chosen card's stat-equivalent copies cost 0 this turn and go to the hand, or to the discard
//! pile past ten cards: one copy, or two when `amount` is 2 (Sacred Bark doubles the potions'
//! potency).
//!
//! **Every call generates a choice set** (the generation sits before the duration test, :39-44),
//! and only the first call's set is shown (DESIGN §4.6, "Discovery (option (a))"): the screen
//! opens on the first call, its pick closes it, and the next pass's call reads
//! `discoveryCard` (DESIGN §4.10); at `TICK` that is three calls, so three generations, as on the
//! jar at the harness tick. The sets after the first only advance `cardRandomRng`.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::helpers::card_library;
use crate::screens::card_reward_screen;
use crate::vfx::card_manip::{
    has_master_reality_power, show_card_and_add_to_discard_effect, show_card_and_add_to_hand_effect,
};
use crate::vfx::{self};

/// The hand size the retrieval compares with (the literal 10 of :64, :71).
const HAND_LIMIT: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct DiscoveryAction {
    pub base: ActionBase,
    pub retrieve_card: bool,
    pub return_colorless: bool,
    /// `cardType`: `None` is Java's null (any type).
    pub card_type: Option<CardType>,
}

impl DiscoveryAction {
    /// The fields every constructor sets: `actionType = CARD_MANIPULATION`,
    /// `duration = ACTION_DUR_FAST` (`startDuration` stays 0).
    fn with(amount: i32, return_colorless: bool, card_type: Option<CardType>) -> Self {
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            duration: ACTION_DUR_FAST,
            amount,
            ..ActionBase::default()
        };
        DiscoveryAction {
            base,
            retrieve_card: false,
            return_colorless,
            card_type,
        }
    }

    /// `new DiscoveryAction()` (:17-21): any type, one copy (the Discovery card).
    pub fn new() -> Self {
        Self::with(1, false, None)
    }

    /// `new DiscoveryAction(type, amount)` (:23-28): the Attack, Skill and Power potions.
    pub fn new_typed(ty: CardType, amount: i32) -> Self {
        Self::with(amount, false, Some(ty))
    }

    /// `new DiscoveryAction(colorless, amount)` (:30-35): the Colorless Potion.
    pub fn new_colorless(colorless: bool, amount: i32) -> Self {
        Self::with(amount, colorless, None)
    }
}

impl Default for DiscoveryAction {
    fn default() -> Self {
        Self::new()
    }
}

/// `generateCardChoices(type)` (:120-145), which CodexAction's `generateCardChoices()` (:43-63)
/// is for `ty` `None`: `returnTrulyRandomCardInCombat` (of type `ty`) until three distinct cards
/// (by `cardID`) are drawn, in draw order. `None` when the episode stopped here: an unported pick
/// (`return_truly_random_card_in_combat`), or fewer than three cards to draw from (Java would loop
/// forever; only an O9 mask can get there, `abstract_dungeon::combat_draw_len`).
///
/// Java adds `tmp.makeCopy()` for each new card; the copies are [`make_choices`], made only for
/// the set the screen shows: `makeCopy()` has no effect beyond the new object, so a set that is
/// dropped needs no objects.
pub fn generate_card_choices(g: &mut Game, ty: Option<CardType>) -> Option<[CardId; 3]> {
    if abstract_dungeon::combat_draw_len(g, ty) < 3 {
        crate::content_missing(
            g,
            "generateCardChoices: fewer than 3 cards in the combat pools",
        );
        return None;
    }
    let mut derp: [Option<CardId>; 3] = [None; 3];
    let mut n = 0;
    while n != 3 {
        let tmp = abstract_dungeon::return_truly_random_card_in_combat(g, ty)?;
        // for (AbstractCard c : derp) if (c.cardID.equals(tmp.cardID)) dupe
        let dupe = derp[..n].contains(&Some(tmp));
        if !dupe {
            derp[n] = Some(tmp);
            n += 1;
        }
    }
    Some(derp.map(|c| c.expect("three cards drawn")))
}

/// `generateColorlessCardChoices()` (:98-118; ChooseOneColorless's `generateCardChoices`,
/// J:actions/utility/ChooseOneColorless.java:62-82, is the same loop):
/// `returnTrulyRandomColorlessCardInCombat` until three distinct cards (by `cardID`) are drawn, in
/// draw order. `None` when the episode stopped here: an unported pick
/// (`return_truly_random_colorless_card_in_combat`), or fewer than three cards to draw from (Java
/// would loop forever; only an O9 mask can get there). The copies are [`make_choices`], as for
/// [`generate_card_choices`].
pub fn generate_colorless_card_choices(g: &mut Game) -> Option<[CardId; 3]> {
    if abstract_dungeon::colorless_combat_draw_len(g) < 3 {
        crate::content_missing(
            g,
            "generateColorlessCardChoices: fewer than 3 cards in the colorless pool",
        );
        return None;
    }
    let mut derp: [Option<CardId>; 3] = [None; 3];
    let mut n = 0;
    while n != 3 {
        let tmp = abstract_dungeon::return_truly_random_colorless_card_in_combat(g)?;
        let dupe = derp[..n].contains(&Some(tmp));
        if !dupe {
            derp[n] = Some(tmp);
            n += 1;
        }
    }
    Some(derp.map(|c| c.expect("three cards drawn")))
}

/// The reward group of a generated set: `tmp.makeCopy()` of each card's library instance
/// (`card_library::get_card_make_copy`, the class `make_copy` hook), as arena cards no pile holds.
pub fn make_choices(g: &mut Game, ids: [CardId; 3]) -> [CardRef; 3] {
    ids.map(|id| {
        let c = card_library::get_card_make_copy_in(g, id);
        g.cards.push(c)
    })
}

impl ActionClass for DiscoveryAction {
    const CLASS: &'static str = "actions.unique.DiscoveryAction";
    const CALLS: Calls = Calls::Suspend;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("retrieveCard", FieldType::Bool),
        FieldDecl::new("returnColorless", FieldType::Bool),
        FieldDecl::new("cardType", FieldType::Enum),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:37-96).
    fn update(&mut self, g: &mut Game) {
        // :39-44 every call: the choice set.
        let generated = if self.return_colorless {
            let Some(ids) = generate_colorless_card_choices(g) else {
                return;
            };
            ids
        } else {
            let Some(ids) = generate_card_choices(g, self.card_type) else {
                return;
            };
            ids
        };
        if self.base.duration == ACTION_DUR_FAST {
            // :46-48, CardRewardScreen.TEXT[1]: text
            let choices = make_choices(g, generated);
            card_reward_screen::custom_combat_open(g, &choices, self.card_type.is_some());
            self.base.tick_duration();
        } else {
            if !self.retrieve_card {
                if let Some(d) = g.ui.card_reward.discovery_card {
                    self.retrieve(g, d);
                    g.ui.card_reward.discovery_card = None;
                }
                self.retrieve_card = true;
            }
            self.base.tick_duration();
        }
    }

    fn f(&self, _cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            Value::Bool(self.retrieve_card),
            Value::Bool(self.return_colorless),
            Value::opt(self.card_type, |t| Value::str(t.java_name())),
        ]
    }
}

impl DiscoveryAction {
    /// The retrieval of the chosen card `d` (:51-88): two stat-equivalent copies (upgraded under
    /// MasterRealityPower), each free this turn, then by `amount` and the hand size one
    /// `ShowCardAndAddToHandEffect` (CTOR: into the hand now) or three-argument
    /// `ShowCardAndAddToDiscardEffect` (DEFERRED: the copy into the discard pile now) per copy
    /// used. A copy the case leaves unused (`disCard2` when `amount` is 1) is dropped. The screen
    /// positions (`current_x`, the effects' coordinates) are display.
    fn retrieve(&self, g: &mut Game, d: CardRef) {
        let mut dis_card = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(d));
        let mut dis_card2 = abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(d));
        if has_master_reality_power(g) {
            // :54-57 disCard.upgrade(); disCard2.upgrade()
            abstract_card::upgrade_in(g, CardAt::Value(&mut dis_card));
            abstract_card::upgrade_in(g, CardAt::Value(&mut dis_card2));
        }
        abstract_card::set_cost_for_turn(&mut dis_card, 0);
        abstract_card::set_cost_for_turn(&mut dis_card2, 0);
        let hand = g.player.hand.len();
        if self.base.amount == 1 {
            // :63-70 (`AbstractCard var4 = null`: the decompiler's dead local)
            let c = g.cards.push(dis_card);
            if hand < HAND_LIMIT {
                show_card_and_add_to_hand_effect::new(g, c);
            } else {
                let e = show_card_and_add_to_discard_effect::new_copy(g, c);
                vfx::add_to_effect_list(g, e);
            }
        } else if (hand as i32).wrapping_add(self.base.amount) <= HAND_LIMIT as i32 {
            // :71-75 (`hand.size() + this.amount`, a Java int sum)
            let c = g.cards.push(dis_card);
            let c2 = g.cards.push(dis_card2);
            show_card_and_add_to_hand_effect::new(g, c);
            show_card_and_add_to_hand_effect::new(g, c2);
        } else if hand == 9 {
            // :76-80
            let c = g.cards.push(dis_card);
            let c2 = g.cards.push(dis_card2);
            show_card_and_add_to_hand_effect::new(g, c);
            let e = show_card_and_add_to_discard_effect::new_copy(g, c2);
            vfx::add_to_effect_list(g, e);
        } else {
            // :81-86
            let c = g.cards.push(dis_card);
            let c2 = g.cards.push(dis_card2);
            let e = show_card_and_add_to_discard_effect::new_copy(g, c);
            vfx::add_to_effect_list(g, e);
            let e = show_card_and_add_to_discard_effect::new_copy(g, c2);
            vfx::add_to_effect_list(g, e);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/DiscoveryAction.java): the retrieval's four placements by
    //! `amount` and hand size (:63-86), which a random campaign reaches rarely (a full hand, or
    //! nine cards with Sacred Bark), and the generators' guard. The expected placements are what
    //! the cited Java does; nothing here is a number from the jar.

    use super::*;
    use crate::content::{ContentMask, Family};
    use crate::generated::enums::CardRarity;
    use crate::generated::ids::EncounterId;
    use crate::rng::Stream;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;
    use crate::vfx::Effect;

    /// The Cultist starter at its first decision, the hand replaced by `hand` Defends, and a
    /// Strike the screen offered (no pile holds it).
    fn game(hand: usize) -> (Game, CardRef) {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g.player.hand.clear();
        while g.player.hand.len() < hand {
            let c = abstract_card::make_copy(CardId::DefendR, &mut g.ids);
            let c = g.cards.push(c);
            g.player.hand.push(c);
        }
        let d = abstract_card::make_copy(CardId::StrikeR, &mut g.ids);
        let d = g.cards.push(d);
        (g, d)
    }

    /// (new Strikes in the hand, new Strikes on the discard pile, pending discard effects): the
    /// effects hold copies no pile holds (the three-argument constructor).
    fn placed(g: &Game, d: CardRef) -> (usize, usize, usize) {
        let new = |p: &Vec<CardRef>| {
            p.iter()
                .filter(|&&c| c != d && g.cards[c].id == CardId::StrikeR)
                .count()
        };
        let fx =
            g.fx.list
                .iter()
                .filter(|e| matches!(e, Effect::ShowCardAndAddToDiscard { .. }))
                .count();
        (new(&g.player.hand), new(&g.player.discard), fx)
    }

    #[test]
    fn retrieval_places_the_copies_by_amount_and_hand_size() {
        for (amount, hand, want) in [
            (1, 9, (1, 0, 0)),  // :64-65
            (1, 10, (0, 1, 1)), // :66-67
            (2, 8, (2, 0, 0)),  // :71-75
            (2, 9, (1, 1, 1)),  // :76-80
            (2, 10, (0, 2, 2)), // :81-86
        ] {
            let (mut g, d) = game(hand);
            assert_eq!(placed(&g, d), (0, 0, 0));
            let a = DiscoveryAction::new_typed(CardType::Attack, amount);
            a.retrieve(&mut g, d);
            assert_eq!(g.error, None);
            assert_eq!(placed(&g, d), want, "amount {amount}, hand {hand}");
            // :59-60 every copy costs 0 this turn (the Strike's cost is 1).
            for &c in g.player.hand.iter().chain(&g.player.discard) {
                if c != d && g.cards[c].id == CardId::StrikeR {
                    assert_eq!(g.cards[c].cost_for_turn, 0);
                    assert!(g.cards[c].is_cost_modified_for_turn);
                }
            }
        }
    }

    /// Java's `while (derp.size() != 3)` never ends on fewer than three cards to draw from; the
    /// engine stops the episode before drawing (only an O9 mask can get there).
    #[test]
    fn fewer_than_three_cards_stop_the_episode_before_any_draw() {
        let (mut g, _) = game(5);
        let mut m = ContentMask::all();
        let mut kept = 0;
        for id in CardId::ALL {
            let def = id.def();
            if def.card_type == CardType::Power && def.rarity != CardRarity::Basic {
                let keep = kept < 2;
                kept += keep as usize;
                m.set(Family::Cards, id.index(), keep);
            }
        }
        g.content_mask = Some(m);
        assert_eq!(
            abstract_dungeon::combat_draw_len(&g, Some(CardType::Power)),
            2
        );
        let before = *g.rng.get(Stream::CardRandomRng);
        assert_eq!(generate_card_choices(&mut g, Some(CardType::Power)), None);
        assert!(g.error.is_some());
        assert_eq!(*g.rng.get(Stream::CardRandomRng), before);
    }

    /// Three distinct ids in draw order, a repeat drawn again (:132-141): with exactly three
    /// cards to draw from, the set is all three.
    #[test]
    fn a_set_is_three_distinct_cards() {
        let (mut g, _) = game(5);
        let mut m = ContentMask::all();
        let keep = [CardId::Inflame, CardId::Metallicize, CardId::Barricade];
        for id in CardId::ALL {
            let def = id.def();
            if def.card_type == CardType::Power && def.rarity != CardRarity::Basic {
                m.set(Family::Cards, id.index(), keep.contains(&id));
            }
        }
        g.content_mask = Some(m);
        for _ in 0..20 {
            let mut ids = generate_card_choices(&mut g, Some(CardType::Power)).unwrap();
            ids.sort();
            let mut want = keep;
            want.sort();
            assert_eq!(ids, want);
        }
    }
}
