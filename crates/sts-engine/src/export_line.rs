//! Java: (none; M1 plan `docs/research/2026-09-27-m1-plan.md` Decision 18) — export lines v1
//! and v2, the one shared format for replayable episodes: `sts-diff --export-inputs` writes it,
//! `sts-diff --inputs-file` and `cargo xtask oracle-gate --inputs` read it, and the env's
//! episode export writes it too. The format is specified in `docs/contracts/export_line.md`.
//!
//! One line is one JSON object:
//!
//! ```text
//! {"v":1, "origin":"sts-diff"|"env", "index"?, "spec", "inputs", "content",
//!  "outcome"?, "terminal"?, "capped"?, "decisions"?}
//! {"v":2, "origin", "index"?, "spec" | "run":{"seed","ascension","character"?,…}, "stop",
//!  "node"?, "inputs", "content", "outcome"?, "terminal"?, "capped"?, "decisions"?}
//! ```
//!
//! - `spec` is a CombatSpec (protocol.md §4.5) and `inputs` lists **every** input applied to it
//!   in order, including the single-legal ENDs an env applies on its own, so replaying the line
//!   reproduces the episode on either engine;
//! - **v2 (M3)** adds the act episodes: a line starts from a `spec` or from a `run` (the
//!   oracle's `new_run`: `seed` and `ascension`), says where it stops (`stop`:
//!   `combat_end`, `act_end` or `none`, the protocol's values; a spec line's restates
//!   `spec.stop`) and, for a spec line played as an act, the map node entered (`node: [x, y]`,
//!   restating `spec.node`). A writer emits v1 whenever the line is expressible in it (a spec at
//!   `combat_end`), so every line written before v2 existed keeps its bytes; a reader accepts
//!   both;
//! - `content` is `{"mode":"exact"}` or `{"mode":"masked","bits":"<base64>"}` (O9, protocol.md
//!   §4.3), the content mode the episode ran under;
//! - `outcome` is how the producer's run ended (`sts-diff`: the combat's label, `"clean"` for a
//!   combat that agreed at every decision); a line without it is replayable
//!   ([`ExportLine::is_replayable`]), as are `"clean"` ones;
//! - `terminal` (the TERMINAL outcome, e.g. `"DEATH"`), `capped` (the step cap stopped it) and
//!   `decisions` (decisions compared) are informational.
//!
//! [`ExportLine::to_line`] writes the canonical bytes of the engine's JSON writer
//! ([`crate::canonical::json`]: sorted keys, no whitespace), so a line is byte-reproducible.
//! [`ExportLine::parse`] is strict (unknown keys, wrong types and `v` other than 1 are errors),
//! except that it also reads the pre-v1 `sts-diff --export-inputs` lines of M0, which have no
//! `v`, no `origin` and no `content` (read as `sts-diff` and exact).

use std::fmt;

use crate::canonical::json::{self, Value};
use crate::game::Stop;
use crate::generated::enums::PlayerClass;

/// The newest format version a line may carry in `v` (a writer emits 1 when the line needs
/// nothing of v2, module docs).
pub const VERSION: i64 = 2;

/// The first format version.
pub const V1: i64 = 1;

/// A `new_run` start (v2): the oracle's `new_run` fields (protocol.md §4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RunStart {
    pub seed: i64,
    pub ascension: i32,
    /// `survival` (protocol.md §4.4; M5, test-only): written only when true, so every other run
    /// line keeps its bytes.
    pub survival: bool,
    /// `final_act` (protocol.md §4.4; the final act and its keys, off by default): written only
    /// when true, so every other run line keeps its bytes.
    pub final_act: bool,
    /// `character` (protocol.md §4.4; the multi-character port's step S4): the class the run is
    /// embarked as. Absent means the Ironclad: the key is written only for another class, so
    /// every run line before the field keeps its bytes and its meaning.
    pub class: PlayerClass,
}

impl RunStart {
    /// An Ironclad's run at `seed` and `ascension`, with `survival` and the final act off: every
    /// run line before those fields existed.
    pub const fn ironclad(seed: i64, ascension: i32) -> RunStart {
        RunStart {
            seed,
            ascension,
            survival: false,
            final_act: false,
            class: PlayerClass::Ironclad,
        }
    }
}

