//! The `act_deck` table (schema 1.22; docs/research/2026-10-16-option-xattn-design.md §2.1 as
//! amended on 2026-10-16): per legal SELECT_CARD or CHOOSE_OPTION action of a CARD_REWARD, SHOP,
//! DECK_SELECT or BOSS_RELIC decision (v1's scope), one row per atomic effect on the master deck,
//! the relics or the max HP, sorted by slot. The game knowledge is the engine's
//! ([`sts_engine::deck_effect`]: the atoms, the obtain rules, the lone-action chain; the relics'
//! `onEquip` table); this module reads the decision's public rows and hands each action to it.
//! Past 64 rows whole actions are dropped, never a row of one, and counted in
//! `scalars.obs_overflow` ([`write`]).
//!
//! What it reads, all public: the card rows the SELECT_CARD actions address and the option rows
//! the CHOOSE_OPTION actions choose, as the encoder wrote them (`cards`, `cards_b`, `options`);
//! the select block's opener and purpose (`scalars`); the master deck (with the bottle marks) and
//! the relics with their counters, the max HP ([`PublicView`]); the Designer's chosen service. The
//! actions:
//! - CARD_REWARD: a card's SELECT_CARD obtains it (ADD_CARD; an egg's upgrade, Omamori and
//!   Darkstone Periapt as the engine says); the Singing Bowl's CHOOSE_OPTION is its max HP;
//! - SHOP (the screen): a card slot's SELECT_CARD obtains the card; a SHOP_RELIC obtains the
//!   relic (ADD_RELIC and its `onEquip`'s rows); the SHOP_PURGE opens the purge grid
//!   (DEFERRED_REMOVE, or the removal itself when the grid would show one row); the merchant and
//!   the potions none;
//! - DECK_SELECT: a pick of the grid, by its purpose: UPGRADE upgrades the card, REMOVE removes
//!   it (Bonfire Spirits' offering with its reward, the Designer's full service with its random
//!   upgrade: the two grids whose opener adds to the removal), DUPLICATE obtains a copy; the
//!   picks the env then applies itself (a multi-pick grid down to one row) follow. TRANSFORM and
//!   every other purpose (CHOOSE: Neow's two-card grids, the Drug Dealer's, the Duplicator's, Back
//!   to Basics', A Note for Yourself's, The Library's) write no row in v1;
//! - BOSS_RELIC: the relic (ADD_RELIC and its `onEquip`'s rows).

use super::view::{
    OPTION_KIND_BOSS_RELIC, OPTION_KIND_SHOP_PURGE, OPTION_KIND_SHOP_RELIC,
    OPTION_KIND_SINGING_BOWL, PublicView,
};
use crate::buffers::ObsRow;
use crate::layout::{CARD_ROWS, CHOOSE_OPTION_BASE, MAX_HAND, OPTION_ROWS, SELECT_CARD_BASE};
use crate::schema::{
    ACT_DECK_COLS, ACT_DECK_ROWS, CARD_B_COLS, CARD_COLS, Loc, OPTION_COLS, SelectPurpose,
    SelectSourceKind, ad, cb, cc, oc, sc,
};
use sts_engine::deck_effect::{
    Candidates, Change, DeckCard, DeckCtx, Effect, Pick, purgeable_unbottled,
};
use sts_engine::generated::ids::{CardId, EventId, RelicId};
use sts_engine::settle::DecisionKind as EngineKind;

/// The public state the rows read, rebuilt per decision (no allocation once warm).
#[derive(Clone, Debug, Default)]
pub struct ActDeckScratch {
    deck: Vec<DeckCard>,
    relics: Vec<(RelicId, i32)>,
}

impl ActDeckScratch {
    pub fn new() -> ActDeckScratch {
        ActDeckScratch {
            deck: Vec::with_capacity(64),
            relics: Vec::with_capacity(32),
        }
    }

    /// The public deck state of `v` (the master deck, the relics with their counters, the max HP), read into these
    /// buffers.
    pub fn read(&mut self, v: &PublicView<'_>) -> DeckCtx<'_> {
        v.deck().sorted_keys(&mut self.deck, |c| DeckCard {
            id: c.id,
            upgrades: c.upgrades,
            bottled: c.bottled,
        });
        self.relics.clear();
        self.relics.extend(v.relics().map(|r| (r.id, r.counter)));
        DeckCtx {
            deck: &self.deck,
            relics: &self.relics,
            max_hp: v.player().max_hp,
        }
    }
}

/// The decision kinds v1 writes rows at.
pub fn writes_at(kind: EngineKind) -> bool {
    matches!(
        kind,
        EngineKind::CardReward | EngineKind::Shop | EngineKind::DeckSelect | EngineKind::BossRelic
    )
}

/// The legality the rows follow (the encoder's `EncodeExtra`).
#[derive(Clone, Copy)]
pub struct Legal<'a> {
    pub selectable: &'a [bool; CARD_ROWS],
    pub option_enabled: &'a [bool; OPTION_ROWS],
}

