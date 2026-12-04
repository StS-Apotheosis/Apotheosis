//! Java: com/megacrit/cardcrawl/relics/GremlinHorn.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::monsters::{MonRef, monster_group};
use crate::relics::RelicClass;

/// `GremlinHorn`.
pub struct GremlinHorn;

/// The generated id the class registers under (`RelicId::GremlinHorn`).
pub const ID: RelicId = RelicId::GremlinHorn;

// `new GremlinHorn()` (:14-17): `Relic::make_copy` builds the object from the jar dump;
// `energyBased = true` only selects the description text.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:24-26)

impl RelicClass for GremlinHorn {
    /// Everything it creates (RelicAboveCreatureAction, GainEnergyAction, DrawCardAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onMonsterDeath(m)` (:37-44): a monster that dies at exactly 0 HP while the group is not
    /// basically dead: one energy and one card, at the bottom.
    fn on_monster_death(g: &mut Game, _i: usize, m: MonRef) {
        if g.mons.get(m).c.hp == 0 && !monster_group::are_monsters_basically_dead(g) {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
            let a = DrawCardAction::new(g, Some(Creature::Player), 1, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   updateDescription (:29-34): text
    //   makeCopy (:47-49): the constructor (`new`)
}
