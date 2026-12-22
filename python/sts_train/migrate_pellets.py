"""Encoding draft 18's migration of a checkpoint: Orange Pellets' state (schema 2.2's three ``relics`` columns ``need_attack``,
``need_skill``, ``need_power``; the design docs/research/2026-12-15-pellets-switch/README.md; `encoding.featurizer`'s module
docs "Draft 18").

A checkpoint of before draft 18 (encoder draft 17, schema 2.1) lacks what the draft adds to the state dict: three flag rows of
the RELIC token, ``encoder.tables.flag.relic__need_attack``, ``...relic__need_skill`` and ``...relic__need_power``, each a
vector ``[d]``. It is migrated once, by name, function-preserving: the three rows zero, so a RELIC token's sum is the sum of
before plus zero rows, on every observation, Orange Pellets held or not. No gate: the rows learn from the first update.

**What is here:**

- `pre_pellets`, `pre_pellets_refusal`: the recogniser of a checkpoint of before and the message every loader raises for
  one. The loaders reach it through `migrate_switch.pre_switch_refusal` (the one guard each of them calls before a load or a
  growth), which names this script for a draft-17 file after it has ruled out a pre-switch one and a draft-16 one.
- **The running encoder is draft 19** (the held card's cost on POWER, `sts_train.migrate_held_cost`): ``migrate`` carries a
  draft-17 file there in one run. The new build is read as draft 18 had it (`migrate_held_cost.strip_state`), this script's
  rule and its second pass run on that view as before, and draft 19's own rule adds its two zero tensors at the end (its
  lines "draft 19: ..." in the tensor table); the record says ``draft`` 17 to 19.
- `migrate_state`: **the tensor rule**, a pure function of two state dicts (the checkpoint's and a new build's, which gives
  the names, shapes and dtypes): `RULES` in words. `strip_state` is its inverse view (a new build's state dict as draft 17
  had it), which `migrate_intents` and `migrate_switch` use to carry their own files to this encoder in one run (each strips
  what the later drafts add, applies its own rule, and the later drafts' rules add their parts at the end).

**The command line** (CPU, float32, torch):

    uv run python -m sts_train.migrate_pellets inspect CKPT [CKPT ...]
    uv run python -m sts_train.migrate_pellets migrate --list IN        # the dry run: prints, writes nothing
    uv run python -m sts_train.migrate_pellets migrate IN OUT
    uv run python -m sts_train.migrate_pellets states --games DIR --out STATES.npz [--plan STATES.npz [--every K]]
    uv run python -m sts_train.migrate_pellets record --ckpt CKPT --states STATES.npz --out REF.npz
    uv run python -m sts_train.migrate_pellets check --migrated OUT --ref REF.npz --ref-states OLD.npz --states NEW.npz --out CHECK.json

- **``migrate IN OUT``** is `migrate_intents.migrate`'s shape on `migrate_switch`'s machinery (its formats, `recognise`,
  `load_ckpt`, the rule per top-level key, `model_sha256`): a policy-like or a W-like file (a V fit's is W-like) of encoder
  draft 17 becomes one of draft 18. ``model`` is migrated by `migrate_state` and held against the checkpoint a second time
  (`carried_differences`: the migrated state without the three rows is the checkpoint's, tensor for tensor, and the three
  rows are zero), then loaded strictly into a new build of the file's own arguments; **its ``beta_intent`` is the checkpoint's**
  (a tensor like any other: an open network stays open, a closed one closed; the record says which); ``whead`` is carried
  after it loads strictly into that build's ``w``; the schema keys are rewritten to the env's (a model is built on its
  checkpoint's schema, and draft 18 reads the three columns there); the arguments and the run records are carried verbatim.
  **Every optimizer state is dropped** (`migrate_switch.OPTIMIZER_KEYS`; any other key that holds one stops the script by
  name), as at both earlier migrations: the states are positional over the trained parameters, and draft 18 puts three
  parameters among them, so a fit that goes on from a migrated file starts every parameter's optimizer state afresh.
  Written beside OUT: ``<OUT's stem>.json`` (the record, the key table, the three tensor rows, both sha256s) and a line of
  `SHA_TABLE`. IN is never overwritten.
- **The record ``migrated_from``** (`MIGRATION`) keeps the meaning the two earlier scripts gave it: ``sha256``, ``file``,
  ``bytes``, ``format`` name **the original the network's function comes from**, ``model_sha256`` the migrated model's
  digest (the two fields the bridge's guards read). For a file that is itself a migration (its own
  ``migrated_from.model_sha256`` is its model's digest: the champion triplet) the original is that record's; for any other
  file (a fit) it is the file itself. ``of`` names the file this run read, ``previous`` holds the record the file carried.
- **Refused, by name, nothing written:** a file torch cannot read; a file of neither family; a pre-switch file and a
  draft-16 file (`migrate_switch` and `migrate_intents` carry each to this draft in one run); a file that is not of before
  draft 18 (its tables hold the three rows: already migrated, or trained at it); a policy-like file whose schema pair is not
  schema 2.1's (`PRE_PELLETS`); an env without the three columns; OUT that exists (``--overwrite``) or is IN.
- **The check on recorded states.** ``states`` and ``record`` are `migrate_intents`' own (decisions of stored games as
  observation rows by replay; a network's outputs on them with the encoder's deduplication off and on): the reference of an
  unmigrated network, which this code refuses to load, is recorded in a checkout of before draft 18 with that module's
  command line as it stands there. ``check``: (1) the tables of the two states files, the env of before against this one:
  equal outside `NEW_COLUMNS` (``relics``' three columns, ``scalars.schema_version``, the two tables' rows of ``hashes``;
  anything else is UNEXPECTED and fails); (2) the migrated network's outputs **equal to the reference's bit for bit** (within
  `migrate_switch.TOLERANCE` for a network that reads no INTENT token: `migrate_intents.function_bound`) with
  the deduplication off, on the reference's own rows with three zero columns appended to ``relics`` (the same tensors in:
  the migration carried every tensor) and on this env's rows, where the three columns hold the relic's state (the three
  rows are zero: the function does not read them yet); with the deduplication on a report (`DEDUP_NOTE`). The report counts
  the states that hold Orange Pellets and the states where a bit is set, so that a pass says how much it saw.

**The rule** (`RULES`). Each tensor of the new build, by name:

- ``encoder.tables.flag.<flag>`` for the flags of `inventory.draft18_flags`: zero;
- every other tensor: the checkpoint's, which must have it under the same name, shape and dtype.

A model built from scratch starts at the same values (`encoding.model.Tables`: no draw for the three rows).
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

REFUSAL = ("a checkpoint of before Orange Pellets' columns (encoder draft 17, schema 2.1): migrate it with "
           "`python -m sts_train.migrate_pellets`")
# A flag row every transformer agent's tables hold since draft 6 (RELIC's ``used_up``): a state dict with it and without
# draft 18's rows is of before draft 18; one without it is no transformer agent's (the MLP agent's, a deck evaluator's).
ANCHOR = "encoder.tables.flag.relic__used_up"
RULES = {
    "zero": "zero (RELIC's three flags: Orange Pellets' legs still owed, `inventory.draft18_flags`)",
    "copied": "the checkpoint's tensor",
}


def _tname(flag: str) -> str:
    """The state dict's name of a flag of the spec (`encoding.model._pname`)."""
    return "encoder.tables.flag." + flag.replace(".", "__")