/// An id column's value (id + 1, 0 none) as the id.
fn card_of(code: i16) -> Option<CardId> {
    usize::try_from(code - 1).ok().and_then(CardId::from_index)
}

fn relic_of(code: i16) -> Option<RelicId> {
    usize::try_from(code - 1).ok().and_then(RelicId::from_index)
}

/// Writes `act_deck` (zeroed by the encoder) for a decision of `kind` ([`writes_at`]) whose
/// `cards`, `cards_b`, `options` and `scalars` are written; returns the rows that did not fit
/// (the encoder adds them to `scalars.obs_overflow`). Past [`ACT_DECK_ROWS`] whole actions are
/// dropped, never a row of one: the table holds the rows of a prefix of the actions in slot order.
pub fn write(
    v: &PublicView<'_>,
    kind: EngineKind,
    s: &mut ActDeckScratch,
    obs: &mut ObsRow<'_>,
    legal: Legal<'_>,
) -> i32 {
    let ctx = s.read(v);
    let mut out = Rows::default();
    if kind == EngineKind::DeckSelect {
        let pick = grid_pick(v, obs);
        for r in 0..CARD_ROWS {
            if !legal.selectable[r] {
                continue;
            }
            let Some(pick) = pick else { break };
            let a = &obs.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
            let Some(card) = card_of(a[cc::CARD_ID]) else {
                continue;
            };
            let upgrades = a[cc::UPGRADES] as i32;
            let mut e = Effect::new(&ctx);
            e.pick(pick, card, upgrades);
            // The picks the env then applies itself: the grid's other unpicked rows, when they are
            // one card and picks are left. This rests on no v1 deck grid having a legal cancel:
            // `reopen::noop_cancel` masks every cancellable one's (its debug assertion guards a
            // new one), and the others have none (J:relics/EmptyCage.java:46,
            // J:events/shrines/Bonfire.java:86, J:events/shrines/Designer.java:253,
            // J:relics/DollysMirror.java:32).
            let x = &obs.scalars;
            let left = (x[sc::SEL_MAX] - x[sc::SEL_PICKED] - 1).max(0) as usize;
            if left > 0 {
                let mut rest = Candidates::default();
                for q in MAX_HAND..CARD_ROWS {
                    let b = &obs.cards[q * CARD_COLS..(q + 1) * CARD_COLS];
                    let picked = obs.cards_b[q * CARD_B_COLS + cb::SELECTED] != 0;
                    if b[cc::LOC] != Loc::Grid as i16 || picked {
                        continue;
                    }
                    let n = b[cc::COUNT] as usize - (q == r) as usize;
                    if let Some(c) = card_of(b[cc::CARD_ID]) {
                        rest.add(c, b[cc::UPGRADES] as i32, n);
                    }
                }
                if let Some((c, u)) = rest.key.filter(|_| rest.same) {
                    for _ in 0..left.min(rest.n) {
                        e.pick(pick, c, u);
                    }
                }
            }
            out.push(SELECT_CARD_BASE as usize + r, &e);
        }
    } else {
        for r in 0..CARD_ROWS {
            if !legal.selectable[r] {
                continue;
            }
            let a = &obs.cards[r * CARD_COLS..(r + 1) * CARD_COLS];
            let offer =
                a[cc::LOC] == Loc::OfferReward as i16 || a[cc::LOC] == Loc::OfferShop as i16;
            let Some(card) = card_of(a[cc::CARD_ID]).filter(|_| offer) else {
                continue;
            };
            let mut e = Effect::new(&ctx);
            e.obtain(card, a[cc::UPGRADES] as i32);
            out.push(SELECT_CARD_BASE as usize + r, &e);
        }
        for i in 0..OPTION_ROWS {
            if !legal.option_enabled[i] {
                continue;
            }
            let o = &obs.options[i * OPTION_COLS..(i + 1) * OPTION_COLS];
            let mut e = Effect::new(&ctx);
            match o[oc::KIND] as i32 {
                OPTION_KIND_BOSS_RELIC | OPTION_KIND_SHOP_RELIC => {
                    if let Some(r) = relic_of(o[oc::CONTENT_ID]) {
                        e.relic(r);
                    }
                }
                // The purge grid (`ShopScreen.purgeCard`: the purgeable cards not in a bottle, the
                // cancel the env masks).
                OPTION_KIND_SHOP_PURGE => {
                    e.open_grid(ctx.candidates(purgeable_unbottled), 1, false, Pick::Remove)
                }
                // The Singing Bowl's max HP (`p0`).
                OPTION_KIND_SINGING_BOWL => e.max_hp(o[oc::P0] as i32),
                _ => {}
            }
            out.push(CHOOSE_OPTION_BASE as usize + i, &e);
        }
    }
    for (k, row) in out.rows[..out.n].iter().enumerate() {
        obs.act_deck[k * ACT_DECK_COLS..(k + 1) * ACT_DECK_COLS].copy_from_slice(row);
    }
    out.dropped as i32
}

