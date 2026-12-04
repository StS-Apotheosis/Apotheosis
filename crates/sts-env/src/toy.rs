//! **PLACEHOLDER GAME, kept as a test fixture.** `ToyGame` let the env plumbing, the Python
//! binding and the PPO loop be built before the real engine existed; the real game
//! ([`crate::sts::StsGame`]) is now the default. The toy stays for what the real slice cannot
//! do yet: injected panics (the ENGINE_ERROR path), a HAND_SELECT decision (auto-steps outside
//! COMBAT_TURN), potions. It makes **no** claim to match Slay the Spire: no passes, no action
//! queue, no Java numerics. Its ids live in the real vocabularies' index ranges but mean
//! nothing outside this file.
//!
//! The game is one combat against one of three encounters, sized to be a genuine learning
//! problem for a masked policy:
//! - The player has 40 HP, 3 energy and draws 5 cards a turn from an 11-card deck: 4 Strike
//!   (1 energy, 6 damage), 4 Defend (1, 5 block), Bash (2, 8 damage + 2 Vulnerable), Quick
//!   Slash (0, 4 damage, draw 1) and Brace (0, 4 block, then discard a card: a HAND_SELECT
//!   decision), plus sometimes one potion (Fire: 20 damage to a target; Block: 12 block).
//! - Encounters: a Worm (40–44 HP; Chomp 11 / Thrash 7 + 5 block / Bellow +3 Strength +6
//!   block), three Lice (10–15 HP; Bite 5–7 / Grow +3 Strength), or a Cultist (48–54 HP;
//!   Incantation = Ritual 3, then Dark Strike 6 + Strength).
//! - Vulnerable monsters take 50% more attack damage (rounded down). Block resets each turn.
//! - The episode terminates on a win (`COMBAT_WON`) or death (`DEATH`).
//!
//! A random policy wastes energy, ends turns early and spreads damage; a good one front-loads
//! Bash, blocks big hits, focuses one Louse and times its potion. Measured over 3000 seeds of the
//! encounter mix: uniform random wins about 59% and loses about 28 HP on average;
//! [`ToyGame::heuristic_action`] wins 100% and loses about 4 HP.

use crate::buffers::ObsRow;
use crate::game::{EnvGame, GameStats, StaticTables, Status};
use crate::layout::{Action, MAX_HAND, MAX_MONSTERS};
use crate::schema::{
    CARD_B_COLS, CARD_COLS, DecisionKind, Loc, MONSTER_COLS, Outcome, POTION_COLS, POWER_COLS, cb,
    cc, cm, ev, mc, pc, pm, po, sc, vm,
};
use crate::seed::splitmix64;
use sts_engine::rng::StsRandom;

/// Toy content ids (indices into the real vocabularies; placeholders only).
pub mod ids {
    pub const STRIKE: u16 = 1;
    pub const DEFEND: u16 = 2;
    pub const BASH: u16 = 3;
    pub const BRACE: u16 = 4;
    pub const QUICK_SLASH: u16 = 5;
    pub const CARD_COUNT: usize = 6;

    pub const WORM: u16 = 1;
    pub const LOUSE: u16 = 2;
    pub const CULTIST: u16 = 3;

    pub const CHOMP: u16 = 1;
    pub const THRASH: u16 = 2;
    pub const BELLOW: u16 = 3;
    pub const BITE: u16 = 4;
    pub const GROW: u16 = 5;
    pub const INCANTATION: u16 = 6;
    pub const DARK_STRIKE: u16 = 7;

    pub const STRENGTH: u16 = 1;
    pub const VULNERABLE: u16 = 2;
    pub const RITUAL: u16 = 3;

    pub const FIRE_POTION: u16 = 1;
    pub const BLOCK_POTION: u16 = 2;
}
use ids::*;

