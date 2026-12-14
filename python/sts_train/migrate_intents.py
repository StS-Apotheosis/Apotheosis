"""Encoding draft 17's migration of a checkpoint: the INTENT tokens (schema 2.1's ``intents`` table; the spec
docs/research/2026-12-11-runic-dome/intents-table-spec.md section 2.4; `encoding.model`'s module docs "The INTENT gate").

A checkpoint of before draft 17 (encoder draft 16) lacks what the draft adds to the state dict: every attention block's
``beta_intent``, the tables ``E_imove`` and ``E_when``, INTENT's row of ``E_type`` and its mixer, seventeen number keys and
four flags. It is migrated once, by name, function-preserving: the gate closed, so the migrated network builds no INTENT
token and computes the checkpoint's function to the bit.

**What is here** (the encoder's part, built with draft 17):

- `pre_intents`, `pre_intents_refusal`: the recogniser of a checkpoint of before and the message every loader raises for
  one. The loaders reach it through `migrate_switch.pre_switch_refusal` (the guard each of them already calls before a
  load or a growth: `eval.load_checkpoint`, `eval.grow_state`, `ppo`, `distill_train`, `pi.fit`, `pi.vturn`, `wfit`,
  `wnet`, `encoding.v2`), which names this script for a draft-16 file after it has ruled out a pre-switch one.
- `migrate_state`: **the tensor rule**, a pure function of two state dicts (the checkpoint's and a new build's, which
  gives the names and shapes): `RULES` in words. `strip_state` is its inverse view (a new build's state dict as draft
  16 had it), which `migrate_switch.migrate_state` uses to carry a pre-switch checkpoint to this encoder in one run.

**The command line** (the migration's own part; CPU, float32, torch):

    uv run python -m sts_train.migrate_intents inspect CKPT [CKPT ...]
    uv run python -m sts_train.migrate_intents migrate --list IN        # the dry run: prints, writes nothing
    uv run python -m sts_train.migrate_intents migrate IN OUT
    uv run python -m sts_train.migrate_intents states --games DIR --out STATES.npz [--plan STATES.npz [--every K]]
    uv run python -m sts_train.migrate_intents record --ckpt CKPT --states STATES.npz --out REF.npz
    uv run python -m sts_train.migrate_intents check --migrated OUT --ref REF.npz --ref-states OLD.npz --states NEW.npz --out CHECK.json

- **``migrate IN OUT``** reuses `migrate_switch`'s machinery (its formats, `recognise`, `load_ckpt`, the rule per top-level
  key, `model_sha256`): a policy-like or a W-like file (a V fit's is W-like) of encoder draft 16 becomes one of draft 17,
  **closed**. ``model`` is migrated by `migrate_state` and held against the checkpoint a second time (`carried_differences`:
  the migrated state as draft 16 had it is the checkpoint's, tensor for tensor), loaded strictly into a new build of the
  file's own arguments, which must then read closed; ``whead`` is carried after it loads strictly into that build's ``w``;
  the schema keys are rewritten to the env's (a model is built on its checkpoint's schema, and an opened gate needs the
  ``intents`` table there); the arguments and the run records are carried verbatim. **Every optimizer state is dropped**
  (`migrate_switch.OPTIMIZER_KEYS`: ``opt``, ``pi3c_opt``, ``optimizer``; any other key that holds an optimizer's state
  stops the script by name), as at the switch: the states are positional over the trained parameters, and draft 17 puts
  new parameters among them (every block's ``beta_intent``, the new tables), so a fit that goes on from a migrated file
  starts **every** parameter's optimizer state afresh (``wfit --resume`` builds a new AdamW when the file holds no
  ``opt``); the record lists each dropped key with its counts. An averaged copy (``final_ema.pt``, a run's ``ema/<name>``)
  is a file of the same formats and migrates as one; a stopped run's ``ema_shadow`` (tensors under a key no rule names) is
  refused unless ``--carry``, as at the switch. Written beside OUT: ``<OUT's stem>.json`` (the record, the key table, the
  tensor rows that are not plain copies, both sha256s) and a line of `SHA_TABLE`. IN is never overwritten.
- **The record ``migrated_from``** (`MIGRATION`). ``sha256``, ``file``, ``bytes``, ``format`` name **the original the
  network's function comes from**, and ``model_sha256`` the migrated model's digest (`migrate_switch.model_sha256`): the
  two fields the bridge's guards read (`sts_bridge.search.untrained_critics`, the release tool's ``check_model``), with
  the meaning they had. For a file that is itself a migration (its own ``migrated_from.model_sha256`` is its model's
  digest: the champion triplet of the 2026-12-02 switch) the original is **that record's**, so the guards go on naming the
  pre-switch file; for any other file (a fit, which carries its start's record: its model is its own) the original is the
  file itself. ``of`` names the file this run read (sha256, bytes, its model's digest), ``previous`` holds the record the
  file carried, verbatim; then the schema pairs, this script's version and commit, the gate's value and block count, the
  dropped keys.
- **Refused, by name, nothing written:** a file torch cannot read; a file of neither family; a pre-switch file
  (`migrate_switch` carries it to draft 17 in one run); a file that is not of before draft 17 (already migrated: its
  blocks have a ``beta_intent``); a policy-like file whose schema pair is not schema 2.0's (`PRE_INTENTS`); an env without
  the ``intents`` table; OUT that exists (``--overwrite``) or is IN.
- **``inspect``**: `migrate_switch`'s listing, and which draft the file is of (16: to migrate; 17: its gate, closed or the
  range of its values).
- **The three checks of the spec's 2.4** on recorded states. ``states`` replays stored games (a directory with
  ``worlds.parquet``: ``game``, ``arm``, ``actions``, ``dome_k``; ``games.parquet``: ``game``, ``seed``; ``summary.json``:
  ``env_config``; the chapter's stage 0 kept them) through `sts_env._native.EnvEpisode` and keeps a few decisions of every
  fight-on decision's (act, room kind) cell a game: one set without Runic Dome (the ``greedy`` arm, ``runic_dome`` 0), one
  under it (the ``dome`` arm after its forced take); ``--plan`` takes another states file's (game, arm, step) instead, so
  the env of before and the env of now record the same decisions. ``record`` writes a network's outputs on a states file
  (masked logits, the routed value, both critics with two stacks, a W fit's own logit; with the encoder's deduplication
  off and on; `BATCH` rows a pass, the padded layout, float32). **``states`` and ``record`` read nothing of draft 17 and
  import this package by its absolute name**, so a checkout of before the draft runs them from this file by path
  (``python -P <this file> record ...`` in that checkout's environment): the reference of an unmigrated network, which
  this code refuses to load, is recorded there, on the same host at the same thread count. ``check``: (1) the old tables
  of the two states files equal outside the columns schema 2.1 adds (`NEW_COLUMNS`, the row hashes that follow them) and
  the one pair it corrects under Runic Dome (`DOME_CORRECTED`: counted, its states judged apart; any other column that
  differs is UNEXPECTED and fails), and the migrated network's outputs equal to the reference's **bit for bit** with the
  deduplication off, on the reference's own rows and on the new env's (with it on: a report, `DEDUP_NOTE`); (2) with
  `TransformerAgent.force_intents` under the closed gate, the largest difference from (1)'s outputs; (3) per gate value
  (`GATES`) and set: the mean and 95th-percentile KL of the closed policy from the opened one over the legal actions, the
  share of states whose greedy action changes, the mean absolute and mean signed change of each value. Its json holds
  all of it, the corrected cells by monster among them (`corrected_detail`).

**The rule** (`RULES`; the spec's 2.4). Each tensor of the new build, by name:

- ``<block>.beta_intent`` (one per attention block, beside its ``beta_same``): `spec_data.INTENT_GATE_CLOSED` on every head;
- ``encoder.tables.cat.E_type``: the checkpoint's rows by type name (INTENT is code 10 in every configuration: rows 0-9
  stay, the rows from 10 move up by one), and INTENT's row a copy of MONSTER's;
- ``encoder.tables.cat.E_imove``: a copy of the checkpoint's ``E_move1``; ``encoder.tables.cat.E_when``: zero;
- ``encoder.tables.num.<key>`` for the keys of `inventory.draft17_keys` (PLAYER's four incoming numbers, ``intent.p``, the
  twelve ``intent.i_*``) and ``encoder.tables.flag.<flag>`` for `inventory.draft17_flags`: zero;
- ``encoder.mixer.INTENT.*``: copies of the checkpoint's ``encoder.mixer.MONSTER.*``;
- every other tensor: the checkpoint's, which must have it under the same name and shape.

A model built from scratch starts at the same values from its own draws (`encoding.model.Tables`, `TokenEncoder`, `Block`).
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

REFUSAL = ("a checkpoint of before the INTENT tokens (encoder draft 16): migrate it with `python -m sts_train.migrate_intents`")
E_TYPE = "encoder.tables.cat.E_type"
GATE = ".beta_intent"  # every attention block's gate, beside its ...
RELATION = ".beta_same"  # ... relation scalars: a state dict with the one and without the other is of before draft 17
MIXER = "encoder.mixer."
# The rule's lines, for a report (`migrate_state`'s rows name one each).
RULES = {
    "closed": "the INTENT gate: -30 on every head (spec_data.INTENT_GATE_CLOSED)",
    "type rows": "E_type: the checkpoint's rows by type name, INTENT's a copy of MONSTER's",
    "copy of": "a copy of another of the checkpoint's tensors (E_imove of E_move1, INTENT's mixer of MONSTER's)",
    "zero": "zero (E_when, the new number keys and flags)",
    "copied": "the checkpoint's tensor",
}


def _state(ck):
    """The model's state dict of a loaded checkpoint (its ``model``), or ``ck`` itself when it is a bare state dict."""
    if not isinstance(ck, dict):
        return None
    return ck["model"] if isinstance(ck.get("model"), dict) else ck


