//! Java: com/megacrit/cardcrawl/vfx/ObtainKeyEffect.java — a key's arrival in the top panel
//! (behind the final act): a PROCESS effect in `topLevelEffects` whose completion sets the key
//! (`Settings.hasRubyKey`, `hasEmeraldKey`, `hasSapphireKey`; `Game::final_act`). Its 0.33 s
//! countdown runs one literal `update()` per effects stage at `TICK` (DESIGN §4.7: Q waits for it,
//! so no decision sees it pending; the oracle's `Canon.LOGIC_EFFECTS` names it PROCESS). The
//! image, position, colour, scale, rotation and sound are display.

use crate::actions::TICK;
use crate::cov;
use crate::coverage::Cov;
use crate::game::Game;
use crate::vfx::Effect;

/// `ObtainKeyEffect.KeyColor` (:82-86).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyColor {
    Red,
    Green,
    Blue,
}

impl KeyColor {
    /// The enum constant's name (canonical `enum` fields).
    pub const fn java_name(self) -> &'static str {
        match self {
            KeyColor::Red => "RED",
            KeyColor::Green => "GREEN",
            KeyColor::Blue => "BLUE",
        }
    }
}

/// `ObtainKeyEffect`'s `duration = 0.33F` (:31).
pub const DURATION: f32 = 0.33;

/// `new ObtainKeyEffect(keyColor)` (:18-38): `duration = startingDuration = 0.33F`; the image,
/// position and colour are display.
pub fn new(key: KeyColor) -> Effect {
    Effect::ObtainKey {
        duration: DURATION.to_bits(),
        key,
    }
}

/// `update()` (:40-66), one call at the harness tick; true when `isDone`: once `duration < 0`,
/// `isDone`, `duration = 0` and the key's flag is set (the sound, image and colour are display).
pub fn update(g: &mut Game, duration: &mut u32, key: KeyColor) -> bool {
    let d = f32::from_bits(*duration) - TICK;
    *duration = d.to_bits();
    if d < 0.0 {
        *duration = 0.0f32.to_bits();
        match key {
            KeyColor::Red => {
                cov!(g, Cov::RubyKeyObtained);
                g.final_act.ruby = true;
            }
            KeyColor::Green => {
                cov!(g, Cov::EmeraldKeyObtained);
                g.final_act.emerald = true;
            }
            KeyColor::Blue => {
                cov!(g, Cov::SapphireKeyObtained);
                g.final_act.sapphire = true;
            }
        }
        return true;
    }
    // the colour, scale and rotation interpolations: display
    false
}
