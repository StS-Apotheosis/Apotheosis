//! Java: com/megacrit/cardcrawl/actions/common/MakeTempCardInDrawPileAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, TICK};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::{ACTION_DUR_FAST, HEIGHT, WIDTH};
use crate::vfx::card_manip::{has_master_reality_power, show_card_and_add_to_draw_pile_effect};
use crate::vfx::{self};

#[derive(Clone, Debug, PartialEq)]
pub struct MakeTempCardInDrawPileAction {
    pub base: ActionBase,
    /// The template: an arena card object only this action holds (its caller made it, e.g.
    /// `new Wound()`); each created card is a copy of it.
    pub card_to_make: CardRef,
    pub random_spot: bool,
    pub auto_position: bool,
    pub to_bottom: bool,
    /// Where the effects show the new cards: display only, but declared (a plain float the
    /// oracle dumps).
    pub x: f32,
    pub y: f32,
}

impl MakeTempCardInDrawPileAction {
    /// `new MakeTempCardInDrawPileAction(card, amount, randomSpot, autoPosition, toBottom)`
    /// (:33-35) → the seven-argument form (:19-31) at the screen centre (`Settings.WIDTH / 2.0F`,
    /// `Settings.HEIGHT / 2.0F`). `setValues(target, source, amount)` with the null base fields
    /// (its `duration = 0.5F` is overwritten), `CARD_MANIPULATION`, and `startDuration =
    /// duration =` `ACTION_DUR_FAST` (FAST_MODE). `UnlockTracker.markCardAsSeen` is profile
    /// bookkeeping.
    pub fn new(
        card: CardRef,
        amount: i32,
        random_spot: bool,
        auto_position: bool,
        to_bottom: bool,
    ) -> Self {
        let mut base = ActionBase::default();
        base.set_values(base.target, base.source, amount);
        base.action_type = Some(ActionType::CardManipulation);
        // FAST_MODE: Settings.ACTION_DUR_FAST
        base.start_duration = ACTION_DUR_FAST;
        base.duration = base.start_duration;
        MakeTempCardInDrawPileAction {
            base,
            card_to_make: card,
            random_spot,
            auto_position,
            to_bottom,
            x: WIDTH as f32 / 2.0,
            y: HEIGHT as f32 / 2.0,
        }
    }

    /// `new MakeTempCardInDrawPileAction(card, amount, shuffleInto, autoPosition)` (:37-39):
    /// `toBottom` false.
    pub fn new4(card: CardRef, amount: i32, shuffle_into: bool, auto_position: bool) -> Self {
        Self::new(card, amount, shuffle_into, auto_position, false)
    }
}