/// Who wrote a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// `sts-diff --export-inputs`: a lockstep campaign's combats.
    StsDiff,
    /// The env's episode export (`sts_env.export_episode`).
    Env,
}

impl Origin {
    pub const fn name(self) -> &'static str {
        match self {
            Origin::StsDiff => "sts-diff",
            Origin::Env => "env",
        }
    }

    pub fn from_name(s: &str) -> Option<Origin> {
        match s {
            "sts-diff" => Some(Origin::StsDiff),
            "env" => Some(Origin::Env),
            _ => None,
        }
    }
}

/// The episode's content mode (protocol.md §4.3 `content`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Content {
    /// `{"mode":"exact"}`: the real game's pools.
    Exact,
    /// `{"mode":"masked","bits":"<base64>"}`: O9, the content bitset (its layout is
    /// protocol.md's; this format carries it as it is).
    Masked { bits: String },
}

impl Content {
    pub fn to_value(&self) -> Value {
        match self {
            Content::Exact => Value::obj([("mode", Value::str("exact"))]),
            Content::Masked { bits } => {
                Value::obj([("mode", Value::str("masked")), ("bits", Value::str(bits))])
            }
        }
    }

    pub fn from_value(v: &Value) -> Result<Content, ExportLineError> {
        let m = v
            .as_object()
            .ok_or_else(|| err("content is not an object"))?;
        match m.get("mode").and_then(Value::as_str) {
            Some("exact") => {
                only_keys(m, &["mode"], "content")?;
                Ok(Content::Exact)
            }
            Some("masked") => {
                only_keys(m, &["mode", "bits"], "content")?;
                match m.get("bits").and_then(Value::as_str) {
                    Some(b) if !b.is_empty() => Ok(Content::Masked {
                        bits: b.to_string(),
                    }),
                    _ => Err(err("content.bits is missing or not a non-empty string")),
                }
            }
            Some(other) => Err(err(format!(
                "content.mode {other:?} is neither \"exact\" nor \"masked\""
            ))),
            None => Err(err("content.mode is missing or not a string")),
        }
    }
}

/// A line that is not a valid export line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportLineError {
    pub message: String,
}

impl fmt::Display for ExportLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ExportLineError {}

fn err(m: impl Into<String>) -> ExportLineError {
    ExportLineError { message: m.into() }
}

fn only_keys(
    m: &std::collections::BTreeMap<String, Value>,
    allowed: &[&str],
    what: &str,
) -> Result<(), ExportLineError> {
    match m.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) => Err(err(format!("{what}: unknown key {k:?}"))),
        None => Ok(()),
    }
}

/// One replayable episode (module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportLine {
    pub origin: Origin,
    /// The producer's index for it (`sts-diff`: the combat's index in its campaign).
    pub index: Option<u64>,
    /// The CombatSpec (protocol.md §4.5), as an object; `Value::Null` for a `run` line (v2),
    /// which starts from [`ExportLine::run`] instead.
    pub spec: Value,
    /// A `new_run` start (v2); `None` for a spec line. Exactly one of `spec` and `run` is set.
    pub run: Option<RunStart>,
    /// Where the episode stops (v2 `stop`; `CombatEnd` for every v1 line).
    pub stop: Stop,
    /// The map node a spec line's act started at (v2 `node`, with `stop = act_end`).
    pub node: Option<(i32, i32)>,
    /// Every input applied, in order.
    pub inputs: Vec<String>,
    pub content: Content,
    /// How the producer's run ended (`sts-diff`: `Outcome::label`, `"clean"` if it agreed).
    pub outcome: Option<String>,
    /// The TERMINAL decision's outcome (`"DEATH"`, `"COMBAT_WON"`, …), if one was reached.
    pub terminal: Option<String>,
    /// The step cap stopped it.
    pub capped: Option<bool>,
    /// Decisions compared (`sts-diff`) or seen.
    pub decisions: Option<u64>,
}

