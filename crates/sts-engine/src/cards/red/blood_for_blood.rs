//! Java: com/megacrit/cardcrawl/cards/red/BloodForBlood.java
//!
//! `makeCopy` (:60-67) is not `new BloodForBlood()` alone: it also calls
//! `tmp.updateCost(-player.damagedThisCombat)` ([`CardClass::make_copy`] below). That shows where
//! Java calls `makeCopy()` on an instance in combat: Infernal Blade's
//! `returnTrulyRandomCardInCombat(ATTACK).makeCopy()` and Dead Branch's (J:relics/DeadBranch.java:
//! 20); later Nilry's Codex's choices (J:actions/unique/CodexAction.java:47-58), Attack Potion's
//! (J:actions/unique/DiscoveryAction.java:126-140) and Metamorphosis (M4). Inside
//! `makeStatEquivalentCopy` (and so `makeSameInstanceOf`, the combat deck, Anger's and the
//! discard copies) it is invisible: `cost`, `costForTurn`, `isCostModified` and
//! `isCostModifiedForTurn` are then overwritten from the source, and the upgrade run in between
//! writes only those fields, `baseDamage` (also overwritten) and the display marker
//! `upgradedCost` (set on both of its branches). `CardLibrary.getCopy` runs before any combat
//! (`damagedThisCombat` 0), and rewards and transforms after a combat see 0 too: `endBattle`
//! calls `player.onVictory()`, which zeroes `damagedThisCombat`, before the reward screen opens,
//! a Smoke Bomb escape included (J:rooms/AbstractRoom.java:461;
//! J:characters/AbstractPlayer.java:2311).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef, IdGen};
use crate::characters::abstract_player::Player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardColor, CardType};
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BloodForBlood`.
pub struct BloodForBlood;

/// The generated id the class registers under (`CardId::BloodForBlood`).
pub const ID: CardId = CardId::BloodForBlood;

// `new BloodForBlood()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

/// `AbstractCard.updateCost(amt)` (J:cards/AbstractCard.java:2461-2482), the base method; Blood
/// for Blood is its only in-scope Ironclad caller. The else branch only logs.
fn update_cost(card: &mut Card, amt: i32) {
    let def = card.def();
    if (def.color != CardColor::Curse || card.id == CardId::Pride)
        && (def.card_type != CardType::Status || card.id == CardId::Slimed)
    {
        let mut tmp_cost = card.cost;
        let diff = card.cost - card.cost_for_turn;
        tmp_cost += amt;
        if tmp_cost < 0 {
            tmp_cost = 0;
        }
        if tmp_cost != card.cost {
            card.is_cost_modified = true;
            card.cost = tmp_cost;
            card.cost_for_turn = card.cost - diff;
            if card.cost_for_turn < 0 {
                card.cost_for_turn = 0;
            }
        }
    }
    // else: "Curses/Statuses cannot have their costs modified" (logged)
}

impl CardClass for BloodForBlood {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `tookDamage()` (:33-35).
    fn took_damage(g: &mut Game, c: CardRef) {
        update_cost(&mut g.cards[c], -1);
    }