def pre_intents(ck) -> str | None:
    """**The recogniser of a checkpoint of before draft 17**: why ``ck`` is one, or None. ``ck``: a loaded checkpoint
    dictionary of any format (its ``model`` is read) or a bare state dict. By its tensors: attention blocks (a
    ``.beta_same``) none of which has a ``.beta_intent``. A file without attention blocks (the MLP agent's, a deck
    evaluator's) is not one."""
    state = _state(ck)
    if state is None:
        return None
    names = [k for k in state if isinstance(k, str)]
    blocks = [k for k in names if k.endswith(RELATION)]
    if blocks and not any(k.endswith(GATE) for k in names):
        return f"its {len(blocks)} attention blocks have no beta_intent (the first: {blocks[0][: -len(RELATION)]})"
    return None


def pre_intents_refusal(ck, path: str = "the checkpoint") -> str | None:
    """The guards' message for a checkpoint of before draft 17 (`pre_intents`), naming this script; None for any other."""
    why = pre_intents(ck)
    return None if why is None else f"{path} is {REFUSAL} ({why})"


def _tname(kind: str, key: str) -> str:
    """The state dict's name of a table (``cat``), a number key (``num``) or a flag (``flag``) of the spec."""
    return f"encoder.tables.{kind}." + key.replace(".", "__")


def _type_rows() -> tuple[int, int]:
    """``(INTENT's row of E_type, the row it copies)``: the types' codes, the same in every configuration."""
    from .encoding import inventory
    from .encoding import spec_data as S

    types = inventory.token_types(meta=True, paths=True, s=True)
    ((new, old),) = S.DRAFT17_TYPE_FROM.items()
    return types.index(new), types.index(old)


def new_tensor_rules(names) -> dict[str, tuple[str, str | None]]:
    """``{name: (rule, source)}`` for the tensors among ``names`` (a new build's state dict) that draft 17 adds: "closed",
    "zero", or "copy of" with the name of the checkpoint's tensor it copies. ``E_type`` is not among them (it exists
    before and after: `migrate_state` maps its rows)."""
    from .encoding import inventory
    from .encoding import spec_data as S

    zero = {_tname("cat", t) for t in S.DRAFT17_ZERO_TABLES} | {_tname("num", k) for k in inventory.draft17_keys()} | {
        _tname("flag", f) for f in inventory.draft17_flags()}
    copies = {_tname("cat", new): _tname("cat", old) for new, old in S.DRAFT17_COPY_TABLES.items()}
    out: dict[str, tuple[str, str | None]] = {}
    for name in names:
        if name.endswith(GATE):
            out[name] = ("closed", None)
        elif name in zero:
            out[name] = ("zero", None)
        elif name in copies:
            out[name] = ("copy of", copies[name])
        else:
            for new, old in S.DRAFT17_TYPE_FROM.items():
                if name.startswith(MIXER + new + "."):
                    out[name] = ("copy of", MIXER + old + "." + name[len(MIXER + new + "."):])
    return out


def migrate_state(old: dict, fresh: dict) -> tuple[dict, list[tuple[str, str, str]], list[str]]:
    """**The tensor rule** (module docs): the state dict of a draft-16 checkpoint (``old``) as the new build's (``fresh``: a
    draft-17 agent's own state dict of the checkpoint's arguments, which gives the names, shapes and dtypes), tensor by
    tensor, by name: ``(state, rows, refusals)``. ``rows``: ``(name, rule, detail)`` for every tensor that is not a plain
    copy; ``refusals``: every reason the state cannot be migrated (then ``state`` is incomplete). The state's order is the
    new build's."""
    import torch

    from .encoding import spec_data as S

    rules = new_tensor_rules(fresh)
    intent, monster = _type_rows()
    out: dict = {}
    rows: list[tuple[str, str, str]] = []
    refusals: list[str] = []
    for name, new in fresh.items():
        mine = old.get(name)
        if name in rules:
            rule, src = rules[name]
            if mine is not None:
                refusals.append(f"{name}: the checkpoint already has this tensor, which draft 17 adds: not a checkpoint of before it")
            elif rule == "closed":
                out[name] = torch.full_like(new, S.INTENT_GATE_CLOSED)
                rows.append((name, rule, f"{S.INTENT_GATE_CLOSED:g} on {new.numel()} heads"))
            elif rule == "zero":
                out[name] = torch.zeros_like(new)
                rows.append((name, rule, f"{list(new.shape)}"))
            else:
                theirs = old.get(src)
                if theirs is None or tuple(theirs.shape) != tuple(new.shape):
                    refusals.append(f"{name}: starts as a copy of {src}, which the checkpoint "
                                    + ("lacks" if theirs is None else f"has as {list(theirs.shape)}, not {list(new.shape)}"))
                else:
                    out[name] = theirs.detach().clone()
                    rows.append((name, rule, src))
        elif mine is None:
            refusals.append(f"{name}: the new build has this tensor and the checkpoint lacks it; draft 17 does not add it")
        elif name == E_TYPE:
            if mine.shape[0] + 1 != new.shape[0] or tuple(mine.shape[1:]) != tuple(new.shape[1:]) or mine.shape[0] < intent:
                refusals.append(f"{name}: the checkpoint's {list(mine.shape)} is not the new build's {list(new.shape)} less INTENT's row")
            else:
                out[name] = torch.cat([mine[:intent], mine[monster : monster + 1], mine[intent:]]).detach().clone()
                rows.append((name, "type rows", f"rows 0-{intent - 1} stay, rows {intent}-{mine.shape[0] - 1} move up by one, row "
                                                f"{intent} (INTENT) a copy of row {monster} (MONSTER)"))
        elif tuple(mine.shape) != tuple(new.shape) or mine.dtype != new.dtype:
            refusals.append(f"{name}: {list(mine.shape)} {mine.dtype} in the checkpoint, {list(new.shape)} {new.dtype} in the new build; "
                            "draft 17 does not change it")
        else:
            out[name] = mine
    extra = [k for k in old if k not in fresh]
    if extra:
        refusals.append(f"the checkpoint has {len(extra)} tensors the new build lacks: {extra[:8]}{' ...' if len(extra) > 8 else ''}")
    return out, rows, refusals


def strip_state(fresh: dict) -> dict:
    """A draft-17 state dict as draft 16 had it (`migrate_state`'s inverse view): without the tensors draft 17 adds
    (`new_tensor_rules`), ``E_type`` without INTENT's row. What `migrate_switch.migrate_state` holds a pre-switch
    checkpoint against before `migrate_state` adds draft 17's part."""
    import torch

    rules = new_tensor_rules(fresh)
    intent, _monster = _type_rows()
    out = {k: v for k, v in fresh.items() if k not in rules}
    if E_TYPE in out:
        t = out[E_TYPE]
        out[E_TYPE] = torch.cat([t[:intent], t[intent + 1 :]])
    return out


# ---- the command line's part: the file migration (module docs "The command line") ------------------------------------
MIGRATION = "migrate_intents.migrate/1"  # ``migrated_from.script``: this script's version
# The env's schema pair before draft 17 (schema 2.0): a policy-like file to migrate holds it.
PRE_INTENTS = {"version": [2, 0], "schema_hash": "4f61020840b917f3", "static_digest": "7b9c48c0aa9c2aa3"}
SHA_TABLE = "migrate_intents.sha256.txt"  # beside the outputs: a line ``old sha256 -> new sha256`` per migration


class MigrationError(SystemExit):
    """A file ``migrate`` or ``check`` refuses (a SystemExit: the command line prints the message and exits 1)."""


def carried_differences(old: dict, new: dict, limit: int = 12) -> list[str]:
    """**The migrated state against the checkpoint, a second pass written apart from `migrate_state`**: why ``new`` is not
    ``old`` with draft 17's part added, a line each (empty: it is). Every tensor of the checkpoint equal under its name
    (``E_type``: its rows around INTENT's); every tensor the checkpoint lacks at its rule's value (the gate at
    `spec_data.INTENT_GATE_CLOSED` on every head, the zero tables zero, a copy equal to its source in the checkpoint);
    INTENT's row of ``E_type`` MONSTER's; no tensor besides."""
    import torch

    from .encoding import spec_data as S

    out: list[str] = []
    intent, monster = _type_rows()
    rules = new_tensor_rules(new)
    for name, t in old.items():
        n = new.get(name)
        if n is None:
            out.append(f"{name}: the migrated state lacks it")
        elif name == E_TYPE:
            if n.shape[0] != t.shape[0] + 1 or not torch.equal(n[:intent], t[:intent]) or not torch.equal(n[intent + 1 :], t[intent:]):
                out.append(f"{name}: the checkpoint's rows are not the migrated state's around row {intent}")
            elif not torch.equal(n[intent], t[monster]):
                out.append(f"{name}: row {intent} (INTENT) is not the checkpoint's row {monster} (MONSTER)")
        elif n.shape != t.shape or n.dtype != t.dtype or not torch.equal(n, t):
            out.append(f"{name}: not the checkpoint's tensor")
    for name, n in new.items():
        if name in old:
            continue
        rule, src = rules.get(name, (None, None))
        if rule == "closed":
            if not bool((n == S.INTENT_GATE_CLOSED).all()):
                out.append(f"{name}: not {S.INTENT_GATE_CLOSED:g} on every head")
        elif rule == "zero":
            if bool(n.any()):
                out.append(f"{name}: not zero")
        elif rule == "copy of":
            if src not in old or n.shape != old[src].shape or not torch.equal(n, old[src]):
                out.append(f"{name}: not a copy of the checkpoint's {src}")
        else:
            out.append(f"{name}: a tensor the checkpoint lacks and draft 17 does not add")
    return out[:limit] + ([f"... and {len(out) - limit} more"] if len(out) > limit else [])


