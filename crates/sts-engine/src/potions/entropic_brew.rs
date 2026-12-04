//! Java: com/megacrit/cardcrawl/potions/EntropicBrew.java

use crate::actions::Action;
use crate::actions::common::obtain_potion_action::ObtainPotionAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::{PotionId, RelicId};
use crate::potions::{self, PotionClass};
use crate::vfx::{self, obtain_potion_effect};

/// `EntropicBrew`.
pub struct EntropicBrew;

/// The generated id the class registers under (`PotionId::EntropicBrew`).
pub const ID: PotionId = PotionId::EntropicBrew;

// `new EntropicBrew()` (:18-33): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below. Its `potency`
// (`getPotency()`, :30: below) only shows on the potion: `use` reads `player.potionSlots` itself.

impl PotionClass for EntropicBrew {
    /// Everything it creates (ObtainPotionAction, the potions `returnRandomPotion` draws: all
    /// ported) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:36-48). In combat, one `ObtainPotionAction` per potion slot (the slot
    /// count when drunk: 3, 2 at A11+, 5 with Potion Belt), each potion rolled now
    /// (`returnRandomPotion(true)`: no Fruit Juice) and obtained when its action runs, after
    /// `PotionPopUp` has emptied the brew's own slot. Sozu does not stop the rolls, only the
    /// obtaining (ObtainPotionAction). Out of combat, nothing under Sozu (no roll); else one
    /// `ObtainPotionEffect` per slot, rolled now with Fruit Juice allowed. Sacred Bark changes
    /// nothing.
    fn use_(g: &mut Game, _slot: usize, _target: Option<Creature>) {
        if g.room.phase == RoomPhase::Combat {
            let mut i = 0;
            while i < g.player.potion_slots {
                let p = abstract_dungeon::return_random_potion(g, true);
                add_to_bottom(g, Action::ObtainPotion(ObtainPotionAction::new(p)));
                i += 1;
            }
        } else if abstract_player::has_relic(g, RelicId::Sozu) {
            // getRelic("Sozu").flash(): display.
        } else {
            // :44-46 an `ObtainPotionEffect(returnRandomPotion())` per slot into `effectsQueue`,
            // every potion rolled now (`returnRandomPotion(false)`: Fruit Juice can come out).
            // `PotionPopUp` then destroys the brew's slot; the effects stage moves the queue to
            // `effectList` at the end of this pass and the next pass's visit obtains each potion
            // into the first free slot (IMMEDIATE, DESIGN §4.7 and V25), the decision after
            // (Q waits for them).
            let mut i = 0;
            while i < g.player.potion_slots {
                let p = abstract_dungeon::return_random_potion(g, false);
                vfx::add_to_effects_queue(g, obtain_potion_effect::new(p.id));
                i += 1;
            }
        }
    }

    /// `canUse()` (:51-55): false once the turn has ended in combat, else true outside the We
    /// Meet Again event.
    fn can_use(g: &Game, _slot: usize) -> bool {
        potions::can_use_out_of_combat_too(g)
    }

    /// `getPotency(ascensionLevel)` (:58-60): `player.potionSlots` (3 without a player, never in
    /// the engine), not the jar dump's 3: 2 at A11+, 5 with Potion Belt. The constructor stores
    /// it (:30) when the potion is built, a spec's or one a brew rolls; no in-scope path changes
    /// `potionSlots` in combat, so deriving it now gives the field (the observation shows it).
    fn get_potency_of(g: &Game, _a0: i32) -> i32 {
        g.player.potion_slots
    }

    // Overrides with no logic to port:
    //   makeCopy (:63-65): the constructor (`new`)
}