def new_names() -> list[str]:
    """The state dict's names of the tensors draft 18 adds, in the spec's order."""
    from .encoding import inventory

    return [_tname(f) for f in inventory.draft18_flags()]


def pre_pellets(ck) -> str | None:
    """**The recogniser of a checkpoint of before draft 18**: why ``ck`` is one, or None. ``ck``: a loaded checkpoint
    dictionary of any format (its ``model`` is read) or a bare state dict. By its tensors: RELIC's flag rows of before
    (`ANCHOR`) without the three of draft 18. A file without them (the MLP agent's, a deck evaluator's) is not one."""
    from .migrate_intents import _state

    state = _state(ck)
    if state is None or ANCHOR not in state:
        return None
    missing = [n for n in new_names() if n not in state]
    if missing:
        return f"its RELIC token has no {', '.join(n.rsplit('.', 1)[-1] for n in missing)} (Orange Pellets' flags, schema 2.2)"
    return None


def pre_pellets_refusal(ck, path: str = "the checkpoint") -> str | None:
    """The guards' message for a checkpoint of before draft 18 (`pre_pellets`), naming this script; None for any other."""
    why = pre_pellets(ck)
    return None if why is None else f"{path} is {REFUSAL} ({why})"


def new_tensor_rules(names) -> dict[str, tuple[str, None]]:
    """``{name: ("zero", None)}`` for the tensors among ``names`` (a new build's state dict) that draft 18 adds."""
    new = set(new_names())
    return {name: ("zero", None) for name in names if name in new}


def migrate_state(old: dict, fresh: dict) -> tuple[dict, list[tuple[str, str, str]], list[str]]:
    """**The tensor rule** (module docs): the state dict of a draft-17 checkpoint (``old``) as the new build's (``fresh``: a
    draft-18 agent's own state dict of the checkpoint's arguments, which gives the names, shapes and dtypes), tensor by
    tensor, by name: ``(state, rows, refusals)``. ``rows``: ``(name, rule, detail)`` for every tensor that is not a plain
    copy; ``refusals``: every reason the state cannot be migrated (then ``state`` is incomplete). The state's order is the
    new build's."""
    import torch

    rules = new_tensor_rules(fresh)
    out: dict = {}
    rows: list[tuple[str, str, str]] = []
    refusals: list[str] = []
    lacking = [n for n in new_names() if n not in rules]
    if lacking:
        refusals.append(f"the new build has no {lacking}: not an agent of encoder draft 18")
    for name, new in fresh.items():
        mine = old.get(name)
        if name in rules:
            if mine is not None:
                refusals.append(f"{name}: the checkpoint already has this tensor, which draft 18 adds: not a checkpoint of before it")
            else:
                out[name] = torch.zeros_like(new)
                rows.append((name, "zero", f"{list(new.shape)}"))
        elif mine is None:
            refusals.append(f"{name}: the new build has this tensor and the checkpoint lacks it; draft 18 does not add it")
        elif tuple(mine.shape) != tuple(new.shape) or mine.dtype != new.dtype:
            refusals.append(f"{name}: {list(mine.shape)} {mine.dtype} in the checkpoint, {list(new.shape)} {new.dtype} in the new build; "
                            "draft 18 does not change it")
        else:
            out[name] = mine
    extra = [k for k in old if k not in fresh]
    if extra:
        refusals.append(f"the checkpoint has {len(extra)} tensors the new build lacks: {extra[:8]}{' ...' if len(extra) > 8 else ''}")
    return out, rows, refusals


