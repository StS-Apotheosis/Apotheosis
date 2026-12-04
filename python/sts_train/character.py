"""Which character a run is: one rule for every tool (the training plumbing for the new characters, 2026-11-23;
notes/design.md "Which character a run is (2026-11-23)").

- **The record is the env config.** A config plays the character its ``"sts"`` block names, ``"character": NAME`` with NAME
  one of `NAMES` (the env's ``CHARACTER_NAMES``, crates/sts-env/src/sts/mod.rs; lower case, exact), and the Ironclad where
  it leaves the key out (the env's own reading, `of_config`). Another game's config (the toy) has no character.
- **A checkpoint's character** is its training record's (`of_checkpoint`): the config its weights were last fitted on,
  ``refit_env_config`` for a distill refit, else ``env_config`` (ppo.py's and distill_train's training config, which the
  fits that start from a file carry along), else the ``env_config`` of its recorded arguments; the Ironclad where none names
  one. So every checkpoint written before this rule, the migrated pi3c10 among them, is the Ironclad's.
- **What a tool plays** (`resolve`) is, in this order: ``--character NAME`` where given (the one way to play another
  character than the checkpoint's: a warm start across characters, a baseline readout; a given config that names another
  character is refused); else the character a given config names, which must be the checkpoint's (refused otherwise,
  naming ``--character``); else the checkpoint's, which a given config that leaves the key out inherits (as it inherits the
  stall rule and the final act: `eval.with_stall`); else, with no checkpoint, the config's own.
- **What is written** (`with_character`): the resolved character into the config the tool plays, so the record names it;
  never the Ironclad where the config leaves the key out, so an Ironclad run's configs, records and command lines are byte
  for byte those of before the rule. The file sampler plays each scenario row's own character and the env refuses the key
  with it: another character than the Ironclad on a file-sampler config is refused here, naming the way out (a Neow config:
  no ``sampler``, ``"neow_fraction": 1.0``).

ppo.py's ``--init-ckpt`` is the checkpoint of a training run (a restart keeps the checkpoint's character; a warm start
across characters says ``--character``), its ``--env-config`` the given config, its ``--eval-env-config`` a second given
config that must agree. Stdlib only."""

from __future__ import annotations

import argparse
import json

NAMES = ("ironclad", "silent", "defect", "watcher")  # the env's CHARACTER_NAMES, in PlayerClass::ALL order
IRONCLAD = "ironclad"
TITLES = {"ironclad": "the Ironclad", "silent": "the Silent", "defect": "the Defect", "watcher": "the Watcher"}


def check_name(name: str, where: str) -> str:
    """``name`` when it is one of `NAMES` (exactly, as the env reads it), else SystemExit naming ``where``."""
    if name not in NAMES:
        raise SystemExit(f"{where}: unknown character {name!r} (have: {', '.join(NAMES)})")
    return name


def _sts(config: dict | None) -> dict | None:
    """The ``"sts"`` block of an sts config (``{}`` when it has none), None for another game's."""
    if config is None or config.get("game", "sts") != "sts":
        return None
    return config.get("sts") or {}


def named(config: dict | None, where: str = "the env config") -> str | None:
    """The character ``config`` names explicitly (its ``"sts": {"character": ...}``), None where it leaves the key out or
    is another game's."""
    sts = _sts(config)
    if sts is None or sts.get("character") is None:
        return None
    return check_name(sts["character"], where)


def of_config(config: dict | None, where: str = "the env config") -> str | None:
    """The character ``config`` plays: the one it names, else the Ironclad; None for another game's config."""
    if _sts(config) is None:
        return None
    return named(config, where) or IRONCLAD


def _as_dict(cfg) -> dict | None:
    if isinstance(cfg, str):
        try:
            cfg = json.loads(cfg)
        except ValueError:
            return None
    return cfg if isinstance(cfg, dict) else None


def of_checkpoint(ckpt: dict, where: str = "the checkpoint") -> str:
    """A checkpoint's character (module docs): its ``refit_env_config``'s, else its ``env_config``'s, else its recorded
    arguments' ``env_config``'s; the Ironclad where none names one."""
    for cfg in (ckpt.get("refit_env_config"), ckpt.get("env_config"), (ckpt.get("args") or {}).get("env_config")):
        cfg = _as_dict(cfg)
        if cfg is not None and _sts(cfg) is not None:
            return named(cfg, where) or IRONCLAD
    return IRONCLAD


def of_checkpoint_file(path: str) -> str:
    """`of_checkpoint` of the file at ``path`` (torch.load memory-mapped on the CPU: its tensors are not read)."""
    import torch

    try:
        ck = torch.load(path, map_location="cpu", weights_only=False, mmap=True)
    except RuntimeError:  # (a file of the legacy format, which cannot be mapped)
        ck = torch.load(path, map_location="cpu", weights_only=False)
    return of_checkpoint(ck, path)


