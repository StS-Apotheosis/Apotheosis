//! Java: com/megacrit/cardcrawl/potions/FairyPotion.java

use crate::canonical::fields::NoFields;
use crate::creature;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::ui::top_panel;

/// `FairyPotion`.
pub struct FairyPotion;

/// The generated id the class registers under (`PotionId::FairyPotion`).
pub const ID: PotionId = PotionId::FairyPotion;

// `new FairyPotion()` (:13-16): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for FairyPotion {
    /// Ported in full; its use is AbstractPlayer.damage's (the potion is never usable).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:27-36).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // `this.potency / 100.0F` (i2f, fdiv), `(int)(maxHealth * percent)` (i2f, fmul, f2i).
        let percent = potions::potency(g, slot) as f32 / 100.0;
        let mut heal_amt = (g.player.c.max_hp as f32 * percent) as i32;
        if heal_amt < 1 {
            heal_amt = 1;
        }
        // `player.heal(healAmt, true)`: AbstractCreature's two-argument heal (the player overrides
        // only `heal(int)`).
        creature::heal(g, Creature::Player, heal_amt, true);
        // `topPanel.destroyPotion(this.slot)`
        top_panel::destroy_potion(g, slot);
    }

    /// `canUse()` (:39-41).
    fn can_use(_g: &Game, _slot: usize) -> bool {
        false
    }

    // Overrides with no logic to port:
    //   initializeData (:19-24): text and potency (`getPotency`)
    //   getPotency (:44-46): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:49-51): the constructor (`new`)
}