def strip_state(fresh: dict) -> dict:
    """A draft-18 state dict as draft 17 had it (`migrate_state`'s inverse view): without the three tensors draft 18 adds.
    What `migrate_intents` and `migrate_switch` hold their own files against before `migrate_state` adds draft 18's part."""
    rules = new_tensor_rules(fresh)
    return {k: v for k, v in fresh.items() if k not in rules}


# ---- the command line's part: the file migration (module docs "The command line") ------------------------------------
MIGRATION = "migrate_pellets.migrate/1"  # ``migrated_from.script``: this script's version
# The env's schema pair before draft 18 (schema 2.1): a policy-like file to migrate holds it.
PRE_PELLETS = {"version": [2, 1], "schema_hash": "7e56c7256371a200", "static_digest": "7b9c48c0aa9c2aa3"}
SHA_TABLE = "migrate_pellets.sha256.txt"  # beside the outputs: a line ``old sha256 -> new sha256`` per migration


class MigrationError(SystemExit):
    """A file ``migrate`` or ``check`` refuses (a SystemExit: the command line prints the message and exits 1)."""


def carried_differences(old: dict, new: dict, limit: int = 12) -> list[str]:
    """**The migrated state against the checkpoint, a second pass written apart from `migrate_state`**: why ``new`` is not
    ``old`` with draft 18's part added, a line each (empty: it is). Every tensor of the checkpoint equal under its name;
    the three tensors the checkpoint lacks all there and zero; no tensor besides."""
    import torch

    out: list[str] = []
    added = new_names()
    for name, t in old.items():
        n = new.get(name)
        if n is None:
            out.append(f"{name}: the migrated state lacks it")
        elif n.shape != t.shape or n.dtype != t.dtype or not torch.equal(n, t):
            out.append(f"{name}: not the checkpoint's tensor")
    for name in added:
        if name not in new:
            out.append(f"{name}: the migrated state lacks the row draft 18 adds")
        elif name in old:
            out.append(f"{name}: the checkpoint had it already")
        elif bool(new[name].any()):
            out.append(f"{name}: not zero")
    for name in new:
        if name not in old and name not in added:
            out.append(f"{name}: a tensor the checkpoint lacks and draft 18 does not add")
    return out[:limit] + ([f"... and {len(out) - limit} more"] if len(out) > limit else [])


def _env_has_columns(schema) -> list[str]:
    """What of draft 18's ``relics`` columns the env's schema lacks (none: `migrate` can run here)."""
    from .encoding import spec_data as S

    have = {c.name for c in schema["relics"].columns} if "relics" in schema.tables else set()
    return [f"relics.{c}" for c in S.DRAFT18_RELIC_FLAGS if c not in have]