def key_rules(ck: dict, carry: tuple[str, ...] = ()) -> tuple[list[tuple[str, str, str]], list[str], list[dict]]:
    """The rule per top-level key, `migrate_switch.key_rules`' lines (its key lists) but for ``migrated_from``, which a file
    of after the switch may hold and which the new record takes in (module docs "The record"): ``(rows, refusals,
    dropped)``; ``dropped``: per dropped optimizer key its counts (``states``, ``groups``, ``parameters``)."""
    import torch

    from . import migrate_switch as MS

    rows, refusals, dropped = [], [], []
    tensor = lambda v: isinstance(v, torch.Tensor)  # noqa: E731
    for key in ck:
        k, v = str(key), ck[key]
        if k == "model":
            rows.append((k, "the agent's state dict", "MIGRATED tensor by tensor, by name (the tensor table)"))
        elif k == "whead":
            rows.append((k, "a second state dict (the W head)", "CARRIED verbatim, after it loads strictly into the new build's w"))
        elif k in MS.OPTIMIZER_KEYS:
            if MS._opt_like(v):
                d = {"key": k, "states": len(v["state"]), "groups": len(v["param_groups"]),
                     "parameters": sum(len(g.get("params", ())) for g in v["param_groups"])}
                said = f" ({d['states']} parameter states, {d['groups']} groups over {d['parameters']} parameters)"
            else:
                d, said = {"key": k, "states": None, "groups": None, "parameters": None}, " (it holds None)" if v is None else ""
            dropped.append(d)
            rows.append((k, "optimizer state", "DROPPED" + said + ": positional over the trained parameters, and draft 17 adds parameters "
                         "among them; a fit that goes on from the migrated file starts every parameter's state afresh"))
        elif k in MS.SCHEMA_KEYS:
            rows.append((k, "schema identity", "REWRITTEN to the env's"))
        elif k == "migrated_from":
            rows.append((k, "an earlier migration's record", "REPLACED by this migration's, which keeps it as `previous`"))
        elif MS._holds(v, MS._opt_like):
            rows.append((k, "optimizer state under a key this script does not name", "REFUSED"))
            refusals.append(f"the key {k!r} holds an optimizer's state_dict ('state' and 'param_groups'), which is positional: "
                            f"this script drops {list(MS.OPTIMIZER_KEYS)} and knows no other; nothing was written")
        elif k in MS.ARGUMENT_KEYS:
            rows.append((k, "arguments", "CARRIED verbatim"))
        elif k in MS.RECORD_KEYS:
            rows.append((k, "run record", "CARRIED verbatim"))
        elif MS._holds(v, tensor) and k not in carry:
            rows.append((k, "unknown, holds tensors", "REFUSED"))
            refusals.append(f"the unknown key {k!r} holds tensors (a state this script has no rule for: a tensor by the old names "
                            f"would pass unseen); carry it as it is with --carry {k}")
        else:
            rows.append((k, "unknown", "CARRIED verbatim (unknown: listed)" + (" by --carry" if k in carry else "")))
    if "migrated_from" not in ck:
        rows.append(("migrated_from", "added", "this migration's record"))
    return rows, refusals, dropped


def plan(src: str, carry: tuple[str, ...] = ()) -> dict:
    """What ``migrate`` would do with ``src``, and the migrated checkpoint when nothing refuses (module docs): a report
    dict with ``keys`` (key, kind, action), ``tensors`` (name, rule, detail: the ones that are not plain copies),
    ``refusals`` (empty: it migrates), ``format``, ``schema`` (from, to), ``migrated_from`` and ``out`` (the migrated
    checkpoint, or None). Writes nothing. `MigrationError` for a file torch cannot read or of neither family."""
    import torch
    import sts_env

    from . import migrate_switch as MS
    from .encoding import spec_data as S
    from .source import source_info

    try:
        digest, size = MS.sha256(src), Path(src).stat().st_size
        ck = MS.load_ckpt(src)
        fmt, _unlisted, missing = MS.recognise(ck, src, strict=False)
    except OSError as e:
        raise MigrationError(f"migrate_intents: {src} cannot be read: {type(e).__name__}: {e}") from None
    except SystemExit as e:  # (`migrate_switch`'s UnreadableError and FormatError, under this script's name)
        raise MigrationError(str(e).replace("migrate_switch:", "migrate_intents:", 1)) from None
    rep: dict = {"src": str(src), "sha256": digest, "bytes": size, "format": fmt.name, "family": fmt.family, "written_by": fmt.written_by,
                 "notes": [], "tensors": [], "out": None, "whead": None, "counts": {}}
    if missing:
        rep["notes"].append(f"it lacks keys its format holds: {missing} (run records: nothing to carry)")
    rep["keys"], refusals, dropped = key_rules(ck, carry)
    env_schema = sts_env.VecEnv(1, num_threads=1).schema()
    to, own = MS._schema_pair(env_schema), MS._pair_of(ck)
    rep["schema"] = {"from": own, "to": to}
    state = ck.get("model")
    prev = ck.get("migrated_from") if isinstance(ck.get("migrated_from"), dict) else None
    # Step 1: the source is a checkpoint of encoder draft 16 (schema 2.0), no other.
    before = MS.pre_switch(ck)
    why16 = pre_intents(ck)
    if before is not None:
        refusals.append(f"it is {MS.REFUSAL} ({before}): that script carries it to draft 17 in one run")
    elif why16 is None:
        gates = [k for k in (state if isinstance(state, dict) else {}) if isinstance(k, str) and k.endswith(GATE)]
        refusals.append("it is not a checkpoint of before the INTENT tokens: "
                        + (f"its {len(gates)} attention blocks have a beta_intent (encoder draft 17: already migrated"
                           + (f" by this script from sha256 {prev.get('of', {}).get('sha256')}" if prev and prev.get("script") == MIGRATION else "")
                           + ", or trained at it)" if gates else "its model has no attention blocks (not the transformer agent's)"))
    elif own is not None and own != PRE_INTENTS:
        refusals.append(f"its schema pair is {own}, not schema 2.0's {PRE_INTENTS}: this script migrates encoder draft 16 (schema "
                        "2.0) alone")
    if "intents" not in env_schema.tables:
        refusals.append(f"the env is {to}, without the intents table: `migrate` runs at encoder draft 17's commit or after it")
    args = ck.get("init_args") if fmt.family == "w" else ck.get("args")
    new_state = None
    if not isinstance(state, dict) or not MS._is_state_dict(state):
        refusals.append("its 'model' is not a state dict (a dictionary of tensors)")
    elif not refusals:
        try:
            agent, _tables, _schema = MS._new_build(args)  # (no value of draft 17 is drawn: the seed decides nothing kept)
        except SystemExit as e:
            raise MigrationError(str(e).replace("migrate_switch:", "migrate_intents:", 1)) from None
        fresh = agent.state_dict()
        new_state, rows, bad = migrate_state(state, fresh)
        rep["tensors"] = rows
        rep["counts"] = {"file": len(state), "new": len(fresh), "copied": len(fresh) - len(rows)}
        refusals += bad
        if not bad:
            diffs = carried_differences(state, new_state)
            if diffs:
                refusals.append("the migrated state is not the checkpoint's with draft 17's part added:\n      " + "\n      ".join(diffs))
            try:  # (the whole state, strictly: every tensor of the new build, none besides)
                agent.load_state_dict(new_state)
            except RuntimeError as e:
                refusals.append(f"the migrated state does not load strictly into the new build: {str(e)[:400]}")
            else:
                if agent.intents_open or "intents" in agent.tables:
                    refusals.append("the new build with the migrated state loaded does not read closed")
                rep["gate"] = {"value": float(S.INTENT_GATE_CLOSED), "blocks": len(agent.gate_blocks()),
                               "heads": int(agent.intent_gate().numel()), "open": bool(agent.intents_open)}
            if "whead" in ck:
                try:
                    agent.w.load_state_dict(ck["whead"])
                    rep["whead"] = f"{len(ck['whead'])} tensors, loads strictly into the new build's w"
                except (RuntimeError, AttributeError, TypeError) as e:
                    refusals.append(f"whead does not load strictly into the new build's w: {str(e)[:400]}")
    # The record (module docs "The record"): the original is the earlier record's when this file is itself a migration.
    old_digest = MS.model_sha256(state) if isinstance(state, dict) and MS._is_state_dict(state) else None
    itself = bool(prev and prev.get("sha256") and prev.get("model_sha256") and prev.get("model_sha256") == old_digest)
    root = prev if itself else {"sha256": digest, "file": Path(src).name, "bytes": size, "format": fmt.name}
    known = set(MS.OPTIMIZER_KEYS + MS.SCHEMA_KEYS + MS.ARGUMENT_KEYS + MS.RECORD_KEYS) | {"model", "whead", "migrated_from"}
    src_info = source_info()
    rep["migrated_from"] = {
        "script": MIGRATION, "sha256": root.get("sha256"), "file": root.get("file"), "bytes": root.get("bytes"), "format": root.get("format"),
        "original": "the earlier record's (this file is itself a migration: its model is that record's)" if itself else "the file itself",
        "of": {"sha256": digest, "file": Path(src).name, "bytes": size, "format": fmt.name, "model_sha256": old_digest},
        "previous": prev, "draft": {"from": 16, "to": 17}, "schema": {"from": own, "to": to},
        "source": {k: src_info.get(k) for k in ("commit", "dirty", "from")}, "torch": torch.__version__,
        "gate": rep.get("gate"), "dropped": [d["key"] for d in dropped], "dropped_states": dropped,
        "unknown_keys": [str(k) for k in ck if str(k) not in known],
    }
    rep["refusals"] = refusals
    if not refusals:
        out = {}
        for k, v in ck.items():
            if str(k) in MS.OPTIMIZER_KEYS:
                continue
            out[k] = new_state if k == "model" else v
        for k, v in (("schema_hash", env_schema.schema_hash), ("schema_raw", env_schema.raw), ("static_digest", env_schema.static_digest)):
            if k in out:
                out[k] = v
        rep["migrated_from"]["model_sha256"] = MS.model_sha256(new_state)
        out["migrated_from"] = rep["migrated_from"]
        rep["out"] = out
    return rep


