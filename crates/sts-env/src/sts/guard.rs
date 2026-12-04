//! The `hand_dmg` guard (M1 plan TE-4, Decision 12; departs from DESIGN §7.5, which asserts the
//! canonical state hash per call): `hand_dmg` runs the literal `calculateCardDamage` on
//! `&mut Game` and must leave the game exactly as it found it.
//!
//! - Under `cfg(debug_assertions)` (tests and the `opt` profile), every `hand_dmg` call takes a
//!   [`HandDmgGuard`] snapshot before and compares after: the card arena, the multi-damage arrays,
//!   the power arena and the relics (`clone_from` into buffers reserved once, so steady state
//!   allocates nothing), plus
//!   the player's and monsters' scalars, the pile and queue lengths, the relic classes' statics
//!   (`Game::relic_statics`, which the canonical dump leaves out) and the RNG bundle.
//! - The full canonical-hash comparison (about 150 µs and allocating) runs only when the game
//!   config sets `debug_hand_dmg_hash` (tests).

use sts_engine::Game;
use sts_engine::canonical::dump::{OrphanRegistry, dump};
use sts_engine::canonical::json::fnv1a64;
use sts_engine::cards::Card;
use sts_engine::damage_arrays::DamageArrays;
use sts_engine::powers::Power;
use sts_engine::relics::{Relic, RelicStatics};
use sts_engine::rng::RngBundle;

/// Per-monster scalars kept inline (monsters past this many are compared through the arenas and
/// the counts only).
const MONSTERS: usize = 8;

/// Scalars of the game a `calculateCardDamage` call must not change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Scalars {
    player: [i32; 6],
    piles: [usize; 6],
    queues: [usize; 5],
    mons: usize,
    monster: [[i32; 4]; MONSTERS],
    turn: i32,
    passes: u64,
    /// Not in the canonical dump, so the hash check does not see them.
    relic_statics: RelicStatics,
}

fn scalars(g: &Game) -> Scalars {
    let p = &g.player;
    let mut s = Scalars {
        player: [
            p.c.hp,
            p.c.max_hp,
            p.c.block,
            p.energy,
            p.c.powers.len() as i32,
            p.relics.len() as i32,
        ],
        piles: [
            p.hand.len(),
            p.draw.len(),
            p.discard.len(),
            p.exhaust.len(),
            p.limbo.len(),
            p.master_deck.len(),
        ],
        queues: [
            g.am.actions.len(),
            g.am.pre_turn_actions.len(),
            g.am.card_queue.len(),
            g.am.monster_queue.len(),
            g.am.cards_played_this_turn.len(),
        ],
        mons: g.mons.list.len(),
        monster: [[0; 4]; MONSTERS],
        turn: g.am.turn,
        passes: g.passes,
        relic_statics: g.relic_statics,
    };
    for (k, m) in g.mons.list.iter().take(MONSTERS).enumerate() {
        s.monster[k] = [m.c.hp, m.c.block, m.intent_dmg, m.c.powers.len() as i32];
    }
    s
}

/// A snapshot of what `hand_dmg` must restore (module docs). Buffers are reused across calls.
#[derive(Clone, Debug)]
pub struct HandDmgGuard {
    cards: Vec<Card>,
    damage_arrays: Vec<i32>,
    powers: Vec<Power>,
    relics: Vec<Relic>,
    rng: Option<RngBundle>,
    scalars: Scalars,
    /// The canonical state hash before the call, when the hash check is on.
    hash: Option<u64>,
    /// How many compares ran (tests pin that every `hand_dmg` call is checked).
    checks: u64,
}

impl Default for HandDmgGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl HandDmgGuard {
    pub fn new() -> HandDmgGuard {
        HandDmgGuard {
            cards: Vec::with_capacity(128),
            damage_arrays: Vec::with_capacity(DamageArrays::RESERVE),
            powers: Vec::with_capacity(64),
            relics: Vec::with_capacity(8),
            rng: None,
            scalars: Scalars::default(),
            hash: None,
            checks: 0,
        }
    }

    /// How many compares [`HandDmgGuard::check`] has run.
    pub fn checks(&self) -> u64 {
        self.checks
    }

    /// The canonical state hash (the canonical dump through a fresh orphan registry).
    pub fn state_hash(g: &Game) -> u64 {
        fnv1a64(
            dump(g, &mut OrphanRegistry::new())
                .to_canonical()
                .as_bytes(),
        )
    }

    /// Takes the snapshot before a `hand_dmg` call; with `hash`, also the canonical hash.
    pub fn snapshot(&mut self, g: &Game, hash: bool) {
        self.cards.clone_from(&g.cards.slots);
        self.damage_arrays.clear();
        self.damage_arrays
            .extend_from_slice(g.damage_arrays.as_raw());
        self.powers.clone_from(&g.powers.slots);
        self.relics.clone_from(&g.player.relics);
        match &mut self.rng {
            Some(r) => r.clone_from(&g.rng),
            None => self.rng = Some(g.rng.clone()),
        }
        self.scalars = scalars(g);
        self.hash = hash.then(|| Self::state_hash(g));
    }

    /// Panics if the game differs from the snapshot.
    pub fn check(&mut self, g: &Game) {
        self.checks += 1;
        assert!(
            self.cards == g.cards.slots,
            "hand_dmg changed a card: the restore is incomplete"
        );
        assert!(
            self.damage_arrays == g.damage_arrays.as_raw(),
            "hand_dmg changed a multi-damage array"
        );
        assert!(self.powers == g.powers.slots, "hand_dmg changed a power");
        assert!(self.relics == g.player.relics, "hand_dmg changed a relic");
        assert!(
            self.rng.as_ref() == Some(&g.rng),
            "hand_dmg drew from an RNG"
        );
        assert_eq!(self.scalars, scalars(g), "hand_dmg changed a game scalar");
        if let Some(h) = self.hash {
            assert_eq!(
                h,
                Self::state_hash(g),
                "hand_dmg changed the canonical state"
            );
        }
    }
}