def plan(src: str, carry: tuple[str, ...] = ()) -> dict:
    """What ``migrate`` would do with ``src``, and the migrated checkpoint when nothing refuses (module docs): a report dict
    with ``keys`` (key, kind, action), ``tensors`` (name, rule, detail: the ones that are not plain copies), ``refusals``
    (empty: it migrates), ``format``, ``schema`` (from, to), ``migrated_from`` and ``out`` (the migrated checkpoint, or
    None). Writes nothing. `MigrationError` for a file torch cannot read or of neither family."""
    import torch
    import sts_env

    from . import migrate_intents as MI
    from . import migrate_switch as MS
    from .source import source_info

    try:
        digest, size = MS.sha256(src), Path(src).stat().st_size
        ck = MS.load_ckpt(src)
        fmt, _unlisted, missing = MS.recognise(ck, src, strict=False)
    except OSError as e:
        raise MigrationError(f"migrate_pellets: {src} cannot be read: {type(e).__name__}: {e}") from None
    except SystemExit as e:  # (`migrate_switch`'s UnreadableError and FormatError, under this script's name)
        raise MigrationError(str(e).replace("migrate_switch:", "migrate_pellets:", 1)) from None
    rep: dict = {"src": str(src), "sha256": digest, "bytes": size, "format": fmt.name, "family": fmt.family, "written_by": fmt.written_by,
                 "notes": [], "tensors": [], "out": None, "whead": None, "counts": {}}
    if missing:
        rep["notes"].append(f"it lacks keys its format holds: {missing} (run records: nothing to carry)")
    rep["keys"], refusals, dropped = MI.key_rules(ck, carry, draft=18)
    env_schema = sts_env.VecEnv(1, num_threads=1).schema()
    to, own = MS._schema_pair(env_schema), MS._pair_of(ck)
    rep["schema"] = {"from": own, "to": to}
    state = ck.get("model")
    prev = ck.get("migrated_from") if isinstance(ck.get("migrated_from"), dict) else None
    # Step 1: the source is a checkpoint of encoder draft 17 (schema 2.1), no other.
    before, why16, why17 = MS.pre_switch(ck), MI.pre_intents(ck), pre_pellets(ck)
    if before is not None:
        refusals.append(f"it is {MS.REFUSAL} ({before}): that script carries it to the running draft in one run")
    elif why16 is not None:
        refusals.append(f"it is {MI.REFUSAL} ({why16}): that script carries it to the running draft in one run")
    elif why17 is None:
        has = isinstance(state, dict) and ANCHOR in state
        refusals.append("it is not a checkpoint of before Orange Pellets' columns: "
                        + ("its RELIC token has the three need_* rows (encoder draft 18: already migrated"
                           + (f" by this script from sha256 {prev.get('of', {}).get('sha256')}" if prev and prev.get("script") == MIGRATION else "")
                           + ", or trained at it)" if has else "its model has no RELIC flag rows (not the transformer agent's)"))
    elif own is not None and own != PRE_PELLETS:
        refusals.append(f"its schema pair is {own}, not schema 2.1's {PRE_PELLETS}: this script migrates encoder draft 17 (schema "
                        "2.1) alone")
    lacks = _env_has_columns(env_schema)
    if lacks:
        refusals.append(f"the env is {to}, without {', '.join(lacks)}: `migrate` runs at encoder draft 18's commit or after it")
    args = ck.get("init_args") if fmt.family == "w" else ck.get("args")
    new_state = None
    if not isinstance(state, dict) or not MS._is_state_dict(state):
        refusals.append("its 'model' is not a state dict (a dictionary of tensors)")
    elif not refusals:
        try:
            agent, _tables, _schema = MS._new_build(args)  # (no value of draft 18 is drawn: the seed decides nothing kept)
        except SystemExit as e:
            raise MigrationError(str(e).replace("migrate_switch:", "migrate_pellets:", 1)) from None
        # This script's rule carries draft 17 to draft 18. The running encoder is draft 19 (the held card's cost on POWER),
        # so the new build is first read as draft 18 had it (`migrate_held_cost.strip_state`), and that draft's own rule
        # adds its part at the end (`migrate_held_cost.migrate_state`: two zero tensors, the function this script's).
        from . import migrate_held_cost as MH

        full = agent.state_dict()
        fresh = MH.strip_state(full)
        new_state, rows, bad = migrate_state(state, fresh)
        rep["tensors"] = rows
        rep["counts"] = {"file": len(state), "new": len(full), "copied": len(fresh) - len(rows)}
        refusals += bad
        if not bad:
            diffs = carried_differences(state, new_state)
            if diffs:
                refusals.append("the migrated state is not the checkpoint's with draft 18's part added:\n      " + "\n      ".join(diffs))
            new_state, rows19, bad19 = MH.migrate_state(new_state, full)
            rep["tensors"] = rows + [(name, "draft 19: " + rule, detail) for name, rule, detail in rows19]
            refusals += ["draft 19: " + r for r in bad19]
            bad = bad19
        if not bad:
            try:  # (the whole state, strictly: every tensor of the new build, none besides)
                agent.load_state_dict(new_state)
            except RuntimeError as e:
                refusals.append(f"the migrated state does not load strictly into the new build: {str(e)[:400]}")
            else:
                rep["gate"] = MI.beta_intent_range(agent)  # (the checkpoint's own values: draft 18 writes none)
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
        "previous": prev, "draft": {"from": 17, "to": 19}, "schema": {"from": own, "to": to},
        "source": {k: src_info.get(k) for k in ("commit", "dirty", "from")}, "torch": torch.__version__,
        "gate": rep.get("gate"), "zero": new_names(), "dropped": [d["key"] for d in dropped], "dropped_states": dropped,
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
    """The printed tables of a `plan`: the file, its format, the schema pairs, the key table, the tensors that are not plain
    copies, ``beta_intent`` as the checkpoint has it, the record's original, the refusals."""
    from . import migrate_switch as MS

    out = [f"file {rep['src']}", f"  sha256 {rep['sha256']}, {rep['bytes']} bytes",
           f"  format {rep['format']} ({rep['family']}-like; {rep['written_by']})"]
    out += [f"  note: {n}" for n in rep["notes"]]
    own = rep["schema"]["from"]
    out.append(f"  schema {MS._pair_text(own)} -> {MS._pair_text(rep['schema']['to'])}"
               + ("" if own is not None else " (a W-like file holds none: its model's names and shapes are held to draft 17's instead)"))
    w = max(len(k) for k, _, _ in rep["keys"])
    wk = max(len(kind) for _, kind, _ in rep["keys"])
    out.append("  keys (each in one line of the rule table):")
    out += [f"    {k:<{w}}  {kind:<{wk}}  {action}" for k, kind, action in rep["keys"]]
    if rep.get("whead"):
        out.append(f"  whead: {rep['whead']}")
    if rep["tensors"]:
        c = rep["counts"]
        out.append(f"  tensors of model ({c.get('file')} in the file, {c.get('new')} in the new build): copied {c.get('copied')} | "
                   f"zero: {len(rep['tensors'])}")
        out += [f"    {name}: {rule} ({detail})" for name, rule, detail in rep["tensors"]]
    g = rep.get("gate")
    if g:
        out.append(f"  beta_intent, as the checkpoint has it: {g['blocks']} blocks' in [{g['min']:g}, {g['max']:g}]")
    mf = rep["migrated_from"]
    out.append(f"  migrated_from: the original {mf['file']} (sha256 {mf['sha256']}): {mf['original']}"
               + ("; the record the file carried is kept as `previous`" if mf["previous"] else ""))
    if rep["refusals"]:
        out.append(f"  REFUSED ({len(rep['refusals'])}): nothing is written")
        out += [f"    - {r}" for r in rep["refusals"]]
    else:
        out.append("  nothing refused: `migrate IN OUT` writes the migrated file, RELIC's three new rows zero")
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
            raise MigrationError(f"migrate_pellets migrate: OUT is IN ({src}): the source is never overwritten")
        if d.exists() and not overwrite:
            raise MigrationError(f"migrate_pellets migrate: {dst} exists: nothing written (--overwrite replaces it; never IN)")
    rep = plan(src, carry)
    if dst is None:
        return rep
    if rep["refusals"]:
        raise MigrationError("\n".join(plan_lines(rep)) + f"\nmigrate_pellets migrate: {src} is refused; nothing written")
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