def plan_lines(rep: dict) -> list[str]:
    """The printed tables of a `plan`: the file, its format, the schema pairs, the key table, the tensors that are not
    plain copies (by rule), the record's original, the refusals."""
    from . import migrate_switch as MS

    out = [f"file {rep['src']}", f"  sha256 {rep['sha256']}, {rep['bytes']} bytes",
           f"  format {rep['format']} ({rep['family']}-like; {rep['written_by']})"]
    out += [f"  note: {n}" for n in rep["notes"]]
    own = rep["schema"]["from"]
    out.append(f"  schema {MS._pair_text(own)} -> {MS._pair_text(rep['schema']['to'])}"
               + ("" if own is not None else " (a W-like file holds none: its model's names and shapes are held to draft 16's instead)"))
    w = max(len(k) for k, _, _ in rep["keys"])
    wk = max(len(kind) for _, kind, _ in rep["keys"])
    out.append("  keys (each in one line of the rule table):")
    out += [f"    {k:<{w}}  {kind:<{wk}}  {action}" for k, kind, action in rep["keys"]]
    if rep.get("whead"):
        out.append(f"  whead: {rep['whead']}")
    if rep["tensors"]:
        by_rule: dict[str, int] = {}
        for _n, rule, _d in rep["tensors"]:
            by_rule[rule] = by_rule.get(rule, 0) + 1
        c = rep["counts"]
        out.append(f"  tensors of model ({c.get('file')} in the file, {c.get('new')} in the new build): copied {c.get('copied')} | "
                   + " | ".join(f"{rule}: {n}" for rule, n in by_rule.items()))
        out += [f"    {name}: {rule} ({detail})" for name, rule, detail in rep["tensors"]]
    mf = rep["migrated_from"]
    out.append(f"  migrated_from: the original {mf['file']} (sha256 {mf['sha256']}): {mf['original']}"
               + ("; the record the file carried is kept as `previous`" if mf["previous"] else ""))
    if rep["refusals"]:
        out.append(f"  REFUSED ({len(rep['refusals'])}): nothing is written")
        out += [f"    - {r}" for r in rep["refusals"]]
    else:
        out.append("  nothing refused: `migrate IN OUT` writes the migrated file, its gate closed")
    return out


def migrate(src: str, dst: str | None = None, carry: tuple[str, ...] = (), overwrite: bool = False) -> dict:
    """``migrate`` (module docs): the `plan` of ``src``, and with ``dst`` the migrated file written there (never over
    ``src``, never over an existing file unless ``overwrite``), its record ``<dst's stem>.json`` beside it and a line
    ``old sha256 -> new sha256`` appended to `SHA_TABLE` there. `MigrationError`, the refusals listed, when the plan
    refuses; then nothing is written. ``dst`` None: the dry run (``--list``); the caller reads ``refusals``."""
    import os

    import torch

    from . import migrate_switch as MS

    if dst is not None:
        d = Path(dst)
        if d.exists() and os.path.samefile(src, d):
            raise MigrationError(f"migrate_intents migrate: OUT is IN ({src}): the source is never overwritten")
        if d.exists() and not overwrite:
            raise MigrationError(f"migrate_intents migrate: {dst} exists: nothing written (--overwrite replaces it; never IN)")
    rep = plan(src, carry)
    if dst is None:
        return rep
    if rep["refusals"]:
        raise MigrationError("\n".join(plan_lines(rep)) + f"\nmigrate_intents migrate: {src} is refused; nothing written")
    d = Path(dst)
    tmp = d.with_name(d.name + ".tmp")
    torch.save(rep["out"], tmp)
    os.replace(tmp, d)
    rep["dst"], rep["new_sha256"], rep["new_bytes"] = str(d), MS.sha256(d), d.stat().st_size
    rep["record"] = str(d.with_suffix(".json"))
    Path(rep["record"]).write_text(json.dumps({
        "file": d.name, "sha256": rep["new_sha256"], "bytes": rep["new_bytes"], "migrated_from": rep["migrated_from"],
        "format": rep["format"], "family": rep["family"], "keys": [list(r) for r in rep["keys"]], "whead": rep["whead"],
        "tensors": {"counts": rep["counts"], "not_plain_copies": [list(r) for r in rep["tensors"]], "rules": RULES},
    }, indent=1, sort_keys=True, default=str) + "\n")
    with open(d.parent / SHA_TABLE, "a") as f:
        f.write(f"{rep['sha256']} -> {rep['new_sha256']}  {Path(src).name} -> {d.name}  ({rep['format']}, {MIGRATION}, "
                f"commit {rep['migrated_from']['source'].get('commit')})\n")
    return rep


def inspect_lines(path: str) -> list[str]:
    """``inspect``: `migrate_switch.inspect_lines`, and the draft the file is of (16: to migrate; 17: its gate)."""
    from . import migrate_switch as MS

    lines = MS.inspect_lines(path)
    try:
        ck = MS.load_ckpt(path)
    except SystemExit:
        return lines
    state = _state(ck)
    gates = [v for k, v in (state or {}).items() if isinstance(k, str) and k.endswith(GATE)]
    before, why16 = MS.pre_switch(ck), pre_intents(ck)
    if before is not None:
        said = f"of before the switch ({before}): `python -m sts_train.migrate_switch migrate` carries it to draft 17"
    elif why16 is not None:
        said = f"encoder draft 16 ({why16}): `python -m sts_train.migrate_intents migrate IN OUT` migrates it"
    elif gates:
        from .encoding import spec_data as S

        lo, hi = min(float(g.min()) for g in gates), max(float(g.max()) for g in gates)
        said = (f"encoder draft 17: {len(gates)} blocks' beta_intent in [{lo:g}, {hi:g}]: the gate is "
                + ("closed (no INTENT token is built)" if hi <= S.INTENT_GATE_OPEN_ABOVE else "OPEN (the network reads the intents table)"))
    else:
        said = "no attention blocks: not the transformer agent's (nothing to migrate)"
    mf = ck.get("migrated_from") if isinstance(ck, dict) else None
    if isinstance(mf, dict):
        said += f"; migrated_from: {mf.get('script')}, the original {mf.get('file')} (sha256 {mf.get('sha256')})"
        # A migrated file lacks the optimizer state its format's save site writes: its format all the same.
        fmt, _unlisted, missing = MS.recognise(ck, path, strict=False)
        if missing and set(missing) <= set(MS.OPTIMIZER_KEYS):
            lines = [f"  format {fmt.name} ({fmt.family}-like; {fmt.written_by}), without {missing}: dropped at its migration"
                     if line.startswith("  format NOT RECOGNISED") else line for line in lines]
    return lines[:3] + [f"  draft: {said}"] + lines[3:]


# ---- the checks' recorded states and outputs (module docs "The three checks") ---------------------------------------
# `states` and `record` run in a checkout of before draft 17 too (from this file, by path): they import the package by
# its absolute name and read nothing this draft added.
STATES = "migrate_intents.states/1"
RECORDER = "migrate_intents.record/1"
CHECK = "migrate_intents.check/1"
BATCH = 64  # rows a pass, in file order: a recording's batching is part of its identity (the padded pass pads to the batch)
SETS = ("nodome", "dome")  # the states' two sets, and the arm of the stored games each is taken from ...
SET_ARM = {"nodome": "greedy", "dome": "dome"}  # ... (``dome``: the worlds whose take was forced, the decisions after it)
FIGHT_KINDS = ("COMBAT_TURN", "HAND_SELECT", "GRID_SELECT", "CARD_CHOICE")  # a decision inside a fight is one of these
SELECT_SEED = 20261211
GATES = (-8.0, -6.0, -5.0, -4.0, -3.0, -2.0, -1.0, 0.0)  # check 3's opening values
OUTPUTS = ("logits", "value", "value_v", "value_w", "value_wnet")
# What schema 2.1 writes where 2.0 wrote a constant: the columns the old tables may differ in at one state (the version
# itself; the four incoming scalars and the INTENT count, reserved zeros before). Anything else is listed by `check`.
NEW_COLUMNS = {"scalars": ("schema_version", "incoming_exp", "incoming_max", "incoming_next_exp", "incoming_next_max"),
               "counts": ("intent",)}
# The one old column pair schema 2.1 corrects, under Runic Dome alone (`PublicView::public_aux`: a counter the hidden
# roll writes showed the hidden move; Champ's forgeTimes, Bronze Orb's usedStasis): counted, and its rows judged apart.
DOME_CORRECTED = {"monsters": ("aux0", "aux1")}
# The derived table of row hashes (a row per observation table) follows both: the rows of the tables above, and the new
# table's own row (reserved, zero, before).
HASHES, NEW_TABLE = "hashes", "intents"
# Why the pass with the encoder's deduplication on is reported, not judged (as at the switch: `migrate_switch.
# DEDUP_REPORT_BOUND`'s note): the distinct bags are embedded once each in the order of a hash of their row indices, and
# draft 17's row space is another (``E_type`` has one more row, so every row past it moved), so the same sums run in
# another order and their last bits move. `check` prints each head's largest difference and the greedy action's.
DEDUP_NOTE = "the bags' sums run in another order under draft 17's row space"


def _env_pair(schema) -> dict:
    return {"version": list(schema.version), "schema_hash": schema.schema_hash, "static_digest": schema.static_digest}


def _file_sha256(path) -> str:
    import hashlib

    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def _save_npz(path, arrays: dict) -> None:
    from sts_train import migrate_switch as MS

    MS.save_npz(path, arrays)


def load_states(path) -> tuple[dict, dict]:
    """A states file: ``({table: [N, ...]} and game, arm, step, seed, set, act, room_kind, kind}, meta)``."""
    with np.load(path, allow_pickle=False) as z:
        arrays = {(k[4:] if k.startswith("obs.") else k): z[k] for k in z.files if k != "meta"}
        meta = json.loads(str(z["meta"]))
    return arrays, meta


