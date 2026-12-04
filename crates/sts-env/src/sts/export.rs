//! Episode export (M1 plan TE-3, Decision 18): an env episode as an export line v1
//! (`docs/contracts/export_line.md`) with `origin: "env"`, which `sts-diff --inputs-file` and
//! `cargo xtask oracle-gate --inputs` replay in lockstep against the jar. An act episode (schema
//! 1.8) is a v2 line: a spec line whose spec carries `stop: "act_end"` and the node rule's `node`
//! (the line restates both), or a `run` line (`seed`, `ascension`, `stop: "act_end"`) for a Neow
//! start; its `terminal` is `ACT_END` or `DEATH` (`VICTORY` from an Act-3 start). A run episode
//! (M5, `sts.episode = "run"`) is the same with `stop: "none"`: one line over every act it
//! crossed, `terminal` `VICTORY` or `DEATH`.
//!
//! [`export_episode`] replays the episode: the env's own machinery (an [`EnvSlot`] with the same
//! env and game configs) starts `seed` and applies the agent's `actions`, so the single-legal
//! auto-applies and the `auto` policies run exactly as they did in training or evaluation. The
//! line's `inputs` are **every** engine input applied to the spec, the auto-applied ENDs and
//! CONFIRMs included, as protocol strings (concrete Java indices: a GRID row's pick is the grid
//! index of the copy it resolved to, `pick grid <i>`).
//!
//! **The Act-2 exam** (`StsConfig::exam`, [`super::exam`]): an episode that entered the exam is
//! two lines, joined by a newline: the act line exactly as without the exam (its spec or `run`
//! start, the inputs up to and including the one that reached `ACT_END`, terminal `ACT_END`),
//! then the exam's scenario line (its `combat_end` spec at act 2 and the inputs after the
//! transition, terminal `COMBAT_WON` or `DEATH`). Each replays on its own: the oracle plays the
//! act to `ACT_END` and the exam as a scenario. `decisions` splits the agent's decisions between
//! the two.

use super::{StsConfig, StsGame};
use crate::buffers::RingStore;
use crate::config::EnvConfig;
use crate::game::EnvGame;
use crate::schema::{ErrorCode, Outcome};
use crate::slot::EnvSlot;
use sts_engine::export_line::{Content, ExportLine, Origin};

/// The export line (canonical bytes, no newline) of the episode that `seed` plays when the agent
/// takes `actions` (flat indices, one per agent decision) under `env`/`sts`. The actions may
/// stop before the episode ends; after it ends, none may follow. Fails on a refused seed, an
/// episode that ends before its first agent decision, an illegal action or an engine panic.
pub fn export_episode(
    env: &EnvConfig,
    sts: &StsConfig,
    seed: u64,
    actions: &[i32],
) -> Result<String, String> {
    env.validate()?;
    sts.validate()?;
    if !StsGame::seed_allowed(seed) {
        return Err(format!(
            "seed {seed:#x} spells a trial name; no episode plays it"
        ));
    }
    // One attempt: an episode that ends before its first agent decision is an error here, not
    // a skip to the next seed.
    let cfg = env.episode();
    let mut slot = EnvSlot::<StsGame>::new(0, 0, sts);
    slot.set_seed_queue(&[seed]);
    let mut ring = RingStore::new(1, 1);
    let mut view = ring.view();
    let (mut out, _) = view.slot(0, None);
    let mut row = out.row(0);
    slot.reset_into(&mut row, &cfg);
    if let Some(why) = &slot.broken {
        return Err(format!("seed {seed:#x}: {why}"));
    }
    debug_assert_eq!(slot.seed(), seed);
    // (terminated, env outcome code) once the episode ended.
    let mut end: Option<(bool, u8)> = None;
    // The agent decisions before the Act-2 exam's fight (the step that crossed `ACT_END` is the
    // act's last).
    let mut act_decisions: Option<usize> = None;
    for (j, &a) in actions.iter().enumerate() {
        if end.is_some() {
            return Err(format!(
                "action {j} ({a}) follows the end of the episode ({} actions play it)",
                j
            ));
        }
        if !slot.is_legal(a) {
            return Err(format!("action {j} ({a}) is not legal at its decision"));
        }
        let ended = slot
            .step_no_reset(a, &mut row, &cfg)
            .map_err(|m| format!("action {j} ({a}): engine error: {m}"))?;
        debug_assert_eq!(*row.error_code, ErrorCode::None as u8);
        if act_decisions.is_none() && slot.game.exam().is_some() {
            act_decisions = Some(j + 1);
        }
        if ended {
            end = Some((*row.terminated == 1, *row.outcome));
        }
    }
    let g = &slot.game;
    let mut inputs: Vec<String> = g.inputs().iter().map(|i| i.to_string()).collect();
    let content = match &sts.content {
        None => Content::Exact,
        Some(m) => m.to_content(),
    };
    // The exam's line, and the act's inputs before it.
    let exam = g.exam().map(|(spec, split)| {
        let exam_inputs = inputs.split_off(split);
        let mut l = ExportLine::new(Origin::Env, spec.to_json(), exam_inputs);
        l.content = content.clone();
        l
    });
    let mut line = match g.run_start() {
        // A Neow start: a `new_run` line (v2) with the episode's stop (`act_end` for an act,
        // `none` for a run; the exam's game is never a Neow start's).
        Some(run) => ExportLine::new_run(Origin::Env, run, sts.episode.stop(), inputs),
        // A spec line: `stop` and `node` are the spec's (an act start's spec has `act_end` or
        // `none` and the node rule's node, so the line is v2).
        None => ExportLine::new(Origin::Env, g.spec().to_json(), inputs),
    };
    line.content = content;
    let Some(mut exam) = exam else {
        line.decisions = Some(actions.len() as u64);
        end_line(&mut line, end, g);
        return Ok(line.to_line());
    };
    let n_act = act_decisions.expect("the step that entered the exam");
    line.decisions = Some(n_act as u64);
    line.terminal = Some(sts_engine::Outcome::ActEnd.protocol_name().to_string());
    exam.decisions = Some((actions.len() - n_act) as u64);
    end_line(&mut exam, end, g);
    Ok(format!("{}\n{}", line.to_line(), exam.to_line()))
}

/// The end of an episode's (last) line: `capped` after a cap (a truncation, or terminated when
/// caps cost a death), the stall rule or the key forfeit, else the engine's TERMINAL outcome (or none: the
/// actions stopped first).
fn end_line(line: &mut ExportLine, end: Option<(bool, u8)>, g: &StsGame) {
    match end {
        Some((_, o)) if o == Outcome::TurnCap as u8 || o == Outcome::DecisionCap as u8 => {
            line.capped = Some(true)
        }
        // The no-forward-progress rule or the key forfeit (schema 1.25) ended it: the game goes
        // on, so a replay plays the inputs and stops, as after a cap.
        Some((true, o)) if o == Outcome::Stalled as u8 || o == Outcome::Forfeit as u8 => {
            line.capped = Some(true)
        }
        // The engine's TERMINAL outcome, as the protocol names it (`DEATH`, `COMBAT_WON`,
        // `ACT_END`).
        Some((true, _)) => line.terminal = g.terminal_outcome().map(str::to_string),
        _ => {}
    }
}