def draft_line(ck) -> str | None:
    """``inspect``'s word on draft 18 for a loaded checkpoint: None when it is of before draft 17 or no transformer agent's
    (`migrate_intents.inspect_lines` says what it is then); else whether it is of draft 17 (to migrate here) or of draft 18
    (the three rows: zero, as a migration or a new model leaves them, or trained)."""
    from .migrate_intents import _state

    state = _state(ck)
    if state is None or ANCHOR not in state:
        return None
    why = pre_pellets(ck)
    if why is not None:
        return f"encoder draft 17 ({why}): `python -m sts_train.migrate_pellets migrate IN OUT` migrates it"
    rows = [state[n] for n in new_names()]
    top = max(float(r.abs().max()) for r in rows)
    return ("encoder draft 18: RELIC's three need_* rows are "
            + ("zero (as a migration or a model built from scratch leaves them)" if top == 0 else f"trained (largest |value| {top:.3g})"))


def inspect_lines(path: str) -> list[str]:
    """``inspect``: `migrate_intents.inspect_lines` (the keys, the format, ``beta_intent``), which names the draft."""
    from . import migrate_intents as MI

    return MI.inspect_lines(path)


# ---- the check on recorded states (module docs "The check on recorded states") --------------------------------------
CHECK = "migrate_pellets.check/1"
# What schema 2.2 writes that 2.1 did not: the version itself, and the three columns appended to ``relics`` (a wider
# table: its old columns are compared, the new ones counted). Anything else that differs is listed UNEXPECTED by `check`.
WIDENED = "relics"
HASHES = "hashes"
# Why the pass with the encoder's deduplication on is reported, not judged (as at both earlier migrations): the distinct
# bags are embedded once each in the order of a hash of their row indices, and draft 18's row space is another (three more
# flag rows: every row past them moved), so the same sums may run in another order and their last bits move.
DEDUP_NOTE = "the bags' sums may run in another order under draft 18's row space"


def new_columns() -> dict[str, tuple[str, ...]]:
    """`check`'s declared differences between the env of before and this one, per table: the columns schema 2.2 writes."""
    from .encoding import spec_data as S

    return {"scalars": ("schema_version",), WIDENED: tuple(S.DRAFT18_RELIC_FLAGS)}


def widen(old: dict) -> dict:
    """The rows of a states file of before (schema 2.1) as this env's shapes: ``relics`` with three zero columns appended
    (the bits absent). For `check`'s pass on the reference's own rows alone: the same tensors in, so a migrated network
    that carried every tensor computes the reference to the bit. Never a reader of old data (`featurizer.check_relics`
    refuses rows of before; a fit's rows are built again by replay)."""
    out = dict(old)
    r = old[WIDENED]
    out[WIDENED] = np.concatenate([r, np.zeros((*r.shape[:-1], len(new_columns()[WIDENED])), dtype=r.dtype)], axis=-1)
    return out


