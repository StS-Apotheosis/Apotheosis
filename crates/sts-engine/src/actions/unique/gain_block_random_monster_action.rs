//! Java: com/megacrit/cardcrawl/actions/unique/GainBlockRandomMonsterAction.java
//! [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::fields::FieldDecl;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::rng;
use crate::site;

/// The constructor's and the first-call guard's literal 0.5F (:12, :20).
const DURATION: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub struct GainBlockRandomMonsterAction {
    pub base: ActionBase,
}

impl GainBlockRandomMonsterAction {
    /// `new GainBlockRandomMonsterAction(source, amount)` (:11-16): duration 0.5, `source`,
    /// `amount`, `actionType` BLOCK; the target is chosen in `update()`.
    pub fn new(source: Creature, amount: i32) -> Self {
        let base = ActionBase {
            duration: DURATION,
            source: Some(source),
            amount,
            action_type: Some(ActionType::Block),
            ..ActionBase::default()
        };
        GainBlockRandomMonsterAction { base }
    }
}

impl ActionClass for GainBlockRandomMonsterAction {
    const CLASS: &'static str = "actions.unique.GainBlockRandomMonsterAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:18-42). On the first call the candidates are the listed monsters other than
    /// the source whose `intent` is not ESCAPE and that are not dying (dead and escaped ones stay
    /// in the list, so the escape intent and `isDying` are what exclude them); one is drawn with
    /// `aiRng.random(size - 1)`, else the target is the source itself. The target gains the block
    /// (`addBlock`; the FlashAtkImgEffect is cosmetic). Java copies the candidates into a list;
    /// the port counts them and takes the drawn one in list order (the same pick, without
    /// allocating).
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == DURATION {
            let source = self.base.source;
            // Not Java (`crate::world`): the other monsters' intents read below, where a world
            // may have sampled one (a group that records beliefs: under Runic Dome).
            if g.mons.hidden {
                let mut mi = 0;
                while let Some(m) = g.mons.ref_at(mi) {
                    mi += 1;
                    if Some(Creature::Monster(m)) != source {
                        crate::world::mark_move_read(g, m);
                    }
                }
            }
            let valid = |m: &crate::monsters::Monster| {
                Some(Creature::Monster(m.r)) != source
                    && m.intent != Intent::Escape
                    && !m.c.is_dying
            };
            let n = g.mons.list.iter().filter(|m| valid(m)).count() as i32;
            if n != 0 {
                let i = rng!(
                    g,
                    AiRng.random(n - 1),
                    site!("GainBlockRandomMonsterAction#update")
                );
                let m = g
                    .mons
                    .list
                    .iter()
                    .filter(|m| valid(m))
                    .nth(i as usize)
                    .expect("the draw is within the candidates")
                    .r;
                self.base.target = Some(Creature::Monster(m));
            } else {
                self.base.target = source;
            }
            if let Some(t) = self.base.target {
                creature::add_block(g, t, self.base.amount);
            }
        }
        self.base.tick_duration();
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/unique/GainBlockRandomMonsterAction.java:18-42): the candidate filter.
    //! Gremlin Gang reaches the draw and the fallback to the source in lockstep; an ESCAPE intent
    //! among the candidates needs an escaping gremlin, which Act 1 never has.

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultists3);
        start_combat(&spec, TraceOpts::NONE).unwrap()
    }

    /// Only the third Cultist qualifies (the first is the source, the second has the ESCAPE
    /// intent): the one draw picks it, whatever it draws.
    #[test]
    fn the_source_escapers_and_the_dying_are_left_out() {
        let mut g = game();
        let [a, b, c] = [0, 1, 2].map(|k| g.mons.list[k].r);
        g.mons.get_mut(b).intent = Intent::Escape;
        let counter = g.rng.ai.counter;
        let mut act = GainBlockRandomMonsterAction::new(Creature::Monster(a), 7);
        act.update(&mut g);
        assert_eq!(g.rng.ai.counter, counter + 1);
        assert_eq!(act.base.target, Some(Creature::Monster(c)));
        assert_eq!(g.mons.get(c).c.block, 7);
        assert_eq!((g.mons.get(a).c.block, g.mons.get(b).c.block), (0, 0));
        assert!(!act.base.is_done);
    }

    /// No candidate (the others dying or escaping): no draw, the source gains the block.
    #[test]
    fn alone_the_source_blocks_itself() {
        let mut g = game();
        let [a, b, c] = [0, 1, 2].map(|k| g.mons.list[k].r);
        g.mons.get_mut(b).c.is_dying = true;
        g.mons.get_mut(c).intent = Intent::Escape;
        let counter = g.rng.ai.counter;
        let mut act = GainBlockRandomMonsterAction::new(Creature::Monster(a), 7);
        act.update(&mut g);
        assert_eq!(g.rng.ai.counter, counter);
        assert_eq!(act.base.target, Some(Creature::Monster(a)));
        assert_eq!(g.mons.get(a).c.block, 7);
    }
}
