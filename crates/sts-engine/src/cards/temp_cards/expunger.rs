//! Java: com/megacrit/cardcrawl/cards/tempCards/Expunger.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::expunge_vfx_action::ExpungeVFXAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Expunger`.
pub struct Expunger;

/// The generated id the class registers under (`CardId::Expunger`).
pub const ID: CardId = CardId::Expunger;

// `new Expunger()` (:19-32): the constructor's values come from the jar dump (`CardDef`).

// Private helpers to port, in source order:
//   setX(int amount) (:34-43)

/// `setX(amount)` (:34-43), public in Java (ConjureBladeAction calls it): the hits, one more
/// when upgraded, as both the magic number and its base. The description is text.
pub fn set_x(card: &mut Card, amount: i32) {
    card.magic = amount;
    if card.upgraded {
        // `magicNumber++`: a Java int
        card.magic = card.magic.wrapping_add(1);
    }
    card.base_magic = card.magic;
    // rawDescription, initializeDescription(): text
}

impl CardClass for Expunger {
    /// Everything it creates (ExpungeVFXAction and its VFX and SFX slots, DamageAction) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:46-51).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let target = m.map(Creature::Monster);
        // :47-50, `magicNumber` times; each DamageInfo built from the card's values then
        let mut i = 0;
        while i < g.cards[c].magic {
            add_to_bottom(g, Action::ExpungeVFX(ExpungeVFXAction::new(target)));
            let card = &g.cards[c];
            let info = DamageInfo::new(
                Some(Creature::Player),
                card.damage,
                card.damage_type_for_turn,
            );
            let a = DamageAction::new(g, target, DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
            i += 1;
        }
    }

    /// `upgrade()` (:54-59).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 6);
        }
    }

    /// `makeStatEquivalentCopy()` (:67-73).
    fn make_stat_equivalent_copy(
        p: &crate::characters::abstract_player::Player,
        src: &Card,
        ids: &mut crate::cards::IdGen,
    ) -> Card {
        // super.makeStatEquivalentCopy()
        let mut card = abstract_card::make_stat_equivalent_copy_base(p, src, ids);
        card.base_magic = src.base_magic;
        card.magic = src.magic;
        // card.description = this.description.clone(): text
        card
    }

    // Overrides with no logic to port:
    //   makeCopy (:62-64): the constructor (`new`)
}