impl ActionClass for MakeTempCardInDrawPileAction {
    const CLASS: &'static str = "actions.common.MakeTempCardInDrawPileAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("cardToMake", FieldType::Card),
        FieldDecl::new("randomSpot", FieldType::Bool),
        FieldDecl::new("autoPosition", FieldType::Bool),
        FieldDecl::new("toBottom", FieldType::Bool),
        FieldDecl::new("x", FieldType::Float),
        FieldDecl::new("y", FieldType::Float),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:41-68): on the first call one `ShowCardAndAddToDrawPileEffect` per card into
    /// `effectList`, each made from a new stat-equivalent copy of `cardToMake` (upgraded under
    /// MasterRealityPower); below six cards the effect puts its own copy of that copy into the
    /// draw pile, from six on the copy itself. Then the extra `duration -= delta` before
    /// `tickDuration`.
    fn update(&mut self, g: &mut Game) {
        // Not Java (docs/PORTING.md step 7): a card of an unported class is not made; the
        // episode stops naming it (`content_gate`). For a ported class a pure test.
        if !abstract_card::content_gate(g, g.cards[self.card_to_make].id) {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == self.base.start_duration {
            if self.base.amount < 6 {
                for _ in 0..self.base.amount {
                    let mut c = abstract_card::make_stat_equivalent_copy_in(
                        g,
                        CardAt::Arena(self.card_to_make),
                    );
                    let ty = c.card_type();
                    if ty != CardType::Curse
                        && ty != CardType::Status
                        && has_master_reality_power(g)
                    {
                        // :47-49 c.upgrade()
                        abstract_card::upgrade_in(g, CardAt::Value(&mut c));
                    }
                    // `c` itself is dropped: the effect inserts its own copy.
                    let e = show_card_and_add_to_draw_pile_effect::new(
                        g,
                        &mut c,
                        self.random_spot,
                        self.auto_position,
                        self.to_bottom,
                    );
                    vfx::add_to_effect_list(g, e);
                }
            } else {
                for _ in 0..self.base.amount {
                    let c = abstract_card::make_stat_equivalent_copy_in(
                        g,
                        CardAt::Arena(self.card_to_make),
                    );
                    let c = g.cards.push(c);
                    let ty = g.cards[c].card_type();
                    if ty != CardType::Curse
                        && ty != CardType::Status
                        && has_master_reality_power(g)
                    {
                        // :56-58 c.upgrade()
                        abstract_card::upgrade_in(g, CardAt::Arena(c));
                    }
                    let e = show_card_and_add_to_draw_pile_effect::new_placed(
                        g,
                        c,
                        self.random_spot,
                        self.to_bottom,
                    );
                    vfx::add_to_effect_list(g, e);
                }
            }
            self.base.duration -= TICK;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card(self.card_to_make),
            Value::Bool(self.random_spot),
            Value::Bool(self.auto_position),
            Value::Bool(self.to_bottom),
            Value::f32(self.x),
            Value::f32(self.y),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card_to_make);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/MakeTempCardInDrawPileAction.java and
    //! J:vfx/cardManip/ShowCardAndAddToDrawPileEffect.java): the constructor's fields, the two
    //! effect constructors (which object goes into the draw pile, below six cards and from six
    //! on) and the placements (top, bottom, random spot), and the two-call duration at `TICK`.

    use super::*;
    use crate::actions::Action;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;
    use crate::vfx::Effect;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    fn template(g: &mut Game) -> CardRef {
        let t = make_copy(CardId::Wound, &mut g.ids);
        g.cards.push(t)
    }

    /// The new effects of `a`'s first call: (the card each holds, its randomSpot).
    fn run(g: &mut Game, a: MakeTempCardInDrawPileAction) -> Vec<(CardRef, bool, bool)> {
        let before = g.fx.list.len();
        let mut a = Action::MakeTempCardInDrawPile(a);
        a.update(g);
        assert!(!a.is_done());
        a.update(g);
        assert!(a.is_done());
        g.fx.list[before..]
            .iter()
            .map(|e| match *e {
                Effect::ShowCardAndAddToDrawPile {
                    card,
                    random_spot,
                    card_offset,
                } => (card, random_spot, card_offset),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn constructor_values() {
        let a = MakeTempCardInDrawPileAction::new(CardRef(0), 2, true, true, false);
        assert_eq!(a.base.action_type, Some(ActionType::CardManipulation));
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (2, None, None)
        );
        assert_eq!(a.base.duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!(a.base.start_duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!((a.x, a.y), (640.0, 360.0));
        let b = MakeTempCardInDrawPileAction::new4(CardRef(0), 1, false, true);
        assert_eq!(
            (b.random_spot, b.auto_position, b.to_bottom),
            (false, true, false)
        );
    }

    /// Below six cards (:44-52 → the effect's :20-49): each effect holds the card it put into
    /// the draw pile, a new object that is neither the template nor any other effect's card.
    #[test]
    fn below_six_the_effect_inserts_its_own_copy() {
        for (random_spot, to_bottom) in [(false, false), (false, true), (true, false)] {
            let mut g = game();
            let t = template(&mut g);
            let draw_before = g.player.draw.clone();
            let made = run(
                &mut g,
                MakeTempCardInDrawPileAction::new(t, 2, random_spot, true, to_bottom),
            );
            assert_eq!(made.len(), 2);
            assert_eq!(g.player.draw.len(), draw_before.len() + 2);
            for &(card, rs, offset) in &made {
                assert!(card != t && g.player.draw.contains(&card));
                assert_eq!(g.cards[card].id, CardId::Wound);
                assert_eq!((rs, offset), (random_spot, true));
            }
            if to_bottom {
                assert_eq!(g.player.draw[..2], [made[1].0, made[0].0]);
            } else if !random_spot {
                assert_eq!(g.player.draw[draw_before.len()..], [made[0].0, made[1].0]);
            }
        }
    }

    /// From six cards (:53-62 → the effect's :59-75): the action's copy goes into the draw pile
    /// and the effect holds a further copy that no pile has; `cardOffset` stays false.
    #[test]
    fn from_six_the_copy_itself_goes_in_and_the_effect_holds_another() {
        let mut g = game();
        let t = template(&mut g);
        let draw_before = g.player.draw.len();
        let made = run(
            &mut g,
            MakeTempCardInDrawPileAction::new(t, 6, false, true, false),
        );
        assert_eq!(made.len(), 6);
        assert_eq!(g.player.draw.len(), draw_before + 6);
        for &(card, _, offset) in &made {
            assert!(!offset);
            assert!(!g.player.draw.contains(&card) && card != t);
            assert_eq!(g.cards[card].id, CardId::Wound);
        }
    }
}
