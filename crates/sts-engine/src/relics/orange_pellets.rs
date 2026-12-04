//! Java: com/megacrit/cardcrawl/relics/OrangePellets.java
//!
//! Its three flags are Java statics, shared by every copy (`g.relic_statics`,
//! [`RelicStatics`](crate::relics::RelicStatics)): with two copies, the first one's trigger
//! clears them, then the second one sets the played card's flag again.

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::remove_debuffs_action::RemoveDebuffsAction;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `OrangePellets`.
pub struct OrangePellets;

/// The generated id the class registers under (`RelicId::OrangePellets`).
pub const ID: RelicId = RelicId::OrangePellets;

// `new OrangePellets()` (:15-17): `Relic::make_copy` builds the object from the jar dump. The
// statics' initialisers (:11-13, all false) are `RelicStatics::default()`.

impl RelicClass for OrangePellets {
    /// Everything it creates (RelicAboveCreatureAction, RemoveDebuffsAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:25-29): also at battle start (J:rooms/AbstractRoom.java:272).
    fn at_turn_start(g: &mut Game, _i: usize) {
        let s = &mut g.relic_statics;
        s.orange_pellets_skill = false;
        s.orange_pellets_power = false;
        s.orange_pellets_attack = false;
    }

    /// `onUseCard(card, action)` (:32-49).
    fn on_use_card(g: &mut Game, _i: usize, card: CardRef, _action: &mut UseCardAction) {
        let ty = g.cards[card].card_type();
        let s = &mut g.relic_statics;
        if ty == CardType::Attack {
            s.orange_pellets_attack = true;
        } else if ty == CardType::Skill {
            s.orange_pellets_skill = true;
        } else if ty == CardType::Power {
            s.orange_pellets_power = true;
        }
        if s.orange_pellets_attack && s.orange_pellets_skill && s.orange_pellets_power {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            let a = RemoveDebuffsAction::new(Creature::Player);
            add_to_bottom(g, Action::RemoveDebuffs(a));
            let s = &mut g.relic_statics;
            s.orange_pellets_skill = false;
            s.orange_pellets_power = false;
            s.orange_pellets_attack = false;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   makeCopy (:52-54): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:relics/OrangePellets.java:11-13, 32-49): the flags are statics, so two
    //! copies share them. One card of each type triggers the first copy only (it clears the
    //! flags before the second copy's hook runs), and the second copy then sets the last card's
    //! flag again, so an attack and a skill trigger once more; one copy leaves every flag clear.
    //! Lockstep sees this only when a loadout repeats the relic.

    use super::*;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::relics::RelicStatics;
    use crate::spec::{CombatSpec, RelicEntry, start_combat};
    use crate::trace::TraceOpts;

    fn game(copies: usize) -> Game {
        let mut spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        for _ in 0..copies {
            spec.relics.push(RelicEntry {
                id: ID,
                counter: None,
                used_up: None,
                grayscale: None,
                card: None,
            });
        }
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        g.am.actions.clear();
        g
    }

    /// Plays a new card of `id` through `UseCardAction`'s constructor (which runs the relics'
    /// `onUseCard`) and returns how many RemoveDebuffsActions are queued.
    fn play(g: &mut Game, id: CardId) -> usize {
        let c = make_copy(id, &mut g.ids);
        let c = g.cards.push(c);
        let _ = UseCardAction::new(g, c, None);
        g.am.actions
            .iter()
            .filter(|a| matches!(a, Action::RemoveDebuffs(_)))
            .count()
    }

    #[test]
    fn two_copies_share_the_flags() {
        let mut g = game(2);
        assert_eq!(g.relic_statics, RelicStatics::default());
        assert_eq!(play(&mut g, CardId::StrikeR), 0);
        assert_eq!(play(&mut g, CardId::DefendR), 0);
        assert_eq!(play(&mut g, CardId::Inflame), 1, "the first copy only");
        let s = g.relic_statics;
        assert!(s.orange_pellets_power && !s.orange_pellets_attack && !s.orange_pellets_skill);
        assert_eq!(play(&mut g, CardId::StrikeR), 1);
        assert_eq!(play(&mut g, CardId::DefendR), 2, "POWER was still set");
    }

    #[test]
    fn one_copy_clears_every_flag() {
        let mut g = game(1);
        assert_eq!(play(&mut g, CardId::Inflame), 0);
        assert_eq!(play(&mut g, CardId::StrikeR), 0);
        assert_eq!(play(&mut g, CardId::DefendR), 1);
        assert_eq!(g.relic_statics, RelicStatics::default());
        assert_eq!(play(&mut g, CardId::StrikeR), 1);
        assert_eq!(play(&mut g, CardId::Inflame), 1);
    }

    #[test]
    fn turn_start_clears_the_flags() {
        let mut g = game(1);
        play(&mut g, CardId::StrikeR);
        play(&mut g, CardId::Inflame);
        <OrangePellets as RelicClass>::at_turn_start(&mut g, 1);
        assert_eq!(g.relic_statics, RelicStatics::default());
        assert_eq!(play(&mut g, CardId::DefendR), 0);
    }
}