def table_differences(old: dict, new: dict, schema, sets) -> tuple[list[dict], "object"]:
    """The tables of two states files of the same decisions, the env of before against this one, table by table:
    ``(lines, apart)``. A line per table column that differs anywhere (``hashes``: per row, an observation table's hash):
    ``{"table", "column", "states", "by_set", "class"}``, ``class`` "new" (a column of `new_columns`: for the three
    appended to ``relics``, the states where it is not zero; the ``hashes`` rows of those two tables) or "UNEXPECTED";
    ``apart``: the states where a cell differs outside the declared columns (their outputs are judged apart). A table of
    another shape (but ``relics`` wider by exactly the three columns) is one UNEXPECTED line."""
    from .migrate_intents import SETS

    declared = new_columns()
    lines: list[dict] = []
    n = len(old["mask"])
    apart = np.zeros(n, dtype=bool)
    by_set = lambda hit: {SETS[i]: int((hit & (sets == i)).sum()) for i in range(len(SETS))}  # noqa: E731
    for t in sorted(k for k in old if hasattr(old[k], "ndim") and k in schema.tables and k in new):
        a, b = old[t], new[t]
        if t == WIDENED and a.dtype == b.dtype and a.shape[:-1] == b.shape[:-1] and b.shape[-1] == a.shape[-1] + len(declared[t]):
            for name in declared[t]:  # the appended columns: where each holds a value
                hit = (b[..., schema.col(t, name)] != 0).reshape(n, -1).any(axis=1)
                if hit.any():
                    lines.append({"table": t, "column": name, "states": int(hit.sum()), "by_set": by_set(hit), "class": "new"})
            b = b[..., : a.shape[-1]]
        if a.shape != b.shape or a.dtype != b.dtype:
            lines.append({"table": t, "column": f"shape {list(a.shape[1:])} {a.dtype} -> {list(new[t].shape[1:])} {new[t].dtype}", "states": n,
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
            per_col = d.reshape(n, -1, d.shape[-1]).any(axis=1) if d.ndim >= 2 else d[:, None]
            of = {}
        for c in np.flatnonzero(per_col.any(axis=0)).tolist():
            name = names.get(c, f"column {c}") if d.ndim >= 2 else t
            hit = per_col[:, c]
            cls = "new" if (name in declared.get(t, ()) or (t == HASHES and of.get(c) in declared)) else "UNEXPECTED"
            if cls == "UNEXPECTED":
                apart |= hit
            lines.append({"table": t, "column": name, "states": int(hit.sum()), "by_set": by_set(hit), "class": cls})
    return lines, apart


def pellets_counts(new: dict, schema) -> dict:
    """How much of the relic's state a states file holds: the states with an Orange Pellets row, those with a bit set,
    and the states per pattern of the three bits (``"101"``: an Attack and a Power still owed), so that a passed check says
    what it saw."""
    import sts_env

    from .encoding import spec_data as S

    names = list(sts_env.vocab_names().get("relic") or [])
    code = names.index("OrangePellets") + 1 if "OrangePellets" in names else -1
    r = new[WIDENED]
    held = (r[..., schema.col(WIDENED, "relic_id")] == code).any(axis=1)
    bits = np.stack([(r[..., schema.col(WIDENED, c)] != 0).any(axis=1) for c in S.DRAFT18_RELIC_FLAGS], axis=1)
    pats: dict[str, int] = {}
    for row in bits[held].astype(int).tolist():
        key = "".join(map(str, row))
        pats[key] = pats.get(key, 0) + 1
    return {"states": int(len(held)), "held": int(held.sum()), "bit_set": int(bits.any(axis=1).sum()),
            "bit_set_not_held": int((bits.any(axis=1) & ~held).sum()), "patterns_when_held": dict(sorted(pats.items()))}


def check(migrated: str, ref: str, ref_states: str, states_path: str, out: str | None = None, batch: int | None = None,
          echo: bool = False) -> dict:
    """``check`` (module docs): the migrated file against the reference of the unmigrated network. ``ref``:
    `migrate_intents.record`'s file on ``ref_states`` (the env of before); ``states_path``: the same decisions in this env.
    Returns the report (``ok``: the tables equal outside the declared columns, and with the deduplication off every output
    equal bit for bit and the greedy action equal on every state, on the reference's own rows widened and on this env's;
    the pass with the deduplication on is a report, `DEDUP_NOTE`); writes it to ``out`` as json."""
    import torch
    import sts_env

    from . import migrate_intents as MI
    from . import migrate_switch as MS

    lines: list[str] = []

    def say(line: str) -> None:
        lines.append(line)
        if echo:
            print(line, flush=True)

    with np.load(ref, allow_pickle=False) as z:
        want = {k: z[k] for k in z.files if k != "meta"}
        want_meta = json.loads(str(z["meta"]))
    old, old_meta = MI.load_states(ref_states)
    new, new_meta = MI.load_states(states_path)
    ck = MS.load_ckpt(migrated)
    mf = ck.get("migrated_from") if isinstance(ck, dict) else None
    own = MS._pair_of(ck) if isinstance(ck, dict) else None
    del ck
    if not isinstance(mf, dict) or mf.get("script") != MIGRATION:
        raise MigrationError(f"migrate_pellets check: {migrated} holds no record of this script (`migrate` wrote no such file)")
    if mf["of"]["sha256"] != want_meta["checkpoint"]["sha256"]:
        raise MigrationError(f"migrate_pellets check: {migrated} was migrated from sha256 {mf['of']['sha256']}, and {ref} is the reference "
                             f"of {want_meta['checkpoint']['file']}, sha256 {want_meta['checkpoint']['sha256']}: not the same network")
    if MI._file_sha256(ref_states) != want_meta["states"]["sha256"]:
        raise MigrationError(f"migrate_pellets check: {ref_states} is not the states file the reference was recorded on")
    for k in ("game", "arm", "step"):
        if not np.array_equal(old[k], new[k]):
            raise MigrationError(f"migrate_pellets check: the two states files are not of the same decisions ({k} differs): record "
                                 f"{states_path} with `states --plan {ref_states}`")
    schema = sts_env.VecEnv(1, num_threads=1).schema()
    lacks = _env_has_columns(schema)
    if lacks:
        raise MigrationError(f"migrate_pellets check: the env is {MS._schema_pair(schema)}, without {', '.join(lacks)}")
    sets = new["arm"]
    n = len(sets)
    in_set = {name: sets == i for i, name in enumerate(MI.SETS)}
    batch = int(batch or (want_meta.get("settings") or {}).get("batch", MI.BATCH))
    mach = MS.machine()
    wm = want_meta.get("machine") or {}
    differs = {k: [wm.get(k), mach.get(k)] for k in MS.IDENTITY if wm.get(k) != mach.get(k)}
    if want_meta.get("torch") != torch.__version__:
        differs["torch"] = [want_meta.get("torch"), torch.__version__]
    rep: dict = {"check": CHECK, "migrated": {"file": Path(migrated).name, "sha256": MI._file_sha256(migrated), "migrated_from": mf, "schema": own},
                 "reference": {"file": Path(ref).name, "sha256": MI._file_sha256(ref), "commit": (want_meta.get("source") or {}).get("commit"),
                               "env": want_meta.get("env"), "machine": wm, "torch": want_meta.get("torch")},
                 "states": {"n": n, "sets": {k: int(v.sum()) for k, v in in_set.items()}, "cells": new_meta.get("cells"),
                            "old": {"file": Path(ref_states).name, "sha256": MI._file_sha256(ref_states), "env_schema": old_meta.get("env_schema")},
                            "new": {"file": Path(states_path).name, "sha256": MI._file_sha256(states_path), "env_schema": new_meta.get("env_schema")}},
                 "machine": mach, "torch": torch.__version__, "identity_differs": differs, "batch": batch}
    say(f"check {migrated} (migrated from sha256 {mf['of']['sha256'][:16]}) against {ref} (recorded at commit "
        f"{rep['reference']['commit']}, schema {(want_meta.get('env') or {}).get('version')}) on {n} states: "
        + ", ".join(f"{k} {v}" for k, v in rep["states"]["sets"].items()))
    if differs:
        say("  ANOTHER IDENTITY than the reference's (" + "; ".join(f"{k}: reference {x}, now {y}" for k, (x, y) in differs.items())
            + "): the last bits depend on these; an inexact output below may be this, not the migration")
    ok = True
    if own is not None and own != MS._schema_pair(schema):
        say(f"  the migrated file's schema {own} is not this env's {MS._schema_pair(schema)}: migrate it again on this env")
        ok = False
    rep["pellets"] = pellets_counts(new, schema)
    p = rep["pellets"]
    say(f"  Orange Pellets in this env's rows: held at {p['held']} of {p['states']} states, a bit set at {p['bit_set']} "
        f"({p['bit_set_not_held']} of them without the relic: must be 0); the three bits (attack, skill, power) where held: "
        + (", ".join(f"{k} x {v}" for k, v in p["patterns_when_held"].items()) or "none"))
    ok &= p["bit_set_not_held"] == 0
    # The tables: the same decisions in the env of before and in this one.
    tlines, apart = table_differences(old, new, schema, sets)
    bad = [x for x in tlines if x["class"] == "UNEXPECTED"]
    compared = sorted(k for k in old if k in schema.tables and k in new)
    rep["tables"] = {"compared": compared, "differ": tlines, "apart_states": int(apart.sum()), "ok": not bad}
    say(f"  THE TABLES ({len(compared)} tables, the env of before against this one): "
        + ("equal outside the columns schema 2.2 writes" if not bad else "DIFFER"))
    for x in tlines:
        say(f"    {x['table']}.{x['column']}: {'holds a value' if x['table'] == WIDENED and x['class'] == 'new' else 'differs'} at "
            f"{x['states']} states ({', '.join(f'{k} {v}' for k, v in x['by_set'].items())}): "
            + {"new": "a column schema 2.2 writes", "UNEXPECTED": "UNEXPECTED"}[x["class"]])
    ok &= not bad
    # The function: the migrated network on the reference's own rows (widened: the bits absent), then on this env's.
    _fmt, agent, tables, net = MI._load_network(migrated)
    bound = MI.function_bound(agent)
    got_old = MI.both_dedups(agent, tables, net, widen(old), batch)
    d_old = MI.output_differences(got_old, want)
    got_new = MI.both_dedups(agent, tables, net, new, batch)
    d_new = MI.output_differences(got_new, want, ~apart)
    d_apart = MI.output_differences(got_new, want, apart) if apart.any() else None
    rep["function"] = {"on_reference_rows": d_old, "on_new_rows": d_new, "on_new_rows_apart": d_apart}
    for title, d in (("the reference's own rows, relics widened with three zero columns (the env of before; the same tensors in)", d_old),
                     (f"this env's rows{f' (the {int(apart.sum())} states apart left out)' if apart.any() else ''}", d_new)):
        same, word = MI.function_verdict(d, bound)
        exact_d = all(v["exact"] for k, v in d.items() if not k.startswith("greedy") and k.endswith("_dedup"))
        say(f"  THE FUNCTION, the migrated network on {title}: the deduplication off (each token embedded on its own: the "
            f"verdict): {word}; on (a report: {DEDUP_NOTE}): "
            f"{'exact (bit for bit)' if exact_d else 'not exact'}")
        for k, v in d.items():
            say(f"    {k:<18} " + (f"differs on {v['differs']} of {v['states']} states" if k.startswith("greedy") else
                                   ("exact" if v["exact"] else f"max |difference| {v['max_abs']:.3g} at state {v['state']}; "
                                    f"{v['states_differing']} of {v['states']} states differ")))
        ok &= same and d["greedy"]["differs"] == 0
    if d_apart is not None:
        say(f"    on the {int(apart.sum())} states apart (a column differs that schema 2.2 does not write: reported, not judged): "
            + ", ".join(f"{k} {'exact' if v['exact'] else format(v['max_abs'], '.3g')}" for k, v in d_apart.items() if not k.startswith("greedy")))
    rep["ok"] = bool(ok)
    say(f"  CHECK: {'PASS' if ok else 'FAIL'}")
    rep["lines"] = lines
    if out:
        Path(out).write_text(json.dumps(rep, indent=1, sort_keys=True, default=str) + "\n")
    return rep


def parse_args(argv: list[str] | None = None):
    import argparse

    p = argparse.ArgumentParser(
        prog="python -m sts_train.migrate_pellets",
        description="Encoding draft 18's migration of a checkpoint (Orange Pellets' state, schema 2.2's three relics columns; "
                    "docs/research/2026-12-15-pellets-switch): inspect, migrate (--list: the dry run), and the check on recorded "
                    "states (states, record, check).")
    sub = p.add_subparsers(dest="cmd", required=True)
    i = sub.add_parser("inspect", help="print a checkpoint's keys, tensors, format and draft; computes nothing")
    i.add_argument("ckpts", nargs="+", metavar="CKPT")
    m = sub.add_parser("migrate", help="migrate a checkpoint of encoder draft 17 (schema 2.1) to draft 18, RELIC's three new rows zero",
                       description="`migrate --list IN` prints what would happen to every top-level key and to every tensor that "
                                   "is not a plain copy, writes nothing, and exits 1 on anything it would refuse. `migrate IN OUT` "
                                   "writes the migrated file (never over IN, never over an existing file without --overwrite), its "
                                   "record <OUT's stem>.json and a line of migrate_pellets.sha256.txt beside it. Every optimizer state "
                                   "is dropped (positional; a later fit starts every parameter's state afresh). beta_intent is the "
                                   "checkpoint's. A file already of draft 18, a file of before draft 17 and a file torch cannot read "
                                   "are refused by name.")
    m.add_argument("src", metavar="IN", help="the checkpoint of before Orange Pellets' columns (any format migrate_switch recognises)")
    m.add_argument("dst", metavar="OUT", nargs="?", default=None, help="the migrated file to write (omit with --list)")
    m.add_argument("--list", action="store_true", help="the dry run: print the tables, write nothing")
    m.add_argument("--carry", action="append", default=[], metavar="KEY",
                   help="carry this unknown top-level key verbatim although it holds tensors (refused otherwise); repeatable")
    m.add_argument("--overwrite", action="store_true", help="replace an existing OUT (never IN)")
    s = sub.add_parser("states", help="recorded states: decisions of stored games as observation rows, by replay (migrate_intents')")
    s.add_argument("--games", required=True, metavar="DIR", help="worlds.parquet, games.parquet and summary.json (its env_config)")
    s.add_argument("--out", required=True, metavar="STATES.npz")
    s.add_argument("--plan", default=None, metavar="STATES.npz", help="take this states file's (game, arm, step) rows instead of drawing")
    s.add_argument("--every", type=int, default=1, metavar="K", help="with --plan: each K-th of its rows (default 1: all)")
    s.add_argument("--nodome-games", type=int, default=150, help="worlds of the greedy arm to replay (default 150)")
    s.add_argument("--dome-games", type=int, default=220, help="worlds of the dome arm with a forced take to replay (default 220)")
    s.add_argument("--per-cell", type=int, default=2, help="decisions kept of every (act, room kind) cell of a world (default 2)")
    r = sub.add_parser("record", help="a checkpoint's outputs on a states file (migrate_intents'; a draft-17 network: in a checkout of before)")
    r.add_argument("--ckpt", required=True)
    r.add_argument("--states", required=True, metavar="STATES.npz")
    r.add_argument("--out", required=True, metavar="REF.npz")
    r.add_argument("--torch-threads", type=int, default=1, help="torch CPU threads (default 1): part of a recording's identity")
    c = sub.add_parser("check", help="the migrated file against the unmigrated network's recorded outputs")
    c.add_argument("--migrated", required=True, help="the file `migrate` wrote")
    c.add_argument("--ref", required=True, metavar="REF.npz", help="`record`'s file of the unmigrated network, made in a checkout of before")
    c.add_argument("--ref-states", required=True, metavar="OLD.npz", help="the states file the reference was recorded on (the env of before)")
    c.add_argument("--states", required=True, metavar="NEW.npz", help="the same decisions in this env (`states --plan OLD.npz`)")
    c.add_argument("--out", default=None, metavar="CHECK.json")
    c.add_argument("--torch-threads", type=int, default=None, help="torch CPU threads (default: the reference's recorded count)")
    return p.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    from . import migrate_intents as MI

    args = parse_args(argv)
    if args.cmd == "inspect":
        for c in args.ckpts:
            print("\n".join(inspect_lines(c)), flush=True)
        return 0
    if args.cmd == "migrate":
        if args.list and args.dst is not None:
            raise SystemExit("migrate_pellets migrate: --list writes nothing: give IN alone")
        if not args.list and args.dst is None:
            raise SystemExit("migrate_pellets migrate: give OUT, or --list for the dry run")
        rep = migrate(args.src, None if args.list else args.dst, tuple(args.carry), args.overwrite)
        print("\n".join(plan_lines(rep)), flush=True)
        if args.list:
            return 1 if rep["refusals"] else 0
        g = rep["migrated_from"].get("gate") or {}
        print(f"migrate_pellets migrate: {args.src} (sha256 {rep['sha256']}) -> {rep['dst']} (sha256 {rep['new_sha256']}), RELIC's "
              f"three need_* rows zero, its beta_intent as it was ([{g.get('min', 0):g}, {g.get('max', 0):g}]); dropped "
              f"{rep['migrated_from']['dropped']}; the record {rep['record']}; the line is appended to "
              f"{Path(rep['dst']).parent / SHA_TABLE}", flush=True)
        return 0
    if args.cmd == "states":
        meta = MI.states(args.games, args.out, {"nodome": args.nodome_games, "dome": args.dome_games}, args.per_cell, args.plan, every=args.every)
        print(f"migrate_pellets states: {meta['n']} decisions of {meta['worlds']} worlds ({meta['sets']}) -> {args.out}; env "
              f"{meta['env_schema']}; cells {meta['cells']}", flush=True)
        return 0
    import torch

    if args.cmd == "record":
        torch.set_num_threads(args.torch_threads)
        _arrays, meta = MI.record(args.ckpt, args.states, args.out)
        c, mch = meta["checkpoint"], meta["machine"]
        print(f"migrate_pellets record: {c['file']} ({c['format']}, sha256 {c['sha256'][:16]}) on {meta['states']['n']} states of "
              f"{meta['states']['file']}: {', '.join(meta['outputs'])} -> {args.out}; env {meta['env']}, commit "
              f"{meta['source'].get('commit')}; {mch['threads']} threads, CPU capability {mch['capability']}, {mch['cpu']}", flush=True)
        return 0
    with np.load(args.ref, allow_pickle=False) as z:
        recorded = (json.loads(str(z["meta"])).get("machine") or {}).get("threads")
    torch.set_num_threads(args.torch_threads or recorded or 1)
    rep = check(args.migrated, args.ref, args.ref_states, args.states, args.out, echo=True)
    return 0 if rep["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
