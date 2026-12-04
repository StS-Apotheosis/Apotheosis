//! Java: com/megacrit/cardcrawl/actions/animations/*.java (10 classes),
//! com/megacrit/cardcrawl/actions/IntentFlashAction.java,
//! com/megacrit/cardcrawl/actions/common/RelicAboveCreatureAction.java,
//! com/megacrit/cardcrawl/actions/utility/TextAboveCreatureAction.java,
//! com/megacrit/cardcrawl/actions/utility/ShakeScreenAction.java,
//! com/megacrit/cardcrawl/actions/utility/WaitAction.java,
//! com/megacrit/cardcrawl/actions/defect/AnimateOrbAction.java —
//! the census's 15 purely cosmetic action classes (`CALLS(cosmetic)`, DESIGN §4.6), and the
//! multi-character port's sixteenth, `AnimateOrbAction`: its `update()` calls
//! `player.triggerEvokeAnimation(i)` for its `orbCount` first slots, a sound and an
//! `effectsQueue` add in each orb class, and sets `isDone` (J:actions/defect/AnimateOrbAction.java:14-20;
//! the jar's census, tools/scaffold/calls.json, measured `cosmetic` on 951 instances with the orb
//! slots in the canonical state). The placeholder holds its queue slot exactly: one call, done,
//! as every Java instance (each of the four callers passes 1, and a player with `maxOrbs > 0`
//! has a slot 0 in combat, so `orbs.get(i)` never throws).
//!
//! They stay in the queue (queue contents are game logic: `UnceasingTop.onRefreshHand`, the
//! battle-end check, `clearPostCombatActions`), carry only their class, and finish on their
//! first call. How many calls they take in Java is unobservable, because nothing interleaves
//! with the combat inner loop (§4.4); the per-call audit checks on the jar that they never
//! change state.

/// One of the 16 cosmetic classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CosmeticClass {
    AnimateFastAttack,
    AnimateHop,
    AnimateJump,
    AnimateShake,
    AnimateSlowAttack,
    FastShake,
    SetAnimation,
    Shout,
    Talk,
    Vfx,
    IntentFlash,
    RelicAboveCreature,
    TextAboveCreature,
    ShakeScreen,
    Wait,
    AnimateOrb,
}

impl CosmeticClass {
    pub const ALL: [CosmeticClass; 16] = [
        CosmeticClass::AnimateFastAttack,
        CosmeticClass::AnimateHop,
        CosmeticClass::AnimateJump,
        CosmeticClass::AnimateShake,
        CosmeticClass::AnimateSlowAttack,
        CosmeticClass::FastShake,
        CosmeticClass::SetAnimation,
        CosmeticClass::Shout,
        CosmeticClass::Talk,
        CosmeticClass::Vfx,
        CosmeticClass::IntentFlash,
        CosmeticClass::RelicAboveCreature,
        CosmeticClass::TextAboveCreature,
        CosmeticClass::ShakeScreen,
        CosmeticClass::Wait,
        CosmeticClass::AnimateOrb,
    ];

    pub const fn java_class(self) -> &'static str {
        match self {
            CosmeticClass::AnimateFastAttack => "actions.animations.AnimateFastAttackAction",
            CosmeticClass::AnimateHop => "actions.animations.AnimateHopAction",
            CosmeticClass::AnimateJump => "actions.animations.AnimateJumpAction",
            CosmeticClass::AnimateShake => "actions.animations.AnimateShakeAction",
            CosmeticClass::AnimateSlowAttack => "actions.animations.AnimateSlowAttackAction",
            CosmeticClass::FastShake => "actions.animations.FastShakeAction",
            CosmeticClass::SetAnimation => "actions.animations.SetAnimationAction",
            CosmeticClass::Shout => "actions.animations.ShoutAction",
            CosmeticClass::Talk => "actions.animations.TalkAction",
            CosmeticClass::Vfx => "actions.animations.VFXAction",
            CosmeticClass::IntentFlash => "actions.IntentFlashAction",
            CosmeticClass::RelicAboveCreature => "actions.common.RelicAboveCreatureAction",
            CosmeticClass::TextAboveCreature => "actions.utility.TextAboveCreatureAction",
            CosmeticClass::ShakeScreen => "actions.utility.ShakeScreenAction",
            CosmeticClass::Wait => "actions.utility.WaitAction",
            CosmeticClass::AnimateOrb => "actions.defect.AnimateOrbAction",
        }
    }

    /// Whether FAST_MODE decides the presence of this placeholder (DESIGN §9.6 item 6: Wait,
    /// VFX, Talk, Shout; SFX is not cosmetic).
    pub const fn fast_dependent(self) -> bool {
        matches!(
            self,
            CosmeticClass::Wait | CosmeticClass::Vfx | CosmeticClass::Talk | CosmeticClass::Shout
        )
    }
}

/// A cosmetic placeholder in a queue: its class and whether its one call has run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CosmeticAction {
    pub class: CosmeticClass,
    pub is_done: bool,
}

impl CosmeticAction {
    pub fn new(class: CosmeticClass) -> Self {
        CosmeticAction {
            class,
            is_done: false,
        }
    }

    /// The one call: no logic, done.
    pub fn update(&mut self) {
        self.is_done = true;
    }
}