    /// `use(p, m)` (:38-40).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:43-57): from a reduced cost it goes one lower (not below 0), else to 3.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            if card.cost < 4 {
                abstract_card::upgrade_base_cost(card, card.cost - 1);
                if card.cost < 0 {
                    card.cost = 0;
                }
            } else {
                abstract_card::upgrade_base_cost(card, 3);
            }
            abstract_card::upgrade_damage(card, 4);
        }
    }

    /// `makeCopy()` (:60-67): the constructor, then `updateCost(-damagedThisCombat)`
    /// (`AbstractDungeon.player` is never null in the engine).
    fn make_copy(p: &Player, _src: &Card, ids: &mut IdGen) -> Card {
        let mut tmp = abstract_card::make_copy(ID, ids);
        update_cost(&mut tmp, -p.damaged_this_combat);
        tmp
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited: `updateCost` (J:cards/AbstractCard.java:2461-2482) and the upgrade's two
    //! branches (J:cards/red/BloodForBlood.java:43-57). Lockstep sees `tookDamage` at every hit,
    //! but no M2 content upgrades a card in combat, so the reduced-cost branch of `upgrade` only
    //! runs here until Armaments (T3).

    use super::*;
    use crate::helpers::card_library;

    fn fresh() -> Card {
        abstract_card::make_copy(ID, &mut IdGen::default())
    }

    /// (cost, costForTurn, isCostModified).
    fn costs(c: &Card) -> (i32, i32, bool) {
        (c.cost, c.cost_for_turn, c.is_cost_modified)
    }

    #[test]
    fn update_cost_keeps_the_turn_difference_and_stops_at_zero() {
        let mut c = fresh();
        assert_eq!(costs(&c), (4, 4, false));
        update_cost(&mut c, -1);
        assert_eq!(costs(&c), (3, 3, true));
        // A turn-only cost below the base keeps its difference (`costForTurn = cost - diff`),
        // and never goes below 0.
        c.cost_for_turn = 1;
        update_cost(&mut c, -1);
        assert_eq!(costs(&c), (2, 0, true));
        update_cost(&mut c, -5);
        assert_eq!(costs(&c), (0, 0, true));
        // At 0 nothing changes (`tmpCost == cost`): isCostModified is not written.
        let mut z = fresh();
        z.cost = 0;
        z.cost_for_turn = 0;
        update_cost(&mut z, -1);
        assert_eq!(costs(&z), (0, 0, false));
    }

    #[test]
    fn upgrade_from_the_base_cost_is_three() {
        let mut c = fresh();
        BloodForBlood::upgrade(&mut c);
        assert_eq!((c.cost, c.cost_for_turn, c.base_damage), (3, 3, 22));
        assert!(c.upgraded && c.upgraded_cost && c.times_upgraded == 1);
        // `if (!upgraded)`: a second call changes nothing.
        let before = c.clone();
        BloodForBlood::upgrade(&mut c);
        assert_eq!(c, before);
    }

    #[test]
    fn upgrade_from_a_reduced_cost_goes_one_lower_not_below_zero() {
        let mut c = fresh();
        update_cost(&mut c, -2);
        BloodForBlood::upgrade(&mut c);
        assert_eq!((c.cost, c.cost_for_turn), (1, 1));
        // From 0: `upgradeBaseCost(-1)` leaves costForTurn at 0 (it only follows a positive
        // one), then the card's own clamp sets cost back to 0.
        let mut z = fresh();
        update_cost(&mut z, -4);
        assert_eq!(costs(&z), (0, 0, true));
        BloodForBlood::upgrade(&mut z);
        assert_eq!((z.cost, z.cost_for_turn), (0, 0));
        // A turn cost of 0 on a base of 2 (diff -2): the base goes to 1, the turn cost stays 0.
        let mut t = fresh();
        update_cost(&mut t, -2);
        t.cost_for_turn = 0;
        BloodForBlood::upgrade(&mut t);
        assert_eq!((t.cost, t.cost_for_turn), (1, 0));
    }

    /// `makeCopy()` (:60-67) after N hits this combat costs `max(0, 4 - N)`, `isCostModified`
    /// from the first hit on; through the dispatcher on any instance (Dead Branch's and Infernal
    /// Blade's `returnTrulyRandomCardInCombat(...).makeCopy()` is `get_card_make_copy`).
    #[test]
    fn make_copy_after_n_hits_costs_four_minus_n() {
        let mut p = Player::new();
        for n in 0..=6 {
            p.damaged_this_combat = n;
            let want = ((4 - n).max(0), (4 - n).max(0), n > 0);
            let c = abstract_card::make_copy_of_detached(&p, &fresh(), &mut IdGen::default());
            assert_eq!(costs(&c), want, "{n} hits");
            let c = card_library::get_card_make_copy_detached(&p, ID, &mut IdGen::default());
            assert_eq!(costs(&c), want, "{n} hits (library instance)");
            assert_eq!(c.base_damage, 18);
        }
    }

    /// `makeStatEquivalentCopy()` (J:cards/AbstractCard.java:839-865) copies the source's costs
    /// over whatever `makeCopy` computed: a fresh-cost source gives a fresh-cost copy after hits,
    /// and a reduced source keeps its reduction with none.
    #[test]
    fn a_stat_equivalent_copy_keeps_the_source_costs() {
        let mut p = Player::new();
        p.damaged_this_combat = 3;
        let src = fresh();
        let c = abstract_card::make_stat_equivalent_copy_detached(&p, &src, &mut IdGen::default());
        assert_eq!(costs(&c), (4, 4, false));
        let mut src = fresh();
        update_cost(&mut src, -2);
        p.damaged_this_combat = 0;
        let c = abstract_card::make_stat_equivalent_copy_detached(&p, &src, &mut IdGen::default());
        assert_eq!(costs(&c), (2, 2, true));
    }
}