/// The keys of a v1 line, sorted.
const KEYS: [&str; 10] = [
    "capped",
    "content",
    "decisions",
    "index",
    "inputs",
    "origin",
    "outcome",
    "spec",
    "terminal",
    "v",
];

/// The keys of a v2 line, sorted.
const KEYS_V2: [&str; 13] = [
    "capped",
    "content",
    "decisions",
    "index",
    "inputs",
    "node",
    "origin",
    "outcome",
    "run",
    "spec",
    "stop",
    "terminal",
    "v",
];

/// The keys of a pre-v1 `sts-diff --export-inputs` line (M0).
const LEGACY_KEYS: [&str; 7] = [
    "capped",
    "decisions",
    "index",
    "inputs",
    "outcome",
    "spec",
    "terminal",
];

impl ExportLine {
    /// A spec line with exact content and no optional fields. Its `stop` and `node` are the
    /// spec's (`spec.stop`, default `combat_end`; `spec.node`), so a spec at `combat_end` is a
    /// v1 line.
    pub fn new(origin: Origin, spec: Value, inputs: Vec<String>) -> ExportLine {
        let stop = spec
            .get("stop")
            .and_then(Value::as_str)
            .and_then(Stop::from_protocol_name)
            .unwrap_or(Stop::CombatEnd);
        let node = spec.get("node").and_then(node_of_spec);
        ExportLine {
            origin,
            index: None,
            spec,
            run: None,
            stop,
            node,
            inputs,
            content: Content::Exact,
            outcome: None,
            terminal: None,
            capped: None,
            decisions: None,
        }
    }

    /// A `new_run` line (v2) with exact content and no optional fields.
    pub fn new_run(origin: Origin, run: RunStart, stop: Stop, inputs: Vec<String>) -> ExportLine {
        ExportLine {
            origin,
            index: None,
            spec: Value::Null,
            run: Some(run),
            stop,
            node: None,
            inputs,
            content: Content::Exact,
            outcome: None,
            terminal: None,
            capped: None,
            decisions: None,
        }
    }

    /// The version this line is written as: 1 when it needs nothing of v2 (module docs).
    pub fn version(&self) -> i64 {
        if self.run.is_none() && self.stop == Stop::CombatEnd && self.node.is_none() {
            V1
        } else {
            VERSION
        }
    }

    /// Whether a replay tool should replay it: no `outcome`, or `"clean"`. (A combat that
    /// diverged or failed has no reference run to reproduce.)
    pub fn is_replayable(&self) -> bool {
        self.outcome.as_deref().is_none_or(|o| o == "clean")
    }

    /// The line as a JSON object (optional fields only when set; v1 or v2 by
    /// [`ExportLine::version`]).
    pub fn to_value(&self) -> Value {
        let version = self.version();
        let mut v = vec![
            ("v", Value::Int(version)),
            ("origin", Value::str(self.origin.name())),
            (
                "inputs",
                Value::Arr(self.inputs.iter().map(|s| Value::str(s)).collect()),
            ),
            ("content", self.content.to_value()),
        ];
        match &self.run {
            Some(r) => {
                let mut run = vec![
                    ("seed", Value::Int(r.seed)),
                    ("ascension", Value::Int(r.ascension as i64)),
                ];
                if r.survival {
                    run.push(("survival", Value::Bool(true)));
                }
                if r.final_act {
                    run.push(("final_act", Value::Bool(true)));
                }
                if r.class != PlayerClass::Ironclad {
                    run.push(("character", Value::str(r.class.java_name())));
                }
                v.push(("run", Value::obj(run)))
            }
            None => v.push(("spec", self.spec.clone())),
        }
        if version >= 2 {
            v.push(("stop", Value::str(self.stop.protocol_name())));
            if let Some((x, y)) = self.node {
                v.push((
                    "node",
                    Value::Arr(vec![Value::Int(x as i64), Value::Int(y as i64)]),
                ));
            }
        }
        let int = |n: u64| Value::Int(i64::try_from(n).unwrap_or(i64::MAX));
        if let Some(i) = self.index {
            v.push(("index", int(i)));
        }
        if let Some(o) = &self.outcome {
            v.push(("outcome", Value::str(o)));
        }
        if let Some(t) = &self.terminal {
            v.push(("terminal", Value::str(t)));
        }
        if let Some(c) = self.capped {
            v.push(("capped", Value::Bool(c)));
        }
        if let Some(d) = self.decisions {
            v.push(("decisions", int(d)));
        }
        Value::obj(v)
    }