def resolve(stated: str | None, given: dict | None, ckpt: str | None, flag: str = "--env-config",
            ckpt_where: str = "the checkpoint") -> str:
    """The character a tool plays (module docs): ``stated`` (``--character``), else the one ``given`` (the config the caller
    was given, None for none) names, else ``ckpt`` (the checkpoint's, None without one), else the Ironclad. Refuses
    (SystemExit) a given config that names another character than ``stated``, or than ``ckpt`` when nothing is stated."""
    if stated is not None:
        check_name(stated, "--character")
    have = named(given, flag)
    if stated is not None:
        if have is not None and have != stated:
            raise SystemExit(f"{flag} names {TITLES[have]} (\"character\": \"{have}\") and --character {stated}: they must agree "
                             f"(leave the key out of {flag}, it takes --character's)")
        return stated
    if have is not None:
        if ckpt is not None and have != ckpt:
            raise SystemExit(f"{flag} names {TITLES[have]} (\"character\": \"{have}\"), but {ckpt_where} is {TITLES[ckpt]}'s (its "
                             f"training config's character): give --character {have} to play {TITLES[have]} with these weights, "
                             f"or leave the key out to play the checkpoint's")
        return have
    return ckpt if ckpt is not None else IRONCLAD


def with_character(config: dict, name: str, flag: str = "the env config") -> dict:
    """``config`` playing ``name``: the key written into its ``"sts"`` block (a copy), ``config`` itself where it already
    plays it (the Ironclad where the key is left out: never written) or is another game's. The file sampler, which plays
    each row's own character, is refused another character than the Ironclad (SystemExit naming ``flag``)."""
    sts = _sts(config)
    if sts is None:
        if name != IRONCLAD:
            raise SystemExit(f"{flag} is the {config.get('game')!r} game's: it has no character to play {TITLES[name]}")
        return config
    if of_config(config, flag) == name:
        return config
    if sts.get("sampler") == "file":
        raise SystemExit(f"{flag} draws its starts from a scenario file (\"sampler\": \"file\"), whose rows each play their own "
                         f"character (the env refuses the \"character\" key with it), so it cannot play {TITLES[name]}: play "
                         f"{TITLES[name]} from Neow (no \"sampler\" or \"scenarios\", \"neow_fraction\": 1.0, "
                         f"\"character\": \"{name}\")")
    out = {k: v for k, v in sts.items() if k != "character"}
    if name != IRONCLAD:
        out["character"] = name
    return {**config, "sts": out}


def played(config: dict, given: dict | None, stated: str | None, ckpt: dict | None, flag: str = "--env-config",
           ckpt_where: str = "the checkpoint") -> tuple[dict, str]:
    """The checkpoint tools' one call: ``config`` (the config about to be played: ``given``, or the checkpoint's own where
    none was given) with the character `resolve` decides from ``stated`` (``--character``), ``given`` and ``ckpt`` (the
    checkpoint's dict, None for none) written in (`with_character`); returns ``(config, character)``."""
    name = resolve(stated, given, None if ckpt is None else of_checkpoint(ckpt, ckpt_where), flag, ckpt_where)
    return with_character(config, name, flag if given is not None else f"{ckpt_where}'s env config"), name


def check_record(record: dict | None, ckpt: dict, stated: str | None = None, what: str = "the games' recorded env config",
                 ckpt_where: str = "the checkpoint") -> str | None:
    """A tool that replays recorded games (a trace set's, a dump's, a plan's config: the record, played as recorded) with a
    checkpoint: the record's character (`of_config`: no key, the Ironclad's games), which the checkpoint must be, or
    ``stated`` (``--character``, where the tool has it) must name (a play across characters). Returns it (None for another
    game's record); SystemExit otherwise."""
    return check_record_of(record, of_checkpoint(ckpt, ckpt_where), stated, what, ckpt_where)


def check_record_of(record: dict | str | None, mine: str, stated: str | None = None, what: str = "the games' recorded env config",
                    ckpt_where: str = "the checkpoint") -> str | None:
    """`check_record` with the checkpoint's character ``mine`` already read (`of_checkpoint`, `of_checkpoint_file`): for a
    tool that checks many records against one checkpoint."""
    rec = of_config(_as_dict(record), what)
    if rec is None:
        return None
    if stated is not None and stated != rec:
        raise SystemExit(f"{what} plays {TITLES[rec]}'s games: --character {stated} names another")
    if stated is None and mine != rec:
        raise SystemExit(f"{what} plays {TITLES[rec]}'s games, {ckpt_where} is {TITLES[mine]}'s (its training config's "
                         f"character): a play across characters needs --character {rec} where the tool has it")
    return rec


def json_with(text: str, name: str, flag: str) -> str:
    """`with_character` on a JSON config argument (ppo.py's): the text unchanged where nothing is written."""
    config = json.loads(text)
    out = with_character(config, name, flag)
    return text if out is config else json.dumps(out)


def note(name: str, stated: str | None, ckpt: str | None, ckpt_where: str = "the checkpoint") -> str | None:
    """A start-up line for a tool: None for the Ironclad played by an Ironclad checkpoint (or none), so an Ironclad run's
    output is that of before; else which character plays and why."""
    if name == IRONCLAD and ckpt in (None, IRONCLAD):
        return None
    why = "--character" if stated is not None else ("the checkpoint's" if ckpt == name else "the env config's")
    across = f"; {ckpt_where} is {TITLES[ckpt]}'s: a play across characters" if ckpt is not None and ckpt != name else ""
    return f"character: {TITLES[name]} ({why}{across})"


def add_argument(p: argparse.ArgumentParser, what: str = "the games") -> None:
    """``--character NAME`` (default None: the rule's resolution)."""
    p.add_argument("--character", default=None, choices=NAMES,
                   help=f"the character {what} play (sts_train.character's rule: default the checkpoint's, which a given "
                   "--env-config that leaves the key out inherits and one that names another is refused; given, it is "
                   "written into the config, and a checkpoint of another character plays it: a play across characters)")
