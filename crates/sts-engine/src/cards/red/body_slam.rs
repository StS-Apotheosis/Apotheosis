//! Java: com/megacrit/cardcrawl/cards/red/BodySlam.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BodySlam`.
pub struct BodySlam;

/// The generated id the class registers under (`CardId::BodySlam`).
pub const ID: CardId = CardId::BodySlam;

// `new BodySlam()` (:17-30): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BodySlam {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-39): `baseDamage` becomes the current block, then `calculateCardDamage(m)`
    /// (this class's override) again, after `useCard`'s own call; the info is NORMAL, not
    /// `damageTypeForTurn`. The description lines are text.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        g.cards[c].base_damage = g.player.c.block;
        Self::calculate_card_damage(g, c, m);
        let info = DamageInfo::new(
            Some(Creature::Player),
            g.cards[c].damage,
            DamageType::Normal,
        );
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        // rawDescription, initializeDescription: text
    }

    /// `applyPowers()` (:42-48): `baseDamage` becomes the current block first.
    fn apply_powers(g: &mut Game, c: CardRef) {
        g.cards[c].base_damage = g.player.c.block;
        abstract_card::apply_powers_base(g, c);
        // rawDescription, initializeDescription: text
    }

    /// `onMoveToDiscard()` (:51-54): text only (`rawDescription`, `initializeDescription`).
    fn on_move_to_discard(_g: &mut Game, _c: CardRef) {}

    /// `calculateCardDamage(mo)` (:57-62): the base body, then text. It does not re-read the
    /// block: `baseDamage` is whatever `applyPowers` or `use` set last.
    fn calculate_card_damage(g: &mut Game, c: CardRef, mo: Option<MonRef>) {
        abstract_card::calculate_card_damage_base(g, c, mo);
        // rawDescription, initializeDescription: text
    }

    /// `upgrade()` (:65-70).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:73-75): the constructor (`new`)
}