/// Intent codes (Java ordinal + 1, see `schema::E_INTENT`).
mod intent {
    pub const ATTACK: i16 = 1;
    pub const ATTACK_DEFEND: i16 = 4;
    pub const BUFF: i16 = 5;
    pub const DEFEND_BUFF: i16 = 11;
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToyConfig {
    pub max_hp: i32,
    /// Chance (percent) to start with one potion.
    pub potion_chance_pct: u32,
    /// Fixed encounter (1 = Worm, 2 = Lice, 3 = Cultist), or random when `None`.
    pub encounter: Option<u8>,
    /// Test knob for the ENGINE_ERROR path: panic in `apply` with this chance per mille
    /// (deterministic in seed and step count). 0 = off.
    pub panic_per_mille: u32,
}

impl Default for ToyConfig {
    fn default() -> Self {
        Self {
            max_hp: 40,
            potion_chance_pct: 50,
            encounter: None,
            panic_per_mille: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct CardDef {
    cost: i32,
    attack: bool,
    targets_enemy: bool,
    damage: i32,
    block: i32,
    /// Vulnerable applied (Bash) or cards drawn (Quick Slash).
    magic: i32,
}

const fn card(id: u16) -> CardDef {
    let (cost, attack, targets_enemy, damage, block, magic) = match id {
        STRIKE => (1, true, true, 6, 0, 0),
        DEFEND => (1, false, false, 0, 5, 0),
        BASH => (2, true, true, 8, 0, 2),
        BRACE => (0, false, false, 0, 4, 1),
        QUICK_SLASH => (0, true, true, 4, 0, 1),
        _ => panic!("unknown toy card"),
    };
    CardDef {
        cost,
        attack,
        targets_enemy,
        damage,
        block,
        magic,
    }
}

const DECK: [u16; 11] = [
    STRIKE,
    STRIKE,
    STRIKE,
    STRIKE,
    DEFEND,
    DEFEND,
    DEFEND,
    DEFEND,
    BASH,
    QUICK_SLASH,
    BRACE,
];
const ENERGY: i32 = 3;
const DRAW_PER_TURN: usize = 5;
const POTION_SLOTS: usize = 2;
const FIRE_DAMAGE: i32 = 20;
const BLOCK_POTION_AMOUNT: i32 = 12;
const MAX_BLOCK: i32 = 999;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Monster {
    id: u16,
    spawn: u8,
    hp: i32,
    max_hp: i32,
    block: i32,
    strength: i32,
    vulnerable: i32,
    ritual: i32,
    /// Ritual skips the end of the turn it was gained on.
    ritual_fresh: bool,
    next_move: u16,
    /// Executed moves, most recent first.
    history: [u16; 3],
    turns: i32,
    bite: i32,
}

impl Monster {
    fn move_intent(&self) -> (i16, i32) {
        let atk = |base: i32| (base + self.strength).max(0);
        match self.next_move {
            CHOMP => (intent::ATTACK, atk(11)),
            THRASH => (intent::ATTACK_DEFEND, atk(7)),
            BELLOW => (intent::DEFEND_BUFF, -1),
            BITE => (intent::ATTACK, atk(self.bite)),
            GROW | INCANTATION => (intent::BUFF, -1),
            DARK_STRIKE => (intent::ATTACK, atk(6)),
            _ => (0, -1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    Turn,
    /// Brace's "discard a card" prompt; Brace itself waits in limbo.
    Discard,
    Over(Outcome),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToyGame {
    cfg: ToyConfig,
    seed: u64,
    rng: StsRandom,
    ai_rng: StsRandom,
    phase: Phase,
    hp: i32,
    max_hp: i32,
    block: i32,
    energy: i32,
    turn: i32,
    cards_played: i32,
    attacks_played: i32,
    discarded_this_turn: i32,
    damage_taken: i32,
    hp_lost: i32,
    hand: Vec<u16>,
    /// Top of the draw pile is the last element. Hidden: only grouped counts are encoded.
    draw: Vec<u16>,
    discard: Vec<u16>,
    limbo: Option<u16>,
    monsters: Vec<Monster>,
    potions: [u16; POTION_SLOTS],
    steps: u64,
}

impl ToyGame {
    fn shuffle(rng: &mut StsRandom, v: &mut [u16]) {
        for i in (1..v.len()).rev() {
            let j = rng.random(i as i32) as usize;
            v.swap(i, j);
        }
    }

    fn draw_cards(&mut self, n: usize) {
        for _ in 0..n {
            if self.hand.len() >= MAX_HAND {
                return;
            }
            if self.draw.is_empty() {
                if self.discard.is_empty() {
                    return;
                }
                self.draw.append(&mut self.discard);
                Self::shuffle(&mut self.rng, &mut self.draw);
            }
            let c = self.draw.pop().unwrap();
            self.hand.push(c);
        }
    }

    fn spawn(&mut self, id: u16) {
        let spawn = self.monsters.len() as u8;
        let (lo, hi) = match id {
            WORM => (40, 44),
            LOUSE => (10, 15),
            _ => (48, 54),
        };
        let hp = self.rng.random_range(lo, hi);
        let bite = if id == LOUSE {
            self.rng.random_range(5, 7)
        } else {
            0
        };
        self.monsters.push(Monster {
            id,
            spawn,
            hp,
            max_hp: hp,
            block: 0,
            strength: 0,
            vulnerable: 0,
            ritual: 0,
            ritual_fresh: false,
            next_move: 0,
            history: [0; 3],
            turns: 0,
            bite,
        });
    }

    /// Weighted roll over the allowed moves of a monster's table.
    fn roll_move(ai: &mut StsRandom, m: &Monster) -> u16 {
        let last = m.history[0];
        let last2 = m.history[1];
        let table: &[(u16, i32)] = match m.id {
            WORM if m.turns == 0 => return CHOMP,
            WORM => &[(CHOMP, 25), (THRASH, 30), (BELLOW, 45)],
            LOUSE => &[(BITE, 75), (GROW, 25)],
            _ if m.turns == 0 => return INCANTATION,
            _ => return DARK_STRIKE,
        };
        let allowed = |mv: u16| match mv {
            CHOMP | BELLOW | GROW => last != mv,
            THRASH | BITE => !(last == mv && last2 == mv),
            _ => true,
        };
        let total: i32 = table
            .iter()
            .filter(|(mv, _)| allowed(*mv))
            .map(|p| p.1)
            .sum();
        let mut r = ai.random(total - 1);
        for &(mv, w) in table.iter().filter(|(mv, _)| allowed(*mv)) {
            if r < w {
                return mv;
            }
            r -= w;
        }
        unreachable!()
    }

    fn damage_vs(base: i32, m: &Monster) -> i32 {
        if m.vulnerable > 0 { base * 3 / 2 } else { base }
    }

    /// Damage to monster row `t`; returns the HP lost by it.
    fn hit_monster(&mut self, t: usize, dmg: i32, ev: &mut [i32]) {
        let m = &mut self.monsters[t];
        let blocked = dmg.min(m.block);
        m.block -= blocked;
        let lost = (dmg - blocked).min(m.hp);
        m.hp -= lost;
        ev[ev::DMG_DEALT] += lost;
    }

    fn gain_block(&mut self, b: i32, ev: &mut [i32]) {
        let before = self.block;
        self.block = (self.block + b).min(MAX_BLOCK);
        ev[ev::BLOCK_GAINED] += self.block - before;
    }

    /// Removes dead monsters (list order kept) and ends the combat when none is left.
    fn cleanup(&mut self, ev: &mut [i32]) {
        let before = self.monsters.len();
        self.monsters.retain(|m| m.hp > 0);
        ev[ev::KILLS] += (before - self.monsters.len()) as i32;
        if self.monsters.is_empty() && !matches!(self.phase, Phase::Over(_)) {
            self.phase = Phase::Over(Outcome::CombatWon);
            ev[ev::COMBAT_WON] += 1;
        }
    }

    fn hit_player(&mut self, dmg: i32, ev: &mut [i32]) {
        let dmg = dmg.max(0);
        ev[ev::DMG_TAKEN] += dmg;
        self.damage_taken += dmg;
        let blocked = dmg.min(self.block);
        self.block -= blocked;
        let lost = (dmg - blocked).min(self.hp);
        self.hp -= lost;
        self.hp_lost += lost;
        ev[ev::HP_LOST] += lost;
        if self.hp <= 0 {
            self.phase = Phase::Over(Outcome::Death);
            ev[ev::DEATH] += 1;
        }
    }

    fn start_player_turn(&mut self) {
        self.turn += 1;
        self.block = 0;
        self.energy = ENERGY;
        self.cards_played = 0;
        self.attacks_played = 0;
        self.discarded_this_turn = 0;
        self.draw_cards(DRAW_PER_TURN);
    }

    fn end_turn(&mut self, ev: &mut [i32]) {
        ev[ev::TURNS_ENDED] += 1;
        self.discard.append(&mut self.hand);
        for i in 0..self.monsters.len() {
            let mv = self.monsters[i].next_move;
            self.monsters[i].block = 0;
            let (_, dmg) = self.monsters[i].move_intent();
            match mv {
                CHOMP | BITE | DARK_STRIKE => self.hit_player(dmg, ev),
                THRASH => {
                    self.hit_player(dmg, ev);
                    self.monsters[i].block += 5;
                }
                BELLOW => {
                    self.monsters[i].strength += 3;
                    self.monsters[i].block += 6;
                }
                GROW => self.monsters[i].strength += 3,
                INCANTATION => {
                    self.monsters[i].ritual += 3;
                    self.monsters[i].ritual_fresh = true;
                }
                _ => unreachable!("toy monster without a move"),
            }
            let m = &mut self.monsters[i];
            m.history = [mv, m.history[0], m.history[1]];
            m.turns += 1;
            if m.ritual > 0 {
                if m.ritual_fresh {
                    m.ritual_fresh = false;
                } else {
                    m.strength += m.ritual;
                }
            }
            if matches!(self.phase, Phase::Over(_)) {
                return;
            }
            let next = Self::roll_move(&mut self.ai_rng, &self.monsters[i]);
            self.monsters[i].next_move = next;
        }
        for m in &mut self.monsters {
            m.vulnerable = (m.vulnerable - 1).max(0);
        }
        self.start_player_turn();
    }

    fn resolve_limbo(&mut self) {
        if let Some(c) = self.limbo.take() {
            self.discard.push(c);
        }
    }

    fn play(&mut self, h: usize, target: Option<u8>, ev: &mut [i32]) {
        let c = self.hand.remove(h);
        let d = card(c);
        self.energy -= d.cost;
        self.cards_played += 1;
        ev[ev::CARDS_PLAYED] += 1;
        if d.attack {
            self.attacks_played += 1;
        }
        self.limbo = Some(c);
        if d.targets_enemy {
            let t = target.expect("targeted card without a target") as usize;
            let dmg = Self::damage_vs(d.damage, &self.monsters[t]);
            self.hit_monster(t, dmg, ev);
            if c == BASH && self.monsters[t].hp > 0 {
                self.monsters[t].vulnerable += d.magic;
            }
        }
        if d.block > 0 {
            self.gain_block(d.block, ev);
        }
        if c == QUICK_SLASH {
            self.draw_cards(d.magic as usize);
        }
        if c == BRACE && !self.hand.is_empty() {
            self.phase = Phase::Discard;
            return;
        }
        self.resolve_limbo();
    }

    fn use_potion(&mut self, s: usize, target: Option<u8>, ev: &mut [i32]) {
        let p = std::mem::take(&mut self.potions[s]);
        ev[ev::POTIONS_USED] += 1;
        match p {
            FIRE_POTION => {
                let t = target.expect("Fire Potion without a target") as usize;
                self.hit_monster(t, FIRE_DAMAGE, ev);
            }
            BLOCK_POTION => self.gain_block(BLOCK_POTION_AMOUNT, ev),
            _ => unreachable!("empty potion slot"),
        }
    }

    const fn potion_target_required(p: u16) -> bool {
        p == FIRE_POTION
    }

    /// HP lost so far in this episode.
    pub fn hp_lost_total(&self) -> i32 {
        self.hp_lost
    }

    /// A simple scripted baseline over the legal actions `legal` (reads only public state):
    /// potions first, then Quick Slash and Bash, then block while the telegraphed damage
    /// exceeds current block, else Strike, all at the lowest-HP monster. A yardstick for PPO.
    pub fn heuristic_action(&self, legal: &[u16]) -> u16 {
        let incoming: i32 = self.monsters.iter().map(|m| m.move_intent().1.max(0)).sum();
        let focus = (0..self.monsters.len())
            .min_by_key(|&t| self.monsters[t].hp)
            .unwrap_or(0) as u8;
        let score = |a: u16| -> i32 {
            match Action::decode(a).unwrap() {
                Action::UsePotion { target, .. } if target.is_none_or(|t| t == focus) => 100,
                Action::Play { target, .. } if target.is_some_and(|t| t != focus) => -1,
                Action::Play { hand, .. } => match self.hand[hand as usize] {
                    QUICK_SLASH => 95,
                    BASH => 90,
                    DEFEND | BRACE if incoming > self.block => 50,
                    STRIKE => 40,
                    _ => 10,
                },
                // Brace's discard: throw away what cannot be paid for.
                Action::SelectCard { row } => {
                    10 + 10 * (card(self.hand[row as usize]).cost > self.energy) as i32
                }
                Action::EndTurn => 0,
                _ => -5,
            }
        };
        let mut best = legal[0];
        for &a in legal {
            if score(a) > score(best) {
                best = a;
            }
        }
        best
    }

    /// Writes one card-table row.
    fn card_row(obs: &mut ObsRow<'_>, row: usize, id: u16, loc: Loc, pos: i16, count: i16) {
        let d = card(id);
        let r = &mut obs.cards[row * CARD_COLS..(row + 1) * CARD_COLS];
        r[cc::CARD_ID] = id as i16;
        r[cc::LOC] = loc as i16;
        r[cc::POS] = pos;
        r[cc::COUNT] = count;
        r[cc::COST] = d.cost as i16;
        r[cc::COST_FOR_TURN] = d.cost as i16;
        r[cc::BASE_DAMAGE] = d.damage as i16;
        r[cc::DAMAGE] = d.damage as i16;
        r[cc::BASE_BLOCK] = d.block as i16;
        r[cc::BLOCK] = d.block as i16;
        r[cc::MAGIC] = d.magic as i16;
    }

    /// Grouped rows for a hidden-order pile, in lexicographic key order (§7.4).
    fn pile_rows(obs: &mut ObsRow<'_>, row: &mut usize, pile: &[u16], loc: Loc) {
        let mut counts = [0i16; CARD_COUNT];
        for &c in pile {
            counts[c as usize] += 1;
        }
        for (id, &n) in counts.iter().enumerate() {
            if n > 0 {
                Self::card_row(obs, *row, id as u16, loc, -1, n);
                *row += 1;
            }
        }
    }
}

impl EnvGame for ToyGame {
    type Config = ToyConfig;
    const NAME: &'static str = "toy";

    fn copy_episode_from(&mut self, src: &Self) {
        self.clone_from(src);
    }

    fn new(cfg: &ToyConfig) -> Self {
        Self {
            cfg: cfg.clone(),
            seed: 0,
            rng: StsRandom::new(0),
            ai_rng: StsRandom::new(0),
            phase: Phase::Over(Outcome::None),
            hp: 0,
            max_hp: 0,
            block: 0,
            energy: 0,
            turn: 0,
            cards_played: 0,
            attacks_played: 0,
            discarded_this_turn: 0,
            damage_taken: 0,
            hp_lost: 0,
            hand: Vec::with_capacity(MAX_HAND + 1),
            draw: Vec::with_capacity(DECK.len()),
            discard: Vec::with_capacity(DECK.len()),
            limbo: None,
            monsters: Vec::with_capacity(MAX_MONSTERS),
            potions: [0; POTION_SLOTS],
            steps: 0,
        }
    }

    fn reset(&mut self, seed: u64) {
        self.seed = seed;
        self.rng = StsRandom::new(seed as i64);
        self.ai_rng = StsRandom::new(splitmix64(seed) as i64);
        self.phase = Phase::Turn;
        self.max_hp = self.cfg.max_hp;
        self.hp = self.max_hp;
        self.block = 0;
        self.turn = 0;
        self.damage_taken = 0;
        self.hp_lost = 0;
        self.steps = 0;
        self.hand.clear();
        self.discard.clear();
        self.limbo = None;
        self.draw.clear();
        self.draw.extend_from_slice(&DECK);
        Self::shuffle(&mut self.rng, &mut self.draw);
        self.monsters.clear();
        let enc = match self.cfg.encounter {
            Some(e) => e,
            None => self.rng.random_range(1, 3) as u8,
        };
        match enc {
            1 => self.spawn(WORM),
            2 => {
                self.spawn(LOUSE);
                self.spawn(LOUSE);
                self.spawn(LOUSE);
            }
            _ => self.spawn(CULTIST),
        }
        for i in 0..self.monsters.len() {
            let mv = Self::roll_move(&mut self.ai_rng, &self.monsters[i]);
            self.monsters[i].next_move = mv;
        }
        self.potions = [0; POTION_SLOTS];
        if self.rng.random(99) < self.cfg.potion_chance_pct as i32 {
            self.potions[0] = if self.rng.random_boolean() {
                FIRE_POTION
            } else {
                BLOCK_POTION
            };
        }
        self.start_player_turn();
    }

    fn decision_kind(&self) -> DecisionKind {
        match self.phase {
            Phase::Turn => DecisionKind::CombatTurn,
            Phase::Discard => DecisionKind::HandSelect,
            Phase::Over(_) => DecisionKind::Terminal,
        }
    }

    fn legal_mask(&mut self, mask: &mut [u8]) {
        mask.fill(0);
        let n_mon = self.monsters.len();
        match self.phase {
            Phase::Over(_) => {}
            Phase::Turn => {
                mask[Action::EndTurn.index() as usize] = 1;
                for (h, &c) in self.hand.iter().enumerate() {
                    let d = card(c);
                    if d.cost > self.energy {
                        continue;
                    }
                    let hand = h as u8;
                    if d.targets_enemy {
                        for t in 0..n_mon {
                            let a = Action::Play {
                                hand,
                                target: Some(t as u8),
                            };
                            mask[a.index() as usize] = 1;
                        }
                    } else {
                        mask[Action::Play { hand, target: None }.index() as usize] = 1;
                    }
                }
                for (s, &p) in self.potions.iter().enumerate() {
                    if p == 0 {
                        continue;
                    }
                    let slot = s as u8;
                    if Self::potion_target_required(p) {
                        for t in 0..n_mon {
                            let a = Action::UsePotion {
                                slot,
                                target: Some(t as u8),
                            };
                            mask[a.index() as usize] = 1;
                        }
                    } else {
                        mask[Action::UsePotion { slot, target: None }.index() as usize] = 1;
                    }
                    mask[Action::DiscardPotion { slot }.index() as usize] = 1;
                }
            }
            Phase::Discard => {
                for h in 0..self.hand.len() {
                    mask[Action::SelectCard { row: h as u8 }.index() as usize] = 1;
                }
                // Potion use is not allowed during in-combat selects (§7.2); discard is.
                for (s, &p) in self.potions.iter().enumerate() {
                    if p != 0 {
                        mask[Action::DiscardPotion { slot: s as u8 }.index() as usize] = 1;
                    }
                }
            }
        }
    }

    fn apply(&mut self, action: Action, ev: &mut [i32]) -> Status {
        if self.cfg.panic_per_mille > 0
            && splitmix64(self.seed ^ self.steps.wrapping_mul(0x2545_f491_4f6c_dd1d)) % 1000
                < self.cfg.panic_per_mille as u64
        {
            panic!(
                "toy: injected panic (seed {:#x}, step {})",
                self.seed, self.steps
            );
        }
        self.steps += 1;
        match (self.phase, action) {
            (Phase::Turn, Action::EndTurn) => self.end_turn(ev),
            (Phase::Turn, Action::Play { hand, target }) => self.play(hand as usize, target, ev),
            (Phase::Turn, Action::UsePotion { slot, target }) => {
                self.use_potion(slot as usize, target, ev)
            }
            (Phase::Turn | Phase::Discard, Action::DiscardPotion { slot }) => {
                self.potions[slot as usize] = 0;
            }
            (Phase::Discard, Action::SelectCard { row }) => {
                let c = self.hand.remove(row as usize);
                self.discard.push(c);
                self.discarded_this_turn += 1;
                self.phase = Phase::Turn;
                self.resolve_limbo();
            }
            (phase, a) => panic!("toy: action {a:?} not legal in phase {phase:?}"),
        }
        self.cleanup(ev);
        match self.phase {
            Phase::Over(o) => Status::Terminated(o),
            _ => Status::Ongoing,
        }
    }

    fn encode(&mut self, obs: &mut ObsRow<'_>) {
        obs.zero();
        let s = &mut *obs.scalars;
        s[sc::ACT] = 1;
        s[sc::FLOOR] = 1;
        s[sc::HP] = self.hp;
        s[sc::MAX_HP] = self.max_hp;
        s[sc::BLOCK] = self.block;
        s[sc::ENERGY] = self.energy;
        s[sc::ENERGY_MASTER] = ENERGY;
        s[sc::TURN] = self.turn;
        s[sc::CARDS_PLAYED] = self.cards_played;
        s[sc::ATTACKS_PLAYED] = self.attacks_played;
        s[sc::HAND_SIZE] = self.hand.len() as i32;
        s[sc::DRAW_SIZE] = self.draw.len() as i32;
        s[sc::DISCARD_SIZE] = self.discard.len() as i32;
        s[sc::DECK_SIZE] = DECK.len() as i32;
        s[sc::POTION_SLOTS] = POTION_SLOTS as i32;
        s[sc::DAMAGE_TAKEN_COMBAT] = self.damage_taken;
        s[sc::HP_LOST_COMBAT] = self.hp_lost;
        s[sc::DISCARDED_THIS_TURN] = self.discarded_this_turn;
        if self.phase == Phase::Discard {
            s[sc::SEL_SOURCE_KIND] = 1; // CARD
            s[sc::SEL_SOURCE_ID] = BRACE as i32;
            s[sc::SEL_PURPOSE] = 1; // DISCARD
            s[sc::SEL_MIN] = 1;
            s[sc::SEL_MAX] = 1;
        }

        // Cards: hand rows 0..10, then limbo, then grouped draw and discard piles.
        let in_turn = self.phase == Phase::Turn;
        for (h, &c) in self.hand.iter().enumerate() {
            Self::card_row(obs, h, c, Loc::Hand, h as i16, 1);
            let b = &mut obs.cards_b[h * CARD_B_COLS..(h + 1) * CARD_B_COLS];
            let playable = in_turn && card(c).cost <= self.energy;
            b[cb::PLAYABLE_NOW] = playable as u8;
            b[cb::ELIGIBLE] = if in_turn { playable } else { true } as u8;
        }
        let mut row = MAX_HAND;
        if let Some(c) = self.limbo {
            Self::card_row(obs, row, c, Loc::Limbo, -1, 1);
            row += 1;
        }
        Self::pile_rows(obs, &mut row, &self.draw, Loc::Draw);
        Self::pile_rows(obs, &mut row, &self.discard, Loc::Discard);

        // Monsters and their powers.
        let mut prow = 0;
        for (r, m) in self.monsters.iter().enumerate() {
            let x = &mut obs.monsters[r * MONSTER_COLS..(r + 1) * MONSTER_COLS];
            let (it, dmg) = m.move_intent();
            x[mc::MONSTER_ID] = m.id as i16;
            x[mc::SPAWN] = m.spawn as i16;
            x[mc::LIST_POS] = m.spawn as i16;
            x[mc::HP] = m.hp as i16;
            x[mc::MAX_HP] = m.max_hp as i16;
            x[mc::BLOCK] = m.block as i16;
            x[mc::INTENT] = it;
            x[mc::INTENT_DMG] = dmg as i16;
            x[mc::INTENT_HITS] = (dmg >= 0) as i16;
            x[mc::CARD_TARGETABLE] = 1;
            x[mc::POTION_TARGETABLE] = 1;
            x[mc::MOVE1] = m.history[0] as i16;
            x[mc::MOVE2] = m.history[1] as i16;
            x[mc::MOVE3] = m.history[2] as i16;
            x[mc::TURNS_TAKEN] = m.turns as i16;
            for (pid, amt) in [
                (STRENGTH, m.strength),
                (VULNERABLE, m.vulnerable),
                (RITUAL, m.ritual),
            ] {
                if amt != 0 {
                    let p = &mut obs.powers[prow * POWER_COLS..(prow + 1) * POWER_COLS];
                    p[pc::OWNER] = r as i16 + 1;
                    p[pc::POWER_ID] = pid as i16;
                    p[pc::AMOUNT] = amt as i16;
                    prow += 1;
                }
            }
        }

        // Potion slots.
        for s in 0..POTION_SLOTS {
            let p = self.potions[s];
            let x = &mut obs.potions[s * POTION_COLS..(s + 1) * POTION_COLS];
            x[po::SLOT_EXISTS] = 1;
            x[po::POTION_ID] = p as i16;
            if p != 0 {
                x[po::CAN_USE_NOW] = in_turn as i16;
                x[po::TARGET_REQUIRED] = Self::potion_target_required(p) as i16;
                x[po::CAN_DISCARD] = 1;
                x[po::POTENCY] = if p == FIRE_POTION {
                    FIRE_DAMAGE
                } else {
                    BLOCK_POTION_AMOUNT
                } as i16;
            }
        }
    }

    fn hand_dmg(&mut self, out: &mut [i16]) {
        out.fill(-1);
        for (h, &c) in self.hand.iter().enumerate() {
            let d = card(c);
            if !d.attack {
                continue;
            }
            for (t, m) in self.monsters.iter().enumerate() {
                out[h * MAX_MONSTERS + t] = Self::damage_vs(d.damage, m) as i16;
            }
        }
    }

    /// The toy is a single combat, so this is also the episode's turn count.
    fn combat_turn(&self) -> u32 {
        self.turn.max(0) as u32
    }

    fn stats(&self) -> GameStats {
        GameStats {
            floor: 1,
            act: 1,
            turns: self.turn,
            passes: 0,
            deck_size: DECK.len() as i32,
            relics: 0,
            hp: self.hp,
            max_hp: self.max_hp,
            ..GameStats::default()
        }
    }

    fn static_tables(_cfg: &ToyConfig) -> StaticTables {
        let mut t = StaticTables::zeroed();
        for id in [STRIKE, DEFEND, BASH, BRACE, QUICK_SLASH] {
            let d = card(id);
            let r = id as usize;
            t.set("card_meta", r, cm::TYPE, if d.attack { 1 } else { 2 });
            t.set("card_meta", r, cm::RARITY, 1);
            t.set("card_meta", r, cm::COLOR, 1);
            t.set(
                "card_meta",
                r,
                cm::TARGET,
                if d.targets_enemy { 1 } else { 3 },
            );
            t.set("card_meta", r, cm::COST, d.cost as i16);
            t.set("card_meta", r, cm::COST_UPG, d.cost as i16);
            t.set("card_meta", r, cm::DAMAGE, d.damage as i16);
            t.set("card_meta", r, cm::BLOCK, d.block as i16);
            t.set("card_meta", r, cm::MAGIC, d.magic as i16);
        }
        // monster_meta and power_meta are all reserved, as are move_meta's intent and base
        // damage (schema 0.4): the real game has no jar source for them yet.
        for (mv, mon) in [
            (CHOMP, WORM),
            (THRASH, WORM),
            (BELLOW, WORM),
            (BITE, LOUSE),
            (GROW, LOUSE),
            (INCANTATION, CULTIST),
            (DARK_STRIKE, CULTIST),
        ] {
            let r = mv as usize;
            t.set("move_meta", r, vm::MONSTER_ID, mon as i16);
            t.set("move_meta", r, vm::MOVE_BYTE, mv as i16);
        }
        for (id, target, potency) in [
            (FIRE_POTION, 1, FIRE_DAMAGE),
            (BLOCK_POTION, 0, BLOCK_POTION_AMOUNT),
        ] {
            let r = id as usize;
            t.set("potion_meta", r, pm::RARITY, 2);
            t.set("potion_meta", r, pm::TARGET_REQUIRED, target);
            t.set("potion_meta", r, pm::POTENCY, potency as i16);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffers::ObsStore;
    use crate::layout::ACTION_COUNT;
    use crate::schema::EVENTS;
    use crate::seed::SplitMix;

    fn legal(g: &mut ToyGame) -> Vec<u16> {
        let mut m = [0u8; ACTION_COUNT];
        g.legal_mask(&mut m);
        (0..ACTION_COUNT as u16)
            .filter(|&a| m[a as usize] != 0)
            .collect()
    }

    /// Plays one episode (uniform random, or the scripted heuristic); returns (won, hp lost).
    fn episode(seed: u64, heuristic: bool, rng: &mut SplitMix) -> (bool, i32) {
        let mut g = ToyGame::new(&ToyConfig::default());
        g.reset(seed);
        let mut ev = [0i32; EVENTS];
        loop {
            let l = legal(&mut g);
            assert!(!l.is_empty());
            let a = if heuristic {
                g.heuristic_action(&l)
            } else {
                l[rng.below(l.len() as u64) as usize]
            };
            match g.apply(Action::decode(a).unwrap(), &mut ev) {
                Status::Ongoing => assert!(g.turn < 1000),
                Status::Terminated(o) => return (o == Outcome::CombatWon, g.hp_lost),
                Status::Truncated(_) => unreachable!(),
            }
        }
    }

    #[test]
    fn is_a_learning_problem() {
        // Random play loses often and bleeds HP; a simple script wins nearly always.
        let n = 3000;
        let mut rng = SplitMix(1);
        let stats = |heuristic: bool, rng: &mut SplitMix| {
            let (mut w, mut lost) = (0, 0);
            for s in 0..n {
                let (won, l) = episode(s, heuristic, rng);
                w += won as u32;
                lost += l;
            }
            (w as f64 / n as f64, lost as f64 / n as f64)
        };
        let (rw, rl) = stats(false, &mut rng);
        let (hw, hl) = stats(true, &mut rng);
        eprintln!("toy: random win {rw:.3} hp lost {rl:.1}; heuristic win {hw:.3} hp lost {hl:.1}");
        assert!((0.3..0.8).contains(&rw), "random win rate {rw}");
        assert!(hw > 0.98 && hl < rl / 3.0, "heuristic {hw} {hl}");
    }

    #[test]
    fn deterministic_given_seed_and_actions() {
        let run = || {
            let mut g = ToyGame::new(&ToyConfig::default());
            g.reset(99);
            let mut rng = SplitMix(5);
            let mut ev = [0i32; EVENTS];
            for _ in 0..200 {
                let l = legal(&mut g);
                if l.is_empty() {
                    break;
                }
                let a = l[rng.below(l.len() as u64) as usize];
                g.apply(Action::decode(a).unwrap(), &mut ev);
            }
            (g, ev)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn hand_dmg_matches_the_damage_a_play_deals() {
        // §7.5: hand_dmg is what the card would deal before block. Apply every attack PLAY on a
        // clone and compare with the HP the target actually lost.
        let mut rng = SplitMix(4);
        let (mut checked, mut vulnerable, mut blocked) = (0, 0, 0);
        for seed in 0..300 {
            let mut g = ToyGame::new(&ToyConfig::default());
            g.reset(seed);
            let mut ev = [0i32; EVENTS];
            loop {
                let l = legal(&mut g);
                if l.is_empty() {
                    break;
                }
                if g.phase == Phase::Turn {
                    let mut hd = [0i16; MAX_HAND * MAX_MONSTERS];
                    g.hand_dmg(&mut hd);
                    for &a in &l {
                        let Action::Play {
                            hand,
                            target: Some(t),
                        } = Action::decode(a).unwrap()
                        else {
                            continue;
                        };
                        let m = &g.monsters[t as usize];
                        let dmg = hd[hand as usize * MAX_MONSTERS + t as usize] as i32;
                        let expect = (dmg - m.block).clamp(0, m.hp);
                        vulnerable += (m.vulnerable > 0) as u32;
                        blocked += (m.block > 0) as u32;
                        let mut c = g.clone();
                        let mut e = [0i32; EVENTS];
                        c.apply(Action::decode(a).unwrap(), &mut e);
                        assert_eq!(e[ev::DMG_DEALT], expect, "seed {seed} action {a}");
                        checked += 1;
                    }
                }
                let a = l[rng.below(l.len() as u64) as usize];
                if g.apply(Action::decode(a).unwrap(), &mut ev).is_done() {
                    break;
                }
            }
        }
        assert!(
            checked > 1000 && vulnerable > 100 && blocked > 10,
            "{checked} {vulnerable} {blocked}"
        );
    }

    #[test]
    fn draw_order_is_not_observable() {
        // Non-interference (§7.4): permuting the hidden draw pile changes no public byte.
        let mut g = ToyGame::new(&ToyConfig::default());
        g.reset(3);
        let mut a = ObsStore::new(1);
        g.encode(&mut a.block().row(0));
        g.draw.reverse();
        g.rng = StsRandom::new(12345);
        g.ai_rng = StsRandom::new(777);
        let mut b = ObsStore::new(1);
        g.encode(&mut b.block().row(0));
        assert_eq!(a, b);
    }
}