def states(games: str, out: str, n_games: dict | None = None, per_cell: int = 2, plan_from: str | None = None,
           seed: int = SELECT_SEED, every: int = 1) -> dict:
    """``states`` (module docs): decisions of stored games as observation rows, by replay (no network). ``games``: the
    directory (``worlds.parquet``, ``games.parquet``, ``summary.json``). Without ``plan``: per set of `SETS` the first
    ``n_games[set]`` worlds of its arm in game order, and of each world's fight-on decisions (a decision kind of
    `FIGHT_KINDS` with a monster on screen; ``runic_dome`` 0 for ``nodome``; for ``dome`` after the forced take with
    ``runic_dome`` 1) up to ``per_cell`` of every (act, room kind) cell, drawn by a generator seeded with ``seed``, the
    game and the set. With ``plan_from`` (a states file): its (game, arm, step) rows, in its order (``every`` K: each K-th of
    them, a smaller set of the same decisions for another network). Every world must replay
    as recorded (every action legal, no end before the last one; the meta counts the worlds whose episode ended at their
    last action: a whole game's does). Returns the meta; writes ``out``."""
    import polars as pl
    import sts_env
    from sts_env._native import EnvEpisode
    from sts_train.source import source_info

    gdir = Path(games)
    config = json.loads((gdir / "summary.json").read_text())["env_config"]
    schema = sts_env.VecEnv(1, num_threads=1).schema()
    col = lambda name: schema.col("scalars", name)  # noqa: E731
    c_kind, c_act, c_room, c_dome, c_floor = col("decision_kind"), col("act"), col("room_kind"), col("runic_dome"), col("floor")
    kinds = list(schema.enums["decision_kind"])
    fight = {kinds.index(k) for k in FIGHT_KINDS}
    c_mid = schema.col("monsters", "monster_id")
    seeds = dict(pl.read_parquet(gdir / "games.parquet", columns=["game", "seed"]).iter_rows())
    worlds = pl.read_parquet(gdir / "worlds.parquet", columns=["game", "arm", "actions", "dome_k"])
    want: dict[tuple[int, str], list[tuple[int, int]]] = {}  # (game, arm) -> [(step, row in the output)], a plan's
    order: list[tuple[int, str, str]] = []  # (game, arm, set) in replay order
    if plan_from is not None:
        theirs, _their_meta = load_states(plan_from)
        theirs = {k: theirs[k][:: max(1, int(every))] for k in ("game", "arm", "step")}
        for i, (g, a, t) in enumerate(zip(theirs["game"].tolist(), theirs["arm"].tolist(), theirs["step"].tolist())):
            key = (int(g), SET_ARM[SETS[int(a)]])
            if key not in want:
                order.append((key[0], key[1], SETS[int(a)]))
            want.setdefault(key, []).append((int(t), i))
        n_total = len(theirs["game"])
    else:
        n_games = n_games or {"nodome": 150, "dome": 220}
        for name in SETS:
            w = worlds.filter(pl.col("arm") == SET_ARM[name])
            if name == "dome":
                w = w.filter(pl.col("dome_k") >= 0)
            order += [(int(g), SET_ARM[name], name) for g in w.sort("game")["game"].head(int(n_games.get(name, 0))).to_list()]
    by_key = {(int(r["game"]), r["arm"]): r for r in worlds.filter(pl.col("game").is_in(sorted({g for g, _, _ in order}))).iter_rows(named=True)}
    rows: list[dict] = []  # per kept decision: its tables and its labels
    placed: dict[int, dict] = {}
    replayed = ended_n = 0
    for game, arm, name in order:
        w = by_key[(game, arm)]
        acts, dome_k = list(w["actions"]), int(w["dome_k"])
        ep = EnvEpisode(config, int(seeds[game]))
        steps = {t: i for t, i in want.get((game, arm), ())}
        cand: list[dict] = []
        ended = None
        for t, a in enumerate(acts):
            if plan_from is None or t in steps:
                ob = {k: np.asarray(v)[0] for k, v in ep.observation().items()}
                sc = ob["scalars"]
                on = int(sc[c_kind]) in fight and bool((ob["monsters"][:, c_mid] != 0).any())
                ok = on and (int(sc[c_dome]) == 0 if name == "nodome" else (t > dome_k and int(sc[c_dome]) == 1))
                lab = {"game": game, "arm": SETS.index(name), "step": t, "seed": int(seeds[game]), "act": int(sc[c_act]),
                       "room_kind": int(sc[c_room]), "kind": int(sc[c_kind]), "floor": int(sc[c_floor])}
                if plan_from is not None:
                    placed[steps[t]] = {"obs": ob, **lab}
                elif ok:
                    cand.append({"obs": ob, **lab})
            if ep.step(int(a)):
                ended = t + 1
                break
        if ended is not None and ended != len(acts):
            raise MigrationError(f"migrate_intents states: game {game} ({arm}) did not replay as recorded: {len(acts)} actions "
                                 f"recorded, the episode ended after {ended}")
        replayed += 1
        ended_n += int(ended is not None and bool(ep.done))
        if plan_from is None:
            rng = np.random.default_rng([seed, game, SETS.index(name)])
            cells: dict[tuple[int, int], list[int]] = {}
            for i, c in enumerate(cand):
                cells.setdefault((c["act"], c["room_kind"]), []).append(i)
            keep = sorted(int(i) for cell in sorted(cells) for i in rng.choice(cells[cell], size=min(per_cell, len(cells[cell])), replace=False))
            rows += [cand[i] for i in keep]
    if plan_from is not None:
        if len(placed) != n_total:
            raise MigrationError(f"migrate_intents states: the plan names {n_total} decisions, {len(placed)} were reached")
        rows = [placed[i] for i in range(n_total)]
    if not rows:
        raise MigrationError("migrate_intents states: no decision kept")
    arrays = {f"obs.{t}": np.stack([r["obs"][t] for r in rows]) for t in rows[0]["obs"]}
    for k in ("game", "arm", "step", "seed", "act", "room_kind", "kind", "floor"):
        arrays[k] = np.asarray([r[k] for r in rows], dtype=np.uint64 if k in ("seed", "game") else np.int64)
    rooms = list(schema.enums["room_symbol"]) if "room_symbol" in schema.enums else []
    cells: dict[str, int] = {}
    for r in rows:
        key = f"{SETS[r['arm']]} act {r['act']} {rooms[r['room_kind']] if r['room_kind'] < len(rooms) else r['room_kind']}"
        cells[key] = cells.get(key, 0) + 1
    meta = {"format": STATES, "n": len(rows), "sets": {name: int((arrays["arm"] == i).sum()) for i, name in enumerate(SETS)},
            "worlds": replayed, "worlds_ended_at_their_last_action": ended_n, "cells": dict(sorted(cells.items())), "env_schema": _env_pair(schema), "env_config": config,
            "games": {"dir": str(gdir), **{f: _file_sha256(gdir / f) for f in ("worlds.parquet", "games.parquet", "summary.json")}},
            "picked": (f"the plan {Path(plan_from).name}'s (game, arm, step) rows{f', every {every}th' if every > 1 else ''} (sha256 "
                       f"{_file_sha256(plan_from)})" if plan_from is not None else
                       f"up to {per_cell} fight-on decisions of every (act, room kind) cell of each world, seed {seed}; worlds {n_games}"),
            "tables": sorted(k[4:] for k in arrays if k.startswith("obs.")), "source": source_info()}
    arrays["meta"] = np.asarray(json.dumps(meta, sort_keys=True))
    _save_npz(out, arrays)
    return meta


def _load_network(path: str):
    """A checkpoint's network as a recording runs it: ``(format, agent, tables, net)``; float32, the padded layout, eval
    mode (`migrate_switch._policy` / `_w_like`: a policy-like file on its own schema, a W-like file assembled on the env's)."""
    from sts_train import migrate_switch as MS

    ck = MS.load_ckpt(path)
    fmt, _, _ = MS.recognise(ck, path, strict=False)
    del ck
    if fmt.family == "w":
        agent, tables, _schema, net, _used = MS._w_like(path, None)
    else:
        agent, tables, _schema, net = MS._policy(path)
    agent.amp = False
    if hasattr(agent, "use_layout"):
        agent.use_layout("padded")
    agent.eval()
    return fmt, agent, tables, net


def passes(agent, tables, net, rows: dict, batch: int = BATCH, critics: bool = True) -> dict:
    """The network's outputs on ``rows`` (``{table: [N, ...]}``), ``batch`` rows a pass in file order: ``logits`` (masked:
    illegal actions at -1e9), ``value`` (routed), with two stacks ``value_v`` and ``value_w`` (``stack="combat"`` /
    ``"macro"``; ``critics``), for a W-like file ``value_wnet`` (`wnet.WNet`'s logit). ``tables``: the agent's (read
    again from the agent when it has its own list: an opened gate adds ``intents``)."""
    import torch
    from sts_train.models import masked_logits

    names = list(dict.fromkeys(list(getattr(agent, "tables", None) or tables) + ["mask"]))
    n = len(rows["mask"])
    two = critics and getattr(agent, "w", None) is not None
    out = {"logits": np.zeros((n, rows["mask"].shape[1]), dtype=np.float32), "value": np.zeros(n, dtype=np.float32)}
    if two:
        out.update(value_v=np.zeros(n, dtype=np.float32), value_w=np.zeros(n, dtype=np.float32))
    if net is not None:
        out["value_wnet"] = np.zeros(n, dtype=np.float32)
    with torch.no_grad():
        for s in range(0, n, batch):
            e = min(s + batch, n)
            o = {k: torch.from_numpy(np.ascontiguousarray(rows[k][s:e])) for k in names}
            lg, v = agent(o)
            out["logits"][s:e] = masked_logits(lg, o["mask"]).numpy()
            out["value"][s:e] = v.float().numpy()
            if two:
                out["value_v"][s:e] = agent(o, stack="combat")[1].float().numpy()
                out["value_w"][s:e] = agent(o, stack="macro")[1].float().numpy()
            if net is not None:
                out["value_wnet"][s:e] = net(o).float().numpy()  # (`WNet` reads the agent's tables of `o`)
    return out