    /// The canonical bytes of [`ExportLine::to_value`] (no trailing newline).
    pub fn to_line(&self) -> String {
        self.to_value().to_canonical()
    }

    /// Reads a line's JSON object (module docs for what is accepted).
    pub fn from_value(v: &Value) -> Result<ExportLine, ExportLineError> {
        let m = v
            .as_object()
            .ok_or_else(|| err("an export line is a JSON object"))?;
        let legacy = !m.contains_key("v");
        let version = if legacy {
            only_keys(m, &LEGACY_KEYS, "pre-v1 line")?;
            V1
        } else {
            match m.get("v").and_then(Value::as_i64) {
                Some(V1) => {
                    only_keys(m, &KEYS, "line")?;
                    V1
                }
                Some(VERSION) => {
                    only_keys(m, &KEYS_V2, "line")?;
                    VERSION
                }
                _ => {
                    return Err(err(format!(
                        "v is {}, this reader knows 1 and {VERSION}",
                        m["v"].to_canonical()
                    )));
                }
            }
        };
        let opt_str = |k: &str| -> Result<Option<String>, ExportLineError> {
            match m.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Str(s)) => Ok(Some(s.clone())),
                Some(_) => Err(err(format!("{k} is not a string"))),
            }
        };
        let opt_u64 = |k: &str| -> Result<Option<u64>, ExportLineError> {
            match m.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Int(n)) if *n >= 0 => Ok(Some(*n as u64)),
                Some(_) => Err(err(format!("{k} is not a non-negative integer"))),
            }
        };
        let origin = if legacy {
            Origin::StsDiff
        } else {
            let o = m
                .get("origin")
                .and_then(Value::as_str)
                .ok_or_else(|| err("origin is missing or not a string"))?;
            Origin::from_name(o)
                .ok_or_else(|| err(format!("origin {o:?} is neither \"sts-diff\" nor \"env\"")))?
        };
        let run = match m.get("run") {
            None => None,
            Some(_) if version < 2 => return Err(err("run needs v2")),
            Some(r) => {
                let ro = r.as_object().ok_or_else(|| err("run is not an object"))?;
                only_keys(
                    ro,
                    &["ascension", "character", "final_act", "seed", "survival"],
                    "run",
                )?;
                let seed = ro
                    .get("seed")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| err("run.seed is missing or not an integer"))?;
                let ascension = match ro.get("ascension") {
                    None => 0,
                    Some(a) => a
                        .as_i64()
                        .and_then(|a| i32::try_from(a).ok())
                        .ok_or_else(|| err("run.ascension is not an int"))?,
                };
                let survival = match ro.get("survival") {
                    None => false,
                    Some(s) => s
                        .as_bool()
                        .ok_or_else(|| err("run.survival is not a bool"))?,
                };
                let final_act = match ro.get("final_act") {
                    None => false,
                    Some(s) => s
                        .as_bool()
                        .ok_or_else(|| err("run.final_act is not a bool"))?,
                };
                let class = match ro.get("character") {
                    None => PlayerClass::Ironclad,
                    Some(c) => {
                        crate::spec::character_from_json(c).map_err(|m| err(format!("run.{m}")))?
                    }
                };
                Some(RunStart {
                    seed,
                    ascension,
                    survival,
                    final_act,
                    class,
                })
            }
        };
        let spec = match (m.get("spec"), run) {
            (Some(s @ Value::Obj(_)), None) => s.clone(),
            (None, Some(_)) => Value::Null,
            (Some(_), Some(_)) => return Err(err("a line has either spec or run, not both")),
            (None, None) => return Err(err("spec is missing (and no run)")),
            (Some(_), None) => return Err(err("spec is not an object")),
        };
        // `stop` (v2; a v1 line is combat_end) and `node`, restating the spec's own.
        let spec_stop = match spec.get("stop") {
            None => Stop::CombatEnd,
            Some(s) => s
                .as_str()
                .and_then(Stop::from_protocol_name)
                .ok_or_else(|| err(format!("spec.stop {} is not a stop", s.to_canonical())))?,
        };
        let spec_node = match spec.get("node") {
            None => None,
            Some(n) => Some(node_of_spec(n).ok_or_else(|| err("spec.node is not {x, y}"))?),
        };
        let stop = match m.get("stop") {
            None if version >= 2 => return Err(err("stop is missing (v2)")),
            None => Stop::CombatEnd,
            Some(_) if version < 2 => return Err(err("stop needs v2")),
            Some(s) => s
                .as_str()
                .and_then(Stop::from_protocol_name)
                .ok_or_else(|| err(format!("stop {} is not a stop", s.to_canonical())))?,
        };
        let node = match m.get("node") {
            None => None,
            Some(_) if version < 2 => return Err(err("node needs v2")),
            Some(Value::Arr(a)) if a.len() == 2 => {
                let c = |i: usize| {
                    a[i].as_i64()
                        .and_then(|x| i32::try_from(x).ok())
                        .ok_or_else(|| err("node holds a non-int"))
                };
                Some((c(0)?, c(1)?))
            }
            Some(_) => return Err(err("node is not [x, y]")),
        };
        if run.is_none() {
            if stop != spec_stop {
                return Err(err(format!(
                    "stop {:?} differs from spec.stop {:?}",
                    stop.protocol_name(),
                    spec_stop.protocol_name()
                )));
            }
            if node != spec_node {
                return Err(err("node differs from spec.node"));
            }
        } else if node.is_some() {
            return Err(err("a run line has no node"));
        }
        let inputs = m
            .get("inputs")
            .and_then(Value::as_array)
            .ok_or_else(|| err("inputs is missing or not an array"))?
            .iter()
            .map(|x| x.as_str().map(str::to_string))
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| err("inputs holds a non-string"))?;
        let content = match (legacy, m.get("content")) {
            (true, _) => Content::Exact,
            (false, Some(c)) => Content::from_value(c)?,
            (false, None) => return Err(err("content is missing")),
        };
        let capped = match m.get("capped") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(b)) => Some(*b),
            Some(_) => return Err(err("capped is not a bool")),
        };
        Ok(ExportLine {
            origin,
            index: opt_u64("index")?,
            spec,
            run,
            stop,
            node,
            inputs,
            content,
            outcome: opt_str("outcome")?,
            terminal: opt_str("terminal")?,
            capped,
            decisions: opt_u64("decisions")?,
        })
    }

    /// Parses one line (surrounding whitespace allowed).
    pub fn parse(line: &str) -> Result<ExportLine, ExportLineError> {
        let v = json::parse(line).map_err(|e| err(e.to_string()))?;
        ExportLine::from_value(&v)
    }
}

