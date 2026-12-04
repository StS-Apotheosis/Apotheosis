//! Java: com/megacrit/cardcrawl/potions/CultistPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::ritual_power;

/// `CultistPotion`.
pub struct CultistPotion;

/// The generated id the class registers under (`PotionId::CultistPotion`).
pub const ID: PotionId = PotionId::CultistPotion;

// `new CultistPotion()` (:23-35): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

/// `playSfx()` (:57-66): `MathUtils.random(2)` (unseeded) picks the voice line; every branch
/// queues one `SFXAction`.
fn play_sfx(g: &mut Game) {
    add_to_bottom(g, Action::Sfx(SfxAction::new()));
}

impl PotionClass for CultistPotion {
    /// Everything it creates (SFXAction, the TalkAction placeholder, ApplyPowerAction,
    /// RitualPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:48-55).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player
        if g.room.phase == RoomPhase::Combat {
            play_sfx(g);
            // TalkAction(true, Byrd.DIALOG[0], 1.2F, 1.2F)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
            let potency = potions::potency(g, slot);
            let p = Some(Creature::Player);
            let r = ritual_power::new(Creature::Player, potency, true);
            let a = ApplyPowerAction::new(g, p, p, r, potency);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   initializeData (:38-45): text and potency (`getPotency`)
    //   getPotency (:69-71): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:74-76): the constructor (`new`)
}