def both_dedups(agent, tables, net, rows: dict, batch: int = BATCH) -> dict:
    """`passes` with the encoder's deduplication off (each token embedded on its own: a recording's first setting) and on
    (the trainer's and the evaluations' setting; its outputs under ``<name>_dedup``)."""
    was = agent.encoder.dedup
    try:
        agent.encoder.dedup = False
        out = passes(agent, tables, net, rows, batch)
        agent.encoder.dedup = True
        out.update({k + "_dedup": v for k, v in passes(agent, tables, net, rows, batch).items()})
    finally:
        agent.encoder.dedup = was
    return out


def record(ckpt: str, states_path: str, out: str | None = None, batch: int = BATCH) -> tuple[dict, dict]:
    """``record`` (module docs): a checkpoint's outputs on a states file, ``(arrays, meta)``, written to ``out`` when
    given. The meta names the checkpoint and the states (sha256), the env's schema pair, the machine (`migrate_switch.
    machine`: the thread count and the CPU's kernel level decide the last bits), torch's version, the commit."""
    import torch
    import sts_env
    from sts_train import migrate_switch as MS
    from sts_train.source import source_info

    rows, smeta = load_states(states_path)
    fmt, agent, tables, net = _load_network(ckpt)
    arrays = both_dedups(agent, tables, net, rows, batch)
    meta = {"recorder": RECORDER,
            "checkpoint": {"file": Path(ckpt).name, "sha256": _file_sha256(ckpt), "bytes": Path(ckpt).stat().st_size, "format": fmt.name,
                           "family": fmt.family},
            "states": {"file": Path(states_path).name, "sha256": _file_sha256(states_path), "n": int(len(rows["mask"])),
                       "env_schema": smeta.get("env_schema")},
            "env": _env_pair(sts_env.VecEnv(1, num_threads=1).schema()), "machine": MS.machine(), "torch": torch.__version__,
            "source": source_info(), "settings": {"device": "cpu", "dtype": "float32", "layout": "padded", "batch": batch,
                                                  "dedup": "off (the plain names) and on (<name>_dedup)"},
            "outputs": sorted(arrays)}
    arrays["meta"] = np.asarray(json.dumps(meta, sort_keys=True))
    if out:
        _save_npz(out, arrays)
    return arrays, meta


# ---- the three checks (the spec's 2.4) ------------------------------------------------------------------------------
def table_differences(old: dict, new: dict, schema, sets) -> tuple[list[dict], "object"]:
    """The old tables of two states files of the same decisions, table by table: ``(lines, apart)``. A line per table
    column that differs anywhere (``hashes``: per row, an observation table's hash): ``{"table", "column", "states",
    "by_set", "class"}`` with ``class`` "new" (a column of `NEW_COLUMNS`; the hash rows of those tables and of the new
    table), "dome" (`DOME_CORRECTED` and its table's hash row, on states of the Dome set alone) or "UNEXPECTED";
    ``apart``: the states where a cell the network may read differs outside `NEW_COLUMNS` (their outputs are judged
    apart). A table of another shape is one UNEXPECTED line."""
    lines: list[dict] = []
    n = len(old["mask"])
    apart = np.zeros(n, dtype=bool)
    for t in sorted(k for k in old if hasattr(old[k], "ndim") and k in schema.tables and k in new):
        a, b = old[t], new[t]
        if a.shape != b.shape or a.dtype != b.dtype:
            lines.append({"table": t, "column": f"shape {list(a.shape[1:])} {a.dtype} -> {list(b.shape[1:])} {b.dtype}", "states": n,
                          "by_set": {}, "class": "UNEXPECTED"})
            apart[:] = True
            continue
        d = a != b
        if not d.any():
            continue
        names = {c.offset: c.name for c in schema[t].columns}
        if t == HASHES:  # a derived table, a row an observation table (in `obs_tables`' order): it follows that table's cells
            per_col = d.any(axis=2)
            names = {r: f"row {r} ({name})" for r, name in enumerate(schema.obs_tables)}
            of = dict(enumerate(schema.obs_tables))
        else:
            per_col = d.reshape(n, -1, d.shape[-1]).any(axis=1) if d.ndim >= 2 else d[:, None]  # [N, columns] (a 1-D table: one column)
            of = {}
        for c in np.flatnonzero(per_col.any(axis=0)).tolist():
            name = names.get(c, f"column {c}") if d.ndim >= 2 else t
            hit = per_col[:, c]
            by = {SETS[i]: int((hit & (sets == i)).sum()) for i in range(len(SETS))}
            if name in NEW_COLUMNS.get(t, ()) or (t == HASHES and of.get(c) in (*NEW_COLUMNS, NEW_TABLE)):
                cls = "new"
            elif (name in DOME_CORRECTED.get(t, ()) or (t == HASHES and of.get(c) in DOME_CORRECTED)) and by["nodome"] == 0:
                cls = "dome"
            else:
                cls = "UNEXPECTED"
            if cls == "UNEXPECTED" or (cls == "dome" and t != HASHES):
                apart |= hit
            lines.append({"table": t, "column": name, "states": int(hit.sum()), "by_set": by, "class": cls})
    return lines, apart


def corrected_detail(old: dict, new: dict, schema) -> dict:
    """What `DOME_CORRECTED`'s columns hold where the two envs differ: ``{column: {"<monster>: <before> -> <now>": monster
    rows}}`` (the env's builder names two cases, both under Runic Dome while the monster holds the move: Champ's ``aux1``
    one less while it holds a Defensive Stance, a Bronze Orb's ``aux0`` clear while it holds its Stasis)."""
    import sts_env

    out: dict = {}
    for t, cols in DOME_CORRECTED.items():
        if t not in old or t not in new or old[t].shape != new[t].shape:
            continue
        ident = next((c for c in schema[t].columns if getattr(c, "kind", None) == "id"), None)
        names = list(sts_env.vocab_names().get(getattr(ident, "vocab", None) or "", [])) if ident is not None else []
        for name in cols:
            c = schema.col(t, name)
            hit = np.argwhere(old[t][:, :, c] != new[t][:, :, c])
            seen: dict[str, int] = {}
            for i, r in hit.tolist():
                mid = int(old[t][i, r, ident.offset]) if ident is not None else 0
                who = names[mid - 1] if 1 <= mid <= len(names) else f"id {mid}"
                key = f"{who}: {int(old[t][i, r, c])} -> {int(new[t][i, r, c])}"
                seen[key] = seen.get(key, 0) + 1
            if seen:
                out[f"{t}.{name}"] = dict(sorted(seen.items()))
    return out