/// What a pick of the open deck grid does (module docs): `None` for a grid v1 writes no row for.
fn grid_pick(v: &PublicView<'_>, obs: &ObsRow<'_>) -> Option<Pick> {
    let x = &obs.scalars;
    let opener = (x[sc::SEL_SOURCE_KIND] == SelectSourceKind::Event as i32)
        .then(|| usize::try_from(x[sc::SEL_SOURCE_ID] - 1).ok())
        .flatten()
        .and_then(EventId::from_index);
    match x[sc::SEL_PURPOSE] {
        p if p == SelectPurpose::Upgrade as i32 => Some(Pick::Upgrade),
        p if p == SelectPurpose::Remove as i32 => Some(match opener {
            Some(EventId::BonfireElementals) => Pick::BonfireOffer,
            Some(EventId::Designer) if v.designer_choice() == Some("REMOVE_AND_UPGRADE") => {
                Pick::RemoveAndUpgrade
            }
            _ => Pick::Remove,
        }),
        p if p == SelectPurpose::Duplicate as i32 => Some(Pick::Duplicate),
        _ => None,
    }
}

/// The rows so far, and the rows of the actions dropped.
struct Rows {
    rows: [[i16; ACT_DECK_COLS]; ACT_DECK_ROWS],
    n: usize,
    dropped: usize,
}

impl Default for Rows {
    fn default() -> Self {
        Rows {
            rows: [[0; ACT_DECK_COLS]; ACT_DECK_ROWS],
            n: 0,
            dropped: 0,
        }
    }
}

impl Rows {
    /// The action's atoms as rows: all of them, or none (counted as dropped) once an action's
    /// rows do not fit, and every later action's too.
    fn push(&mut self, slot: usize, e: &Effect<'_>) {
        let k = e
            .atoms()
            .iter()
            .filter(|a| a.change != Change::None)
            .count();
        if self.dropped > 0 || e.dropped > 0 || self.n + k > self.rows.len() {
            self.dropped += k + e.dropped;
            return;
        }
        let code = |i: usize| i as i16 + 1;
        for a in e.atoms() {
            if a.change == Change::None {
                continue;
            }
            let mut r = [0i16; ACT_DECK_COLS];
            r[ad::SLOT] = slot as i16;
            r[ad::CHANGE] = a.change as i16;
            if let Some((c, u)) = a.card {
                r[ad::CARD_ID] = code(c.index());
                r[ad::UPGRADES] = super::encode::sat16(u);
            }
            r[ad::RELIC_ID] = a.relic.map_or(0, |x| code(x.index()));
            r[ad::MAX_HP_DELTA] = super::encode::sat16(a.max_hp);
            r[ad::ENC_ID] = a.enc.map_or(0, |x| code(x.index()));
            r[ad::P_PERMILLE] = super::encode::sat16(a.p_permille);
            self.rows[self.n] = r;
            self.n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sts_engine::generated::ids::CardId;

    #[test]
    fn whole_actions_are_dropped_past_the_table() {
        // Four actions of 16 rows fill the 64; the fifth and every later one are dropped whole,
        // their rows counted.
        let deck = [];
        let ctx = DeckCtx {
            deck: &deck,
            relics: &[],
            max_hp: 80,
        };
        let mut out = Rows::default();
        for slot in 0..6 {
            let mut e = Effect::new(&ctx);
            let n = if slot == 5 { 1 } else { 16 };
            for _ in 0..n {
                e.obtain(CardId::Anger, 0);
            }
            out.push(SELECT_CARD_BASE as usize + slot, &e);
        }
        assert_eq!((out.n, out.dropped), (64, 17));
        assert_eq!(out.rows[63][ad::SLOT], SELECT_CARD_BASE as i16 + 3);
    }
}
