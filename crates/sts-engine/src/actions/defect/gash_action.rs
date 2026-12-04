//! Java: com/megacrit/cardcrawl/actions/defect/GashAction.java   [CALLS(single)]

use crate::actions::{ActionBase, ActionClass, Calls, LeafActionClass};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::ids::CardId;

/// `GashAction` (a leaf action: `Action::Gash`).
#[derive(Clone, Debug, PartialEq)]
pub struct GashAction {
    pub base: ActionBase,
    /// `AbstractCard card` (:9).
    pub card: Option<CardRef>,
}

impl GashAction {
    /// `new GashAction(card, amount)` (:11-14). `setValues` is never called: `target`,
    /// `source`, `actionType` stay null and the durations 0.
    pub fn new(card: CardRef, amount: i32) -> Self {
        GashAction {
            base: ActionBase {
                amount,
                ..ActionBase::default()
            },
            card: Some(card),
        }
    }

    /// One enhanced-for over a pile's group (:21-26, :28-33, :35-40): every `Claw` in it
    /// (`c instanceof Claw`: the class registered under `CardId::Gash`) gains `amount` base
    /// damage, then runs its `applyPowers`.
    fn bump_claws(g: &mut Game, amount: i32, pile: fn(&Game) -> &[CardRef]) {
        let mut i = 0;
        while i < pile(g).len() {
            let len = pile(g).len();
            let c = pile(g)[i];
            if g.cards[c].id == CardId::Gash {
                g.cards[c].base_damage = g.cards[c].base_damage.wrapping_add(amount);
                abstract_card::apply_powers(g, c);
            }
            i += 1;
            crate::cme_guard!(len, pile(g).len(), i);
        }
    }
}

impl LeafActionClass for GashAction {
    /// Ported in full: it changes card values only (no action, power or card made).
    const PORTED: bool = true;
}

impl ActionClass for GashAction {
    const CLASS: &'static str = "actions.defect.GashAction";
    /// The jar's census (tools/scaffold/calls.json): measured on 91 instances.
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("card", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-43).
    fn update(&mut self, g: &mut Game) {
        let amount = self.base.amount;
        let card = self
            .card
            .expect("GashAction's card is set by its constructor");
        // :18-19, the played Claw itself (in limbo or `cardInUse`, in no pile below)
        g.cards[card].base_damage = g.cards[card].base_damage.wrapping_add(amount);
        abstract_card::apply_powers(g, card);
        // :21-26 discard, :28-33 draw, :35-40 hand, in that order
        Self::bump_claws(g, amount, |g| &g.player.discard);
        Self::bump_claws(g, amount, |g| &g.player.draw);
        Self::bump_claws(g, amount, |g| &g.player.hand);
        self.base.is_done = true;
    }

    /// The values of `FIELDS`, in order.
    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card_opt(self.card)]
    }

    /// The card objects the action holds, in `FIELDS` order.
    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        if let Some(c) = self.card {
            v(c);
        }
    }
}