/// A spec's `node` object (`{"x": .., "y": ..}`, protocol.md §4.5) as a pair.
fn node_of_spec(n: &Value) -> Option<(i32, i32)> {
    let c = |k: &str| {
        n.get(k)
            .and_then(Value::as_i64)
            .and_then(|x| i32::try_from(x).ok())
    };
    Some((c("x")?, c("y")?))
}

/// The export lines of an NDJSON text, with their 1-based line numbers; blank lines are
/// skipped.
pub fn parse_lines(
    text: &str,
) -> impl Iterator<Item = (usize, Result<ExportLine, ExportLineError>)> + '_ {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(n, l)| (n + 1, ExportLine::parse(l)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Value {
        json::parse(r#"{"seed":7,"encounter":"Cultist","deck":[{"id":"Bash"}]}"#).unwrap()
    }

    #[test]
    fn round_trips_canonically() {
        let mut l = ExportLine::new(
            Origin::StsDiff,
            spec(),
            vec!["play 0 t0".into(), "end".into()],
        );
        l.index = Some(3);
        l.outcome = Some("clean".into());
        l.terminal = Some("DEATH".into());
        l.capped = Some(false);
        l.decisions = Some(3);
        let text = l.to_line();
        assert_eq!(
            text,
            r#"{"capped":false,"content":{"mode":"exact"},"decisions":3,"index":3,"inputs":["play 0 t0","end"],"origin":"sts-diff","outcome":"clean","spec":{"deck":[{"id":"Bash"}],"encounter":"Cultist","seed":7},"terminal":"DEATH","v":1}"#
        );
        assert_eq!(ExportLine::parse(&text).unwrap(), l);
        assert!(l.is_replayable());

        let mut e = ExportLine::new(Origin::Env, spec(), vec![]);
        e.content = Content::Masked {
            bits: "AAEC".into(),
        };
        let text = e.to_line();
        assert_eq!(
            text,
            r#"{"content":{"bits":"AAEC","mode":"masked"},"inputs":[],"origin":"env","spec":{"deck":[{"id":"Bash"}],"encounter":"Cultist","seed":7},"v":1}"#
        );
        let back = ExportLine::parse(&text).unwrap();
        assert_eq!(back, e);
        // No outcome: replayable.
        assert!(back.is_replayable());
    }

    #[test]
    fn v2_lines_carry_stop_node_and_runs() {
        // A spec played as an act: v2, with `stop` and `node` restating the spec's.
        let mut spec_v = json::parse(
            r#"{"seed":7,"encounter":"Cultist","deck":[{"id":"Bash"}],"stop":"act_end","node":{"x":2,"y":0}}"#,
        )
        .unwrap();
        let l = ExportLine::new(Origin::StsDiff, spec_v.clone(), vec!["end".into()]);
        assert_eq!(
            (l.stop, l.node, l.version()),
            (Stop::ActEnd, Some((2, 0)), 2)
        );
        let text = l.to_line();
        assert_eq!(
            text,
            r#"{"content":{"mode":"exact"},"inputs":["end"],"node":[2,0],"origin":"sts-diff","spec":{"deck":[{"id":"Bash"}],"encounter":"Cultist","node":{"x":2,"y":0},"seed":7,"stop":"act_end"},"stop":"act_end","v":2}"#
        );
        assert_eq!(ExportLine::parse(&text).unwrap(), l);
        // A run line.
        let mut r = ExportLine::new_run(
            Origin::StsDiff,
            RunStart {
                seed: 9,
                ascension: 20,
                survival: false,
                final_act: false,
                class: crate::generated::enums::PlayerClass::Ironclad,
            },
            Stop::ActEnd,
            vec!["opt 1".into()],
        );
        r.index = Some(4);
        r.terminal = Some("ACT_END".into());
        let text = r.to_line();
        assert_eq!(
            text,
            r#"{"content":{"mode":"exact"},"index":4,"inputs":["opt 1"],"origin":"sts-diff","run":{"ascension":20,"seed":9},"stop":"act_end","terminal":"ACT_END","v":2}"#
        );
        assert_eq!(ExportLine::parse(&text).unwrap(), r);
        // A survival run line (M5, test-only): `run.survival`, written only when true.
        let mut sr = r.clone();
        sr.run = Some(RunStart {
            survival: true,
            ..r.run.unwrap()
        });
        let text = sr.to_line();
        assert!(
            text.contains(r#""run":{"ascension":20,"seed":9,"survival":true}"#),
            "{text}"
        );
        assert_eq!(ExportLine::parse(&text).unwrap(), sr);
        assert!(ExportLine::parse(&text.replace("true}", "1}")).is_err());
        // A final-act run line: `run.final_act`, written only when true.
        let mut fr = r.clone();
        fr.run = Some(RunStart {
            final_act: true,
            ..r.run.unwrap()
        });
        let text = fr.to_line();
        assert!(
            text.contains(r#""run":{"ascension":20,"final_act":true,"seed":9}"#),
            "{text}"
        );
        assert_eq!(ExportLine::parse(&text).unwrap(), fr);
        // A spec at combat_end stays a v1 line, byte for byte.
        if let Value::Obj(m) = &mut spec_v {
            m.remove("stop");
            m.remove("node");
        }
        let v1 = ExportLine::new(Origin::Env, spec_v, vec![]);
        assert_eq!(v1.version(), 1);
        assert!(v1.to_line().contains(r#""v":1"#) && !v1.to_line().contains("stop"));
        // Inconsistent or incomplete v2 lines.
        let bad = [
            // stop differs from spec.stop; node differs from spec.node
            r#"{"v":2,"origin":"env","spec":{"stop":"act_end"},"inputs":[],"content":{"mode":"exact"},"stop":"combat_end"}"#,
            r#"{"v":2,"origin":"env","spec":{"stop":"act_end","node":{"x":1,"y":0}},"inputs":[],"content":{"mode":"exact"},"stop":"act_end","node":[2,0]}"#,
            // v2 without stop; run with a node; both spec and run; run in a v1 line
            r#"{"v":2,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"}}"#,
            r#"{"v":2,"origin":"env","run":{"seed":1},"inputs":[],"content":{"mode":"exact"},"stop":"act_end","node":[0,0]}"#,
            r#"{"v":2,"origin":"env","spec":{},"run":{"seed":1},"inputs":[],"content":{"mode":"exact"},"stop":"act_end"}"#,
            r#"{"v":1,"origin":"env","run":{"seed":1},"inputs":[],"content":{"mode":"exact"}}"#,
            r#"{"v":3,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"},"stop":"act_end"}"#,
        ];
        for b in bad {
            assert!(ExportLine::parse(b).is_err(), "{b}");
        }
    }

    #[test]
    fn only_clean_or_absent_outcomes_are_replayable() {
        let mut l = ExportLine::new(Origin::StsDiff, spec(), vec![]);
        for (o, want) in [
            (None, true),
            (Some("clean"), true),
            (Some("diverged"), false),
            (Some("refused"), false),
            (Some("contract"), false),
        ] {
            l.outcome = o.map(str::to_string);
            assert_eq!(l.is_replayable(), want, "{o:?}");
        }
    }

    #[test]
    fn reads_pre_v1_sts_diff_lines() {
        // The M0 format (`sts-diff --export-inputs` before M1), with `terminal: null`.
        let old = r#"{"capped":true,"decisions":1001,"index":17,"inputs":["end"],"outcome":"clean","spec":{"seed":1},"terminal":null}"#;
        let l = ExportLine::parse(old).unwrap();
        assert_eq!(l.origin, Origin::StsDiff);
        assert_eq!(l.content, Content::Exact);
        assert_eq!(
            (l.index, l.terminal.clone(), l.capped),
            (Some(17), None, Some(true))
        );
        // Written back as v1.
        assert!(l.to_line().contains(r#""v":1"#));
        // A pre-v1 line cannot carry v1-only keys.
        assert!(ExportLine::parse(r#"{"inputs":[],"spec":{},"origin":"env"}"#).is_err());
    }

    #[test]
    fn strict() {
        let ok = r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"}}"#;
        assert!(ExportLine::parse(ok).is_ok());
        let bad = [
            // Wrong version, unknown origin, unknown key, missing content.
            r#"{"v":2,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"}}"#,
            r#"{"v":1,"origin":"gym","spec":{},"inputs":[],"content":{"mode":"exact"}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"},"x":1}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[]}"#,
            // Bad content.
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"masked"}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"masked","bits":""}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact","bits":"A"}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"all"}}"#,
            // Bad types.
            r#"{"v":1,"origin":"env","spec":[],"inputs":[],"content":{"mode":"exact"}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[1],"content":{"mode":"exact"}}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"},"index":-1}"#,
            r#"{"v":1,"origin":"env","spec":{},"inputs":[],"content":{"mode":"exact"},"capped":1}"#,
            "[]",
            "{",
        ];
        for b in bad {
            assert!(ExportLine::parse(b).is_err(), "{b}");
        }
    }

    #[test]
    fn parses_ndjson_with_line_numbers() {
        let a = ExportLine::new(Origin::Env, spec(), vec!["end".into()]).to_line();
        let text = format!("{a}\n\n{{\"v\":1}}\n{a}\n");
        let got: Vec<(usize, bool)> = parse_lines(&text).map(|(n, r)| (n, r.is_ok())).collect();
        assert_eq!(got, [(1, true), (3, false), (4, true)]);
    }
}
