//! Java: com/megacrit/cardcrawl/cards/blue/Hyperbeam.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::focus_power;

/// `Hyperbeam`.
pub struct Hyperbeam;

/// The generated id the class registers under (`CardId::Hyperbeam`).
pub const ID: CardId = CardId::Hyperbeam;

// `new Hyperbeam()` (:20-36): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Hyperbeam {
    /// Ported in full (wave unit D-r05-06).
    const PORTED: bool = true;

    /// `use(p, m)` (:39-44).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :40 SFXAction("ATTACK_HEAVY")
        add_to_bottom(g, Action::Sfx(SfxAction::new()));
        // :41 VFXAction(p, new MindblastEffect(..), 0.1F): a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        // `multiDamage`: the action holds a copy of the card's array (`crate::damage_arrays`).
        let md = g.damage_arrays.copy_opt(g.cards[c].multi_damage);
        let card = &g.cards[c];
        let a = DamageAllEnemiesAction::new(
            Some(Creature::Player),
            md,
            card.damage_type_for_turn,
            false,
        );
        add_to_bottom(g, Action::DamageAllEnemies(a));
        let magic = g.cards[c].magic;
        let p = Some(Creature::Player);
        let focus = focus_power::new(Creature::Player, -magic);
        let a = ApplyPowerAction::new(g, p, p, focus, -magic);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `upgrade()` (:47-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_damage(card, 8);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
