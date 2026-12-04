//! Java: com/megacrit/cardcrawl/cards/red/Rampage.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::modify_damage_action::ModifyDamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Rampage`.
pub struct Rampage;

/// The generated id the class registers under (`CardId::Rampage`).
pub const ID: CardId = CardId::Rampage;

// `new Rampage()` (:17-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Rampage {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:35-38): the hit, then `baseDamage += magicNumber` on every in-battle card
    /// with this card's uuid.
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let (damage, dt, magic, uuid) = {
            let card = &g.cards[c];
            (
                card.damage,
                card.damage_type_for_turn,
                card.magic,
                card.uuid,
            )
        };
        let info = DamageInfo::new(Some(Creature::Player), damage, dt);
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
        add_to_bottom(
            g,
            Action::ModifyDamage(ModifyDamageAction::new(uuid, magic)),
        );
    }

    /// `upgrade()` (:41-47). `initializeDescription` is text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