def output_differences(got: dict, want: dict, keep=None) -> dict:
    """Per output of ``want`` that ``got`` has (`OUTPUTS`, and their ``_dedup`` twins): ``{"exact", "max_abs", "state",
    "states", "states_differing"}`` over the states of ``keep`` (a mask; None: all), logits over the legal actions; and
    ``greedy``: the states whose greedy action (the bridge's rule) differs, for ``logits`` and ``logits_dedup``."""
    import torch
    from sts_train import export_numpy

    out: dict = {}
    idx = np.arange(len(want["logits"])) if keep is None else np.flatnonzero(keep)
    for k in [o + s for s in ("", "_dedup") for o in OUTPUTS]:
        if k not in want or k not in got:
            continue
        a, b = np.asarray(got[k])[idx], np.asarray(want[k])[idx]
        d = np.abs(a.astype(np.float64) - b.astype(np.float64))
        if k.startswith("logits"):
            d = np.where(b > -1e8, d, 0.0)
            if not np.array_equal(a > -1e8, b > -1e8):
                raise MigrationError(f"migrate_intents check: the legal actions differ in {k}: not the same states")
            greedy = lambda x: np.asarray([export_numpy.greedy_action(torch.from_numpy(r)) for r in x], dtype=np.int64)  # noqa: E731
            out["greedy" + k[len("logits"):]] = {"differs": int((greedy(a) != greedy(b)).sum()), "states": int(len(idx))}
        flat = int(np.argmax(d)) if d.size else 0
        out[k] = {"exact": bool(np.array_equal(a, b)), "max_abs": float(d.reshape(-1)[flat]) if d.size else 0.0,
                  "state": int(idx[flat // (d.shape[1] if d.ndim == 2 else 1)]) if d.size else -1, "states": int(len(idx)),
                  "states_differing": int((d.reshape(len(idx), -1) > 0).any(axis=1).sum()) if d.size else 0}
    return out


def opening_row(closed: dict, opened: dict, keep) -> dict:
    """Check 3's numbers over the states of ``keep``: the KL of the closed policy from the opened one over the legal
    actions (mean, 95th percentile, largest), the share of states whose greedy action changes, and per value the mean
    absolute and the mean signed change (opened less closed)."""
    import torch
    from sts_train import export_numpy

    idx = np.flatnonzero(keep)
    if not len(idx):
        return {"states": 0}
    a, b = closed["logits"][idx].astype(np.float64), opened["logits"][idx].astype(np.float64)
    legal = a > -1e8

    def log_softmax(x):  # over the legal actions (the others at -inf)
        x = np.where(legal, x, -np.inf)
        top = x.max(axis=1, keepdims=True)
        return x - top - np.log(np.exp(x - top).sum(axis=1, keepdims=True))

    with np.errstate(invalid="ignore"):  # (-inf less -inf at the illegal actions, which the sum leaves out)
        la, lb = log_softmax(a), log_softmax(b)
        kl = np.where(legal, np.exp(la) * (la - lb), 0.0).sum(axis=1)
    greedy = lambda x: np.asarray([export_numpy.greedy_action(torch.from_numpy(r)) for r in x], dtype=np.int64)  # noqa: E731
    row = {"states": int(len(idx)), "kl_mean": float(kl.mean()), "kl_p95": float(np.quantile(kl, 0.95)), "kl_max": float(kl.max()),
           "greedy_changed": float((greedy(closed["logits"][idx]) != greedy(opened["logits"][idx])).mean())}
    for k in ("value", "value_v", "value_w", "value_wnet"):
        if k in closed and k in opened:
            d = opened[k][idx].astype(np.float64) - closed[k][idx].astype(np.float64)
            row[k + "_abs"], row[k + "_signed"] = float(np.abs(d).mean()), float(d.mean())
    return row


def check(migrated: str, ref: str, ref_states: str, states_path: str, out: str | None = None, gates=GATES, checks=(1, 2, 3),
          batch: int | None = None, echo: bool = False) -> dict:
    """``check`` (module docs): the three checks of the spec's 2.4 on a migrated file. ``ref``: `record`'s file of the
    unmigrated network on ``ref_states`` (the env of before); ``states_path``: the same decisions in this env. Returns
    the report (``ok``: check 1's verdict: the old tables equal outside the stated columns, and with the deduplication
    off every output equal bit for bit and the greedy action equal on every state, on the reference's own rows and on
    this env's; the pass with the deduplication on is a report (`DEDUP_NOTE`); checks 2 and 3 are measurements); writes
    it to ``out`` as json."""
    import torch
    import sts_env
    from sts_train import migrate_switch as MS

    from .encoding import spec_data as S

    lines: list[str] = []

    def say(line: str) -> None:
        lines.append(line)
        if echo:
            print(line, flush=True)

    with np.load(ref, allow_pickle=False) as z:
        want = {k: z[k] for k in z.files if k != "meta"}
        want_meta = json.loads(str(z["meta"]))
    old, old_meta = load_states(ref_states)
    new, new_meta = load_states(states_path)
    ck = MS.load_ckpt(migrated)
    mf = ck.get("migrated_from") if isinstance(ck, dict) else None
    del ck
    if not isinstance(mf, dict) or mf.get("script") != MIGRATION:
        raise MigrationError(f"migrate_intents check: {migrated} holds no record of this script (`migrate` wrote no such file)")
    if mf["of"]["sha256"] != want_meta["checkpoint"]["sha256"]:
        raise MigrationError(f"migrate_intents check: {migrated} was migrated from sha256 {mf['of']['sha256']}, and {ref} is the reference "
                             f"of {want_meta['checkpoint']['file']}, sha256 {want_meta['checkpoint']['sha256']}: not the same network")
    if _file_sha256(ref_states) != want_meta["states"]["sha256"]:
        raise MigrationError(f"migrate_intents check: {ref_states} is not the states file the reference was recorded on")
    for k in ("game", "arm", "step"):
        if not np.array_equal(old[k], new[k]):
            raise MigrationError(f"migrate_intents check: the two states files are not of the same decisions ({k} differs): record "
                                 f"{states_path} with `states --plan {ref_states}`")
    schema = sts_env.VecEnv(1, num_threads=1).schema()
    sets = new["arm"]
    n = len(sets)
    in_set = {name: sets == i for i, name in enumerate(SETS)}
    batch = int(batch or (want_meta.get("settings") or {}).get("batch", BATCH))
    mach = MS.machine()
    wm = want_meta.get("machine") or {}
    differs = {k: [wm.get(k), mach.get(k)] for k in MS.IDENTITY if wm.get(k) != mach.get(k)}
    if want_meta.get("torch") != torch.__version__:
        differs["torch"] = [want_meta.get("torch"), torch.__version__]
    rep: dict = {"check": CHECK, "migrated": {"file": Path(migrated).name, "sha256": _file_sha256(migrated), "migrated_from": mf},
                 "reference": {"file": Path(ref).name, "sha256": _file_sha256(ref), "commit": (want_meta.get("source") or {}).get("commit"),
                               "env": want_meta.get("env"), "machine": wm, "torch": want_meta.get("torch")},
                 "states": {"n": n, "sets": {k: int(v.sum()) for k, v in in_set.items()}, "cells": new_meta.get("cells"),
                            "old": {"file": Path(ref_states).name, "sha256": _file_sha256(ref_states), "env_schema": old_meta.get("env_schema")},
                            "new": {"file": Path(states_path).name, "sha256": _file_sha256(states_path), "env_schema": new_meta.get("env_schema")}},
                 "machine": mach, "torch": torch.__version__, "identity_differs": differs, "batch": batch}
    say(f"check {migrated} (migrated from sha256 {mf['of']['sha256'][:16]}) against {ref} (recorded at commit "
        f"{rep['reference']['commit']}, schema {(want_meta.get('env') or {}).get('version')}) on {n} states: "
        + ", ".join(f"{k} {v}" for k, v in rep["states"]["sets"].items()))
    if differs:
        say("  ANOTHER IDENTITY than the reference's (" + "; ".join(f"{k}: reference {x}, now {y}" for k, (x, y) in differs.items())
            + "): the last bits depend on these; an inexact output below may be this, not the migration")
    # The intents the new states hold (what the tokens of checks 2 and 3 are built from).
    if "intents" in new:
        it = new["intents"]
        c_move, c_mon, c_when = (schema.col("intents", c) for c in ("move_id", "monster", "when"))
        tok = it[:, :, c_move] != 0
        now = tok & (it[:, :, c_when] == 1)
        split = np.zeros(n, dtype=bool)  # a state where some monster's NOW group holds more than one row (a belief under Dome)
        for i in np.flatnonzero(now.any(axis=1)).tolist():
            mons = it[i, now[i], c_mon]
            split[i] = len(mons) != len(set(mons.tolist()))
        rep["intents"] = {name: {"states_with_tokens": int((tok.any(axis=1) & m).sum()), "tokens_mean": float(tok.sum(axis=1)[m].mean()) if m.any() else 0.0,
                                 "now_split_states": int((split & m).sum())} for name, m in in_set.items()}
        say("  the intents table of the new states: " + "; ".join(
            f"{name}: {v['states_with_tokens']} states with tokens, {v['tokens_mean']:.2f} rows a state, {v['now_split_states']} with a split NOW group"
            for name, v in rep["intents"].items()))
    _fmt, agent, tables, net = _load_network(migrated)
    if getattr(agent, "intents_open", False):
        raise MigrationError(f"migrate_intents check: {migrated}'s gate is open: the checks are of a migrated, closed network")
    ok = True
    closed_new = None
    # The migrated file's own schema (a policy-like file's: its model is built on it) is this env's.
    own = MS._pair_of(MS.load_ckpt(migrated))
    if own is not None and own != MS._schema_pair(schema):
        say(f"  the migrated file's schema {own} is not this env's {MS._schema_pair(schema)}: migrate it again on this env")
        ok = False
    rep["migrated"]["schema"] = own
    # Check 1, the tables: the same decisions in the env of before and in this one (run whatever ``checks`` names).
    tlines, apart = table_differences(old, new, schema, sets)
    bad = [x for x in tlines if x["class"] == "UNEXPECTED"]
    compared = sorted(k for k in old if k in schema.tables and k in new)
    detail = corrected_detail(old, new, schema)
    rep["tables"] = {"compared": compared, "differ": tlines, "apart_states": int(apart.sum()), "ok": not bad, "dome_corrected": detail}
    say(f"  CHECK 1, the tables ({len(compared)} old tables, the env of before against this one): "
        + ("equal outside the columns schema 2.1 adds" if not [x for x in tlines if x["class"] != "new"] else
           ("equal outside schema 2.1's columns and its correction under Runic Dome" if not bad else "DIFFER")))
    for x in tlines:
        say(f"    {x['table']}.{x['column']}: differs at {x['states']} states ({', '.join(f'{k} {v}' for k, v in x['by_set'].items())}): "
            + {"new": "a column schema 2.1 writes (reserved before)", "dome": "schema 2.1's correction under Runic Dome (public_aux)",
               "UNEXPECTED": "UNEXPECTED"}[x["class"]])
    for column, seen in detail.items():
        say(f"    {column} where it differs (monster: the env of before -> this env, monster rows): "
            + "; ".join(f"{k} x {v}" for k, v in seen.items()))
    ok &= not bad
    if 1 in checks:
        # Check 1, the function: the migrated network on the reference's own rows, then on this env's.
        got_old = both_dedups(agent, tables, net, old, batch)
        d_old = output_differences(got_old, want)
        closed_new = both_dedups(agent, tables, net, new, batch)
        d_new = output_differences(closed_new, want, ~apart)
        d_apart = output_differences(closed_new, want, apart) if apart.any() else None
        rep["check1"] = {"on_reference_rows": d_old, "on_new_rows": d_new, "on_new_rows_apart": d_apart}
        for title, d in (("the reference's own rows (the env of before; the same bytes in)", d_old),
                         (f"this env's rows{f' (the {int(apart.sum())} states apart left out)' if apart.any() else ''}", d_new)):
            exact = all(v["exact"] for k, v in d.items() if not k.startswith("greedy") and not k.endswith("_dedup"))
            exact_d = all(v["exact"] for k, v in d.items() if not k.startswith("greedy") and k.endswith("_dedup"))
            say(f"  CHECK 1, the migrated network on {title}: the deduplication off (each token embedded on its own: the function "
                f"verdict): {'EXACT (bit for bit)' if exact else 'NOT EXACT'}; on (a report: {DEDUP_NOTE}): "
                f"{'exact (bit for bit)' if exact_d else 'not exact'}")
            for k, v in d.items():
                say(f"    {k:<18} " + (f"differs on {v['differs']} of {v['states']} states" if k.startswith("greedy") else
                                       ("exact" if v["exact"] else f"max |difference| {v['max_abs']:.3g} at state {v['state']}; "
                                        f"{v['states_differing']} of {v['states']} states differ")))
            ok &= exact and d["greedy"]["differs"] == 0
        if d_apart is not None:
            say(f"    on the {int(apart.sum())} states apart (an old column differs: reported, not judged): "
                + ", ".join(f"{k} {'exact' if v['exact'] else format(v['max_abs'], '.3g')}" for k, v in d_apart.items() if not k.startswith("greedy")))
        rep["check1"]["ok"] = bool(ok)
        say(f"  CHECK 1: {'PASS' if ok else 'FAIL'}")
    agent.encoder.dedup = False
    if closed_new is None and (2 in checks or 3 in checks):
        closed_new = passes(agent, tables, net, new, batch)
    if 2 in checks:
        # Check 2: the tokens forced present under the closed gate.
        agent.force_intents(True)
        forced = passes(agent, tables, net, new, batch)
        counts = getattr(agent, "last_counts", None) or {}
        tokens = int(counts["INTENT"].sum()) if "INTENT" in counts else None  # (the last batch's: the tokens were built)
        agent.force_intents(False)
        d2 = output_differences(forced, closed_new)
        rep["check2"] = {"outputs": d2, "last_batch_intent_tokens": tokens}
        say("  CHECK 2, the tokens forced present under the closed gate, against the closed outputs (the deduplication off): "
            + ", ".join(f"{k} max |difference| {v['max_abs']:.3g}" for k, v in d2.items() if not k.startswith("greedy"))
            + f"; greedy differs on {d2['greedy']['differs']} of {d2['greedy']['states']} states")
        if agent.intents_open:
            raise MigrationError("migrate_intents check: the agent reads open after the force was taken off")
    if 3 in checks:
        # Check 3: the opening table.
        rep["check3"] = {name: {} for name in SETS}
        for g in gates:
            agent.set_intent_gate(float(g))
            opened = passes(agent, tables, net, new, batch)
            for name, m in in_set.items():
                rep["check3"][name][f"{g:g}"] = opening_row(closed_new, opened, m)
        agent.set_intent_gate(S.INTENT_GATE_CLOSED)
        again = passes(agent, tables, net, new, batch)
        back = all(np.array_equal(again[k], closed_new[k]) for k in again)
        rep["check3"]["closed_again_equal"] = bool(back)
        vals = [k for k in ("value", "value_v", "value_w", "value_wnet") if k in closed_new]
        for name in SETS:
            say(f"  CHECK 3, the opening table, set {name} ({rep['states']['sets'][name]} states; KL of the closed policy from the opened "
                "one over the legal actions; values: opened less closed):")
            say("    gate   KL mean    KL p95     KL max     greedy changed  " + "  ".join(f"{k} |d| mean / d mean" for k in vals))
            for g in gates:
                r = rep["check3"][name][f"{g:g}"]
                if not r.get("states"):
                    continue
                say(f"    {g:>4g}   {r['kl_mean']:.3e}  {r['kl_p95']:.3e}  {r['kl_max']:.3e}  {100 * r['greedy_changed']:6.2f}%         "
                    + "  ".join(f"{r[k + '_abs']:.4f} / {r[k + '_signed']:+.4f}" for k in vals))
        say(f"    closed again, the outputs are the closed ones bit for bit: {'yes' if back else 'NO'}")
    rep["ok"] = bool(ok)
    rep["lines"] = lines
    if out:
        Path(out).write_text(json.dumps(rep, indent=1, sort_keys=True, default=str) + "\n")
    return rep


# ---- the command line ------------------------------------------------------------------------------------------------
def parse_args(argv: list[str] | None = None):
    import argparse

    p = argparse.ArgumentParser(
        prog="python -m sts_train.migrate_intents",
        description="Encoding draft 17's migration of a checkpoint (the INTENT tokens; docs/research/2026-12-11-runic-dome/"
                    "intents-table-spec.md section 2.4): inspect, migrate (--list: the dry run), and the three checks on recorded "
                    "states (states, record, check).")
    sub = p.add_subparsers(dest="cmd", required=True)
    i = sub.add_parser("inspect", help="print a checkpoint's keys, tensors, format and draft; computes nothing")
    i.add_argument("ckpts", nargs="+", metavar="CKPT")
    m = sub.add_parser("migrate", help="migrate a checkpoint of encoder draft 16 (schema 2.0) to draft 17, its gate closed",
                       description="`migrate --list IN` prints what would happen to every top-level key and to every tensor that "
                                   "is not a plain copy, writes nothing, and exits 1 on anything it would refuse. `migrate IN OUT` "
                                   "writes the migrated file (never over IN, never over an existing file without --overwrite), its "
                                   "record <OUT's stem>.json and a line of migrate_intents.sha256.txt beside it. Every optimizer state "
                                   "is dropped (positional; a later fit starts every parameter's state afresh). A file already "
                                   "migrated, a pre-switch file and a file torch cannot read are refused by name.")
    m.add_argument("src", metavar="IN", help="the checkpoint of before the INTENT tokens (any format migrate_switch recognises)")
    m.add_argument("dst", metavar="OUT", nargs="?", default=None, help="the migrated file to write (omit with --list)")
    m.add_argument("--list", action="store_true", help="the dry run: print the tables, write nothing")
    m.add_argument("--carry", action="append", default=[], metavar="KEY",
                   help="carry this unknown top-level key verbatim although it holds tensors (refused otherwise); repeatable")
    m.add_argument("--overwrite", action="store_true", help="replace an existing OUT (never IN)")
    s = sub.add_parser("states", help="recorded states: decisions of stored games as observation rows, by replay (no network)")
    s.add_argument("--games", required=True, metavar="DIR", help="worlds.parquet, games.parquet and summary.json (its env_config)")
    s.add_argument("--out", required=True, metavar="STATES.npz")
    s.add_argument("--plan", default=None, metavar="STATES.npz", help="take this states file's (game, arm, step) rows instead of drawing")
    s.add_argument("--every", type=int, default=1, metavar="K", help="with --plan: each K-th of its rows (default 1: all)")
    s.add_argument("--nodome-games", type=int, default=150, help="worlds of the greedy arm to replay (default 150)")
    s.add_argument("--dome-games", type=int, default=220, help="worlds of the dome arm with a forced take to replay (default 220)")
    s.add_argument("--per-cell", type=int, default=2, help="decisions kept of every (act, room kind) cell of a world (default 2)")
    r = sub.add_parser("record", help="a checkpoint's outputs on a states file (in a checkout of before draft 17: by path, python -P)")
    r.add_argument("--ckpt", required=True)
    r.add_argument("--states", required=True, metavar="STATES.npz")
    r.add_argument("--out", required=True, metavar="REF.npz")
    r.add_argument("--torch-threads", type=int, default=1, help="torch CPU threads (default 1): part of a recording's identity")
    c = sub.add_parser("check", help="the three checks of the spec's 2.4 on a migrated file")
    c.add_argument("--migrated", required=True, help="the file `migrate` wrote")
    c.add_argument("--ref", required=True, metavar="REF.npz", help="`record`'s file of the unmigrated network, made in a checkout of before")
    c.add_argument("--ref-states", required=True, metavar="OLD.npz", help="the states file the reference was recorded on (the env of before)")
    c.add_argument("--states", required=True, metavar="NEW.npz", help="the same decisions in this env (`states --plan OLD.npz`)")
    c.add_argument("--out", default=None, metavar="CHECK.json")
    c.add_argument("--gates", default=",".join(f"{g:g}" for g in GATES), help="check 3's gate values, comma-separated")
    c.add_argument("--checks", default="1,2,3", help="which checks' passes to run (default 1,2,3; 0: none, the tables' comparison alone)")
    c.add_argument("--torch-threads", type=int, default=None, help="torch CPU threads (default: the reference's recorded count)")
    return p.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.cmd == "inspect":
        for c in args.ckpts:
            print("\n".join(inspect_lines(c)), flush=True)
        return 0
    if args.cmd == "migrate":
        if args.list and args.dst is not None:
            raise SystemExit("migrate_intents migrate: --list writes nothing: give IN alone")
        if not args.list and args.dst is None:
            raise SystemExit("migrate_intents migrate: give OUT, or --list for the dry run")
        rep = migrate(args.src, None if args.list else args.dst, tuple(args.carry), args.overwrite)
        print("\n".join(plan_lines(rep)), flush=True)
        if args.list:
            return 1 if rep["refusals"] else 0
        print(f"migrate_intents migrate: {args.src} (sha256 {rep['sha256']}) -> {rep['dst']} (sha256 {rep['new_sha256']}), its gate "
              f"closed; dropped {rep['migrated_from']['dropped']}; the record {rep['record']}; the line is appended to "
              f"{Path(rep['dst']).parent / SHA_TABLE}", flush=True)
        return 0
    if args.cmd == "states":
        meta = states(args.games, args.out, {"nodome": args.nodome_games, "dome": args.dome_games}, args.per_cell, args.plan, every=args.every)
        print(f"migrate_intents states: {meta['n']} decisions of {meta['worlds']} worlds ({meta['sets']}) -> {args.out}; env "
              f"{meta['env_schema']}; cells {meta['cells']}", flush=True)
        return 0
    import torch

    if args.cmd == "record":
        torch.set_num_threads(args.torch_threads)
        _arrays, meta = record(args.ckpt, args.states, args.out)
        c, mch = meta["checkpoint"], meta["machine"]
        print(f"migrate_intents record: {c['file']} ({c['format']}, sha256 {c['sha256'][:16]}) on {meta['states']['n']} states of "
              f"{meta['states']['file']}: {', '.join(meta['outputs'])} -> {args.out}; env {meta['env']}, commit "
              f"{meta['source'].get('commit')}; {mch['threads']} threads, CPU capability {mch['capability']}, {mch['cpu']}", flush=True)
        return 0
    with np.load(args.ref, allow_pickle=False) as z:
        recorded = (json.loads(str(z["meta"])).get("machine") or {}).get("threads")
    torch.set_num_threads(args.torch_threads or recorded or 1)
    rep = check(args.migrated, args.ref, args.ref_states, args.states, args.out, tuple(float(g) for g in args.gates.split(",") if g),
                tuple(int(x) for x in args.checks.split(",") if x), echo=True)
    return 0 if rep["ok"] else 1


if __name__ == "__main__":  # (also by path, `python -P <this file> states|record ...`, in a checkout of before draft 17)
    raise SystemExit(main())
