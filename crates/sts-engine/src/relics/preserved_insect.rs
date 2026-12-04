//! Java: com/megacrit/cardcrawl/relics/PreservedInsect.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `PreservedInsect`.
pub struct PreservedInsect;

/// The generated id the class registers under (`RelicId::PreservedInsect`).
pub const ID: RelicId = RelicId::PreservedInsect;

crate::java_fields! {
    /// J:relics/PreservedInsect.java:10
    pub struct Fields {
        modifier_amt: f32 = "MODIFIER_AMT",
    }
}

// `new PreservedInsect()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers are `new_data` below.

impl RelicClass for PreservedInsect {
    /// It creates only a RelicAboveCreatureAction (cosmetic).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `MODIFIER_AMT = 0.25F` (:10).
    fn new_data() -> RelicData {
        RelicData::PreservedInsect(Fields { modifier_amt: 0.25 })
    }

    /// `atBattleStart()` (:22-35): in a room with `eliteTrigger` (a `MonsterRoomElite`), every
    /// monster of the group whose HP is above `(int)(maxHealth * (1.0F - MODIFIER_AMT))` (float
    /// arithmetic, truncated) is set to it, in list order; then the RelicAboveCreatureAction on
    /// top. `flash()` and `healthBarUpdatedEvent()` are display.
    fn at_battle_start(g: &mut Game, i: usize) {
        if g.room.elite_trigger {
            let modifier_amt = Self::f(g, i).modifier_amt;
            let mut mi = 0;
            while let Some(m) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                let mo = g.mons.get_mut(m);
                // i2f, fconst_1, fsub, fmul, f2i (javap): Rust's `as i32` truncates and
                // saturates as f2i does.
                let cap = (mo.c.max_hp as f32 * (1.0f32 - modifier_amt)) as i32;
                if mo.c.hp > cap {
                    mo.c.hp = cap;
                }
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    /// `canSpawn()` (:38-40): `Settings.isEndless || floorNum <= 52`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 52
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:43-45): the constructor (`new`)
}
