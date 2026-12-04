//! Java: com/megacrit/cardcrawl/ui/campfire/AbstractCampfireOption.java and its six subclasses
//! (RestOption, SmithOption, LiftOption, TokeOption, DigOption, RecallOption) — the rest site's
//! buttons: their `usable` flag and `useOption()`, which adds the option's PROCESS effect to
//! `effectList` (`vfx::campfire`). Labels, descriptions, images, hover and scale are display.

use crate::game::Game;
use crate::vfx::{self, campfire};

/// The option's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampfireOptionKind {
    /// `RestOption` (J:ui/campfire/RestOption.java).
    Rest,
    /// `SmithOption` (J:ui/campfire/SmithOption.java).
    Smith,
    /// `LiftOption` (J:ui/campfire/LiftOption.java): Girya's.
    Lift,
    /// `TokeOption` (J:ui/campfire/TokeOption.java): Peace Pipe's.
    Toke,
    /// `DigOption` (J:ui/campfire/DigOption.java): Shovel's.
    Dig,
    /// `RecallOption` (J:ui/campfire/RecallOption.java): Act 4's ruby key (behind the final act,
    /// off).
    Recall,
}

impl CampfireOptionKind {
    pub const fn java_class(self) -> &'static str {
        match self {
            CampfireOptionKind::Rest => "ui.campfire.RestOption",
            CampfireOptionKind::Smith => "ui.campfire.SmithOption",
            CampfireOptionKind::Lift => "ui.campfire.LiftOption",
            CampfireOptionKind::Toke => "ui.campfire.TokeOption",
            CampfireOptionKind::Dig => "ui.campfire.DigOption",
            CampfireOptionKind::Recall => "ui.campfire.RecallOption",
        }
    }
}

/// One `AbstractCampfireOption`: its class and `usable` (:33).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampfireOption {
    pub kind: CampfireOptionKind,
    pub usable: bool,
}

impl CampfireOption {
    /// `new RestOption(active)` (J:ui/campfire/RestOption.java:17-41): `usable = active`; the heal
    /// amount in the description is text (`(int)(maxHealth * 0.3F)`, recomputed by the effect).
    pub const fn rest(active: bool) -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Rest,
            usable: active,
        }
    }

    /// `new SmithOption(active)` (J:ui/campfire/SmithOption.java:13-17).
    pub const fn smith(active: bool) -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Smith,
            usable: active,
        }
    }

    /// `new LiftOption(active)` (J:ui/campfire/LiftOption.java:13-18).
    pub const fn lift(active: bool) -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Lift,
            usable: active,
        }
    }

    /// `new TokeOption(active)` (J:ui/campfire/TokeOption.java:13-18).
    pub const fn toke(active: bool) -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Toke,
            usable: active,
        }
    }

    /// `new DigOption()` (J:ui/campfire/DigOption.java:13-17): always usable.
    pub const fn dig() -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Dig,
            usable: true,
        }
    }

    /// `new RecallOption()` (J:ui/campfire/RecallOption.java:13-17).
    pub const fn recall() -> CampfireOption {
        CampfireOption {
            kind: CampfireOptionKind::Recall,
            usable: true,
        }
    }
}

/// `useOption()` of each class: the option's effect into `effectList`. Rest
/// (J:ui/campfire/RestOption.java:55-66) also adds 30 `CampfireSleepScreenCoverEffect`s to
/// `topLevelEffects` (cosmetic) and counts metrics; Smith (:28-32), Lift (:21-25) and Toke
/// (:21-25) only when `usable`; Dig (:20-22) and Recall (:20-22, the final act's) always.
pub fn use_option(g: &mut Game, o: CampfireOption) {
    match o.kind {
        CampfireOptionKind::Rest => {
            // sound: display
            let e = campfire::new_sleep(g);
            vfx::add_to_effect_list(g, e);
            // 30 × CampfireSleepScreenCoverEffect: cosmetic; metrics
        }
        CampfireOptionKind::Smith => {
            if o.usable {
                let e = campfire::new_smith(g);
                vfx::add_to_effect_list(g, e);
            }
        }
        CampfireOptionKind::Lift => {
            if o.usable {
                let e = campfire::new_lift(g);
                vfx::add_to_effect_list(g, e);
            }
        }
        CampfireOptionKind::Toke => {
            if o.usable {
                let e = campfire::new_toke(g);
                vfx::add_to_effect_list(g, e);
            }
        }
        CampfireOptionKind::Dig => {
            let e = campfire::new_dig(g);
            vfx::add_to_effect_list(g, e);
        }
        CampfireOptionKind::Recall => {
            crate::cov!(g, crate::coverage::Cov::RecallChosen);
            let e = campfire::new_recall(g);
            vfx::add_to_effect_list(g, e);
        }
    }
}
