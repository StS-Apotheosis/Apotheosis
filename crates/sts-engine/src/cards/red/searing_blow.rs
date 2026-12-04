//! Java: com/megacrit/cardcrawl/cards/red/SearingBlow.java — the one card that upgrades without
//! limit: `canUpgrade()` is always true, each `upgrade()` adds `4 + timesUpgraded` damage (Java
//! int arithmetic, which wraps after about 65,500 upgrades), and `makeCopy()` keeps
//! `timesUpgraded`.

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef, IdGen};
use crate::characters::abstract_player::Player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SearingBlow`.
pub struct SearingBlow;

/// The generated id the class registers under (`CardId::SearingBlow`).
pub const ID: CardId = CardId::SearingBlow;

// `new SearingBlow()` (:18-20) is `this(0)`.

/// `new SearingBlow(upgrades)` (:22-36): the constructor's values come from the jar dump
/// (`CardDef`, which is `new SearingBlow()`), then `this.timesUpgraded = upgrades` (:35); the
/// damage and `upgraded` stay the constructor's.
fn new(upgrades: i32, ids: &mut IdGen) -> Card {
    let mut c = abstract_card::make_copy(ID, ids);
    c.times_upgraded = upgrades;
    c
}

impl CardClass for SearingBlow {
    /// Everything it creates (VFXAction, DamageAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:39-45).
    fn use_(g: &mut Game, c: CardRef, m: Option<MonRef>) {
        if m.is_some() {
            // :41 VFXAction(SearingBlowEffect, 0.2F): a queue slot (the effect's screen shake,
            // sounds and RedFireballEffect are display)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        }
        let card = &g.cards[c];
        let info = DamageInfo::new(
            Some(Creature::Player),
            card.damage,
            card.damage_type_for_turn,
        );
        // AttackEffect.BLUNT_HEAVY: cosmetic
        let a = DamageAction::new(g, m.map(Creature::Monster), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    /// `upgrade()` (:48-54): no `!upgraded` guard. `4 + timesUpgraded` and `timesUpgraded++` are
    /// Java int arithmetic (`iadd`; javap), and so is `upgradeDamage`'s `baseDamage += amount`.
    fn upgrade(card: &mut Card) {
        abstract_card::upgrade_damage(card, 4i32.wrapping_add(card.times_upgraded));
        card.times_upgraded = card.times_upgraded.wrapping_add(1);
        card.upgraded = true;
        // name = NAME + "+" + timesUpgraded, initializeTitle: display
    }

    /// `canUpgrade()` (:57-59): always.
    fn can_upgrade(_card: &Card) -> bool {
        true
    }

    /// `makeCopy()` (:62-64): `new SearingBlow(this.timesUpgraded)`, not the plain constructor.
    fn make_copy(_p: &Player, src: &Card, ids: &mut IdGen) -> Card {
        new(src.times_upgraded, ids)
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/red/SearingBlow.java:48-64): the upgrade arithmetic, its wrap, and the
    //! two copies the spec and the combat start make (`CardLibrary.getCopy`'s `upgrade()` per
    //! upgrade, then `makeStatEquivalentCopy`'s `new SearingBlow(n)` upgraded `n` more times
    //! before the fields are copied back). Lockstep sees the results; these pin the arithmetic at
    //! counts a campaign rarely deals.

    use super::*;
    use crate::helpers::card_library;

    /// `12 + sum_{k<n} (4 + k)` in Java int arithmetic.
    fn damage_after(n: i32) -> i32 {
        let mut d = 12i32;
        for k in 0..n {
            d = d.wrapping_add(4i32.wrapping_add(k));
        }
        d
    }

    #[test]
    fn each_upgrade_adds_four_plus_times_upgraded() {
        let p = Player::new();
        let mut ids = IdGen::default();
        let c = card_library::get_copy(&p, ID, 0, 0, &mut ids);
        assert_eq!(
            (c.base_damage, c.times_upgraded, c.upgraded),
            (12, 0, false)
        );
        assert!(abstract_card::can_upgrade(&c));
        let c = card_library::get_copy(&p, ID, 3, 0, &mut ids);
        // 12 + 4 + 5 + 6
        assert_eq!((c.base_damage, c.times_upgraded, c.upgraded), (27, 3, true));
        assert!(abstract_card::can_upgrade(&c));
        assert!(c.upgraded_damage);
    }

    /// The damage wraps past `i32::MAX` between 65,532 and 65,533 upgrades, as Java's `iadd`.
    #[test]
    fn the_damage_wraps_as_java_int() {
        let p = Player::new();
        let mut ids = IdGen::default();
        let a = card_library::get_copy(&p, ID, 65_532, 0, &mut ids);
        assert_eq!(a.base_damage, 2_147_450_886);
        let b = card_library::get_copy(&p, ID, 65_533, 0, &mut ids);
        // 2_147_516_422 - 2^32
        assert_eq!(b.base_damage, -2_147_450_874);
        assert_eq!(b.base_damage, damage_after(65_533));
        let c = card_library::get_copy(&p, ID, 100_000, 0, &mut ids);
        assert_eq!(c.base_damage, damage_after(100_000));
        assert_eq!(c.times_upgraded, 100_000);
    }

    /// The stat-equivalent copy's intermediate damage (`new SearingBlow(n)`, then `n` upgrades from
    /// `timesUpgraded = n`, J:cards/AbstractCard.java:840-844) first wraps at n = 37,837:
    /// `12 + sum_{k=n}^{2n-1} (4 + k)` is 2,147,476,782 at 37,836 and 2,147,590,295 - 2^32 at
    /// 37,837.
    #[test]
    fn the_copy_intermediate_wraps_at_37_837() {
        let p = Player::new();
        let mut ids = IdGen::default();
        for (n, want) in [(37_836, 2_147_476_782), (37_837, -2_147_377_001)] {
            let src = card_library::get_copy(&p, ID, n, 0, &mut ids);
            let mut c = abstract_card::make_copy_of_detached(&p, &src, &mut ids);
            for _ in 0..n {
                abstract_card::upgrade(&mut c);
            }
            assert_eq!((c.base_damage, c.times_upgraded), (want, 2 * n), "{n}");
        }
    }

    /// `upgradeDamage(4 + timesUpgraded)` and `timesUpgraded++` at `i32::MAX` (`iadd`, javap):
    /// `4 + MAX` is `MIN + 3`, so the damage goes from `MAX` to 2, and the count wraps to `MIN`.
    #[test]
    fn upgrade_wraps_at_int_max() {
        let mut c = new(i32::MAX, &mut IdGen::default());
        c.base_damage = i32::MAX;
        abstract_card::upgrade(&mut c);
        assert_eq!(
            (c.base_damage, c.times_upgraded, c.upgraded),
            (2, i32::MIN, true)
        );
        assert!(abstract_card::can_upgrade(&c));
    }

    /// `makeStatEquivalentCopy` (J:cards/AbstractCard.java:839-865): `new SearingBlow(n)` then
    /// `n` more upgrades (from `timesUpgraded = n`, so its intermediate damage wraps sooner), then
    /// the source's `upgraded`, `timesUpgraded` and `baseDamage` copied back.
    #[test]
    fn a_stat_equivalent_copy_keeps_the_source_values() {
        let p = Player::new();
        let mut ids = IdGen::default();
        for n in [0, 1, 7, 40_000, 100_000] {
            let src = card_library::get_copy(&p, ID, n, 0, &mut ids);
            let c = abstract_card::make_stat_equivalent_copy_detached(&p, &src, &mut ids);
            assert_eq!(
                (c.base_damage, c.times_upgraded, c.upgraded),
                (src.base_damage, n, n > 0),
                "{n}"
            );
        }
    }

    /// Only Searing Blow overrides `canUpgrade()` (J:cards/AbstractCard.java:691-697): an upgraded
    /// Strike cannot be upgraded again.
    #[test]
    fn the_dispatcher_keeps_the_base_body_for_other_cards() {
        let p = Player::new();
        let mut ids = IdGen::default();
        let s = card_library::get_copy(&p, CardId::StrikeR, 1, 0, &mut ids);
        assert!(!abstract_card::can_upgrade(&s));
        let s = card_library::get_copy(&p, CardId::StrikeR, 0, 0, &mut ids);
        assert!(abstract_card::can_upgrade(&s));
    }
}
