//! Java: com/megacrit/cardcrawl/actions/utility/DrawPileToHandAction.java   [CALLS(single)]
//!
//! Violence: up to `amount` random cards of `typeToCheck` (Attacks) from the draw pile into the
//! hand. The candidates are the draw pile's cards of that type, inserted into a new group with
//! `addToRandomSpot` on `cardRandomRng`; each pick shuffles that group on `shuffleRng`
//! (`CardGroup.shuffle()`) and takes its bottom card. With a full hand (10) the card goes to the
//! discard pile instead.

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::cards::card_group::{self, Pile};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ui_consts::ACTION_DUR_MED;
use crate::{rng, site};

/// The hand size that sends the card to the discard pile instead (the literal 10, :47).
const HAND_LIMIT: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct DrawPileToHandAction {
    pub base: ActionBase,
    /// `p` (`AbstractDungeon.player`, the field initialiser, :11).
    pub p: Creature,
    pub type_to_check: CardType,
}

impl DrawPileToHandAction {
    /// `new DrawPileToHandAction(amount, type)` (:14-19): `setValues(p, p, amount)`,
    /// CARD_MANIPULATION, `ACTION_DUR_MED`.
    pub fn new(amount: i32, ty: CardType) -> Self {
        let mut base = ActionBase::default();
        base.set_values(Some(Creature::Player), Some(Creature::Player), amount);
        base.action_type = Some(ActionType::CardManipulation);
        base.duration = ACTION_DUR_MED;
        DrawPileToHandAction {
            base,
            p: Creature::Player,
            type_to_check: ty,
        }
    }
}

/// `tmp.addToRandomSpot(c)` (J:cards/CardGroup.java:512-518) on the action's own group.
fn add_to_random_spot(g: &mut Game, tmp: &mut Vec<CardRef>, c: CardRef) {
    if tmp.is_empty() {
        tmp.push(c);
    } else {
        let i = rng!(
            g,
            CardRandomRng.random(tmp.len() as i32 - 1),
            site!("CardGroup#addToRandomSpot")
        );
        tmp.insert(i as usize, c);
    }
}

impl ActionClass for DrawPileToHandAction {
    const CLASS: &'static str = "actions.utility.DrawPileToHandAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("p", FieldType::Creature),
        FieldDecl::new("typeToCheck", FieldType::Enum),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:21-70): done on the first call.
    fn update(&mut self, g: &mut Game) {
        if self.base.duration == ACTION_DUR_MED {
            if g.player.draw.is_empty() {
                self.base.is_done = true;
                return;
            }
            // :29-35 `tmp` (the reusable scratch list: no allocation).
            let mut tmp = std::mem::take(&mut g.scratch.cards);
            tmp.clear();
            for i in 0..g.player.draw.len() {
                let c = g.player.draw[i];
                if g.cards[c].card_type() == self.type_to_check {
                    add_to_random_spot(g, &mut tmp, c);
                }
            }
            if tmp.is_empty() {
                g.scratch.cards = tmp;
                self.base.is_done = true;
                return;
            }
            for _ in 0..self.base.amount {
                if !tmp.is_empty() {
                    card_group::shuffle(g, &mut tmp);
                    // getBottomCard(), then tmp.removeCard(card)
                    let card = tmp.remove(0);
                    // Not Java (game::Tally, the preview's counters): a card of the type from a
                    // hidden spot.
                    g.tally.deck_to_hand[match self.type_to_check {
                        CardType::Attack => 0,
                        CardType::Skill => 1,
                        _ => 2,
                    }] += 1;
                    if g.player.hand.len() == HAND_LIMIT {
                        card_group::move_to_discard_pile(g, Pile::Draw, card);
                        // createHandIsFullDialog(): a ThoughtBubble (display)
                    } else {
                        // unhover, lighten, setAngle, draw scales, positions: display.
                        // drawPile.removeCard(card) (J:cards/CardGroup.java:176-185)
                        g.know.draw.remove(card); // not Java: crate::know
                        card_group::remove_card(&mut g.player.draw, card);
                        g.player.hand.push(card);
                        card_group::refresh_hand_layout(g);
                        card_group::apply_powers_hand(g);
                    }
                }
            }
            tmp.clear();
            g.scratch.cards = tmp;
            self.base.is_done = true;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.creature(Some(self.p)),
            Value::str(self.type_to_check.java_name()),
        ]
    }
}
