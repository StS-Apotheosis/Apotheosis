//! Java: com/megacrit/cardcrawl/relics/DuVuDoll.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::powers::strength_power;
use crate::relics::RelicClass;

/// `DuVuDoll`.
pub struct DuVuDoll;

/// The generated id the class registers under (`RelicId::DuVuDoll`).
pub const ID: RelicId = RelicId::DuVuDoll;

// `new DuVuDoll()` (:14-16): `Relic::make_copy` builds the object from the jar dump.

/// `counter = 0; for (c : masterDeck.group) if (c.type == CURSE) counter++` (:39-45, :60-66), as
/// Java int increments.
fn curse_count(g: &Game) -> i32 {
    let mut counter: i32 = 0;
    for c in &g.player.master_deck {
        if c.card_type() == CardType::Curse {
            counter = counter.wrapping_add(1);
        }
    }
    counter
}

impl RelicClass for DuVuDoll {
    /// Ported in full, its out-of-combat hooks too (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:80-88): Strength equal to the counter (the master deck's curses),
    /// then a placeholder above it, both at the top.
    fn at_battle_start(g: &mut Game, i: usize) {
        let counter = g.player.relics[i].counter;
        if counter > 0 {
            // flash: cosmetic
            let p = Creature::Player;
            let pw = strength_power::new(p, counter);
            let a = ApplyPowerAction::new(g, Some(p), Some(p), pw, counter);
            add_to_top(g, Action::ApplyPower(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    /// `setCounter(c)` (:24-35): `counter = c`; the description and tips are text (save loading
    /// calls it; a spec sets the counter itself).
    fn set_counter(g: &mut Game, i: usize, c: i32) {
        g.player.relics[i].counter = c;
    }

    /// `onMasterDeckChange()` (:38-56): the counter is the master deck's CURSE cards (text
    /// after). It also fires mid-combat when an obtain effect completes (Writhing Mass's
    /// Parasite, Act 3).
    fn on_master_deck_change(g: &mut Game, i: usize) {
        g.player.relics[i].counter = curse_count(g);
    }

    /// `onEquip()` (:59-77): the counter is the master deck's CURSE cards (text after). A combat
    /// spec obtains its relics without `onEquip` (DESIGN §7.8 step 3, on both sides) and sets the
    /// counter itself.
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = curse_count(g);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   makeCopy (:91-93): the constructor (`new`)
}
