//! Java: com/megacrit/cardcrawl/cards/green/Finisher.java

use crate::actions::Action;
use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::damage_per_attack_played_action::DamagePerAttackPlayedAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::DamageInfo;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Finisher`.
pub struct Finisher;

/// The generated id the class registers under (`CardId::Finisher`).
pub const ID: CardId = CardId::Finisher;

// `new Finisher()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Finisher {
    /// Everything it creates (DamagePerAttackPlayedAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let info = DamageInfo::new(
            Some(Creature::Player),
            g.cards[c].damage,
            g.cards[c].damage_type_for_turn,
        );
        let a = DamagePerAttackPlayedAction::new(
            m.map(Creature::Monster),
            info,
            AttackEffect::SlashDiagonal,
        );
        add_to_bottom(g, Action::DamagePerAttackPlayed(a));
        // rawDescription, initializeDescription: text
    }

    /// `applyPowers()` (:40-59).
    /// `super.applyPowers()`, then the count of the attacks in `cardsPlayedThisTurn`, which goes only into the
    /// description (text).
    fn apply_powers(g: &mut Game, c: CardRef) {
        abstract_card::apply_powers_base(g, c);
        // count, rawDescription, initializeDescription: text
    }

    /// `onMoveToDiscard()` (:62-65).
    /// Text only (`rawDescription`, `initializeDescription`).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {}

    /// `upgrade()` (:68-73).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:76-78): the constructor (`new`)
}
