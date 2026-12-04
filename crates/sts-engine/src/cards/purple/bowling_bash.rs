//! Java: com/megacrit/cardcrawl/cards/purple/BowlingBash.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `BowlingBash`.
pub struct BowlingBash;

/// The generated id the class registers under (`CardId::BowlingBash`).
pub const ID: CardId = CardId::BowlingBash;

// `new BowlingBash()` (:18-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for BowlingBash {
    /// Everything it creates (DamageAction, SFXAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-47): one hit at the chosen target `m` for every monster not dead or
    /// escaped (the loop's `m2` only counts; the hit always goes to `m`).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        let mut count = 0;
        // Enhanced-for loop over `monsters` (:37-42).
        let mut mi = 0;
        while let Some(m2) = g.mons.ref_at(mi) {
            let cme_len = g.mons.list.len();
            mi += 1;
            if !g.mons.get(m2).is_dead_or_escaped() {
                count += 1;
                let (damage, dt) = {
                    let card = &g.cards[c];
                    (card.damage, card.damage_type_for_turn)
                };
                let info = DamageInfo::new(Some(Creature::Player), damage, dt);
                // AttackEffect.BLUNT_HEAVY: cosmetic
                let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
                add_to_bottom(g, Action::Damage(a));
            }
            crate::cme_guard!(cme_len, g.mons.list.len(), mi);
        }
        if count >= 3 {
            // :45 SFXAction("ATTACK_BOWLING")
            add_to_bottom(g, Action::Sfx(SfxAction::new()));
        }
    }

    /// `upgrade()` (:50-55).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:58-60): the constructor (`new`)
}
