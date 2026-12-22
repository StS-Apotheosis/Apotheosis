"""The switch's migration tool: the recorder (W0), which lands on ``main`` before the switch, and the migration with its
comparison (W4), which land with it. Part 1 below is the recorder's; "Part 2" the migration's.

The switch (schema 1.26 to 2.0, encoder draft 15 to 16; ``docs/research/2026-11-22-multichar/switch/README.md``, section 3)
migrates every kept network, and the migrated network must compute the original's function on Ironclad states. Old and
new encoders cannot be imported into one process, so the reference is **recorded outputs**, made by this module at a
pre-switch commit; the migration (``migrate``) and the comparison (``compare``) come with the switch itself (W4) and read
what this module writes. CPU only, float32. torch.

    uv run python -m sts_train.migrate_switch inspect CKPT [CKPT ...]
    uv run python -m sts_train.migrate_switch record --ckpt CKPT --rows PARITY.npz --out REF.npz
    uv run python -m sts_train.migrate_switch fixture --out python/sts_train/tests/data/switch

- **``inspect``** prints a checkpoint's top-level keys (each value's type, and its value when it is small), every tensor
  of its state dicts (``model``, ``whead``: name, shape, dtype), a summary of each optimizer state, and the format this
  module recognises it as (or why it recognises none). It loads the file on the CPU, memory-mapped, and computes
  nothing: a text listing to send back when a real file surprises the recorder.
- **``record``**: a checkpoint of any format of `FORMATS` and a rows file (an export's ``parity.npz``: ``obs.<table>``
  arrays, the observations) -> ``REF.npz``, the network's outputs on every row: for a **policy-like** file ``logits``
  (masked: illegal actions at -1e9), ``logits_batched``, ``value`` (the routed value) and, with two stacks, ``value_v``
  and ``value_w`` (``stack="combat"`` and ``stack="macro"``); for a **W-like** file the same of its assembled agent (its
  ``model`` with ``whead`` in ``w``, `wnet.load_wnet`'s rule) and ``value_wnet`` (`wnet.WNet`'s logit, the W fit's own
  pass). Computed by `export_numpy.reference` (one observation at a time; ``logits_batched`` 64 at a time) and
  `wnet.load_wnet`, on the CPU, in float32, on the padded layout, **with the encoder's bag deduplication off** (each token
  embedded on its own: the reference a migrated network must equal bit for bit, `tests/test_encoding.same_function`).
  The file's ``meta`` (JSON) names the checkpoint (sha256, size, format, keys), the rows (sha256, rows), the schema pair
  of the checkpoint and of the env at recording, the commit (`source.source_info`), torch's version and the settings.
  ``REF.npz`` is written byte for byte the same by two runs on the same inputs at the same commit, on one host at one
  thread count (no times inside). Refuses an env that is not schema 1.26's pair, a rows file whose ``meta.env_schema``
  is not that pair (`rows_pre_switch`), and a checkpoint that lacks one of the network's tensors named by
  ``eval.LATE_KEYS``, which ``eval.load_weights`` lets be missing (they would take unseeded values; the meta lists them
  as ``checkpoint.late_keys``).

**A reference's identity** (the review of 2026-11-23, findings 1 and 2): the outputs' last bits depend on PyTorch's CPU
kernel level and on the thread count, besides the network and the rows. ``meta.machine`` records both, with the CPU's
model line, numpy's version and ``torch.__config__.parallel_info()``; ``--torch-threads`` defaults to 1. **What W4's
``compare`` does with them** (`match` is the rule): it compares exactly only when its own CPU model, capability and
thread count are the reference's (then the design's "exact with the deduplication off" applies: anything else is a failure), and
otherwise uses the design's T2 tolerances, passed to `match` as its ``bound`` (``logits`` over the legal actions 1e-4,
the values 1e-5; `REF_BOUND`, `match`'s default, is for the fixture's small networks only), saying in its output which
it applied and why; under a tolerance it compares ``greedy`` on its own. ``logits_batched`` is
comparable only with the same batching (``meta.settings.batch``, file order) and never feeds the greedy check.
- **``fixture``** builds what the switch's tests use in place of the real checkpoints (README 3.2, T1), at a pre-switch
  commit only (it refuses any other env schema): one small random policy (a W tower, the kept networks' encoding switches)
  and one W-like pair, the rows of four recorded Ironclad episodes in the pre-switch layout (every row holding Panacea or
  Apparition among them: `SWITCH_CARDS`), and each format's
  reference as ``record`` writes it. The checkpoint files themselves are not stored (eight files of each format's full
  keys would be ten times the fixture): `materialize` writes them from ``networks.npz`` and ``fixture.json``, byte for byte
  the files the references were recorded on (``fixture.json`` holds their sha256).

**The formats** (README 3.1; read at their save sites, the line numbers of ``main`` c96b64ab): recognised by their keys,
since three of the five kept files carry no format tag. A file with ``model``, ``whead`` and ``init_args`` is W-like; one
with ``model``, ``args`` and ``schema_raw`` is policy-like; `recognise` then names the format by its tag or records and
checks the keys it must hold. Anything else is refused with the list of formats. A key a format's entry does not name is
listed (``meta.unlisted_keys``, and by ``inspect``), not refused: ``record`` reads only the network.

Q7 (README 3.2, the switch's questions file): ``export_numpy``'s own command line is not the recorder. Its ``--parity-rows``
path does record ``logits``, ``value``, ``value_v``, ``value_w`` and with ``--w-fit`` ``value_wnet``, but it computes them
with the deduplication on (``value_wnet`` inside `export_numpy.w_fit_logits`'s own `wnet.load_wnet`, which a caller
cannot turn off), it refuses architectures the numpy pass cannot run (the reference does not need the numpy pass), a W
fit needs its init checkpoint beside it and is rewritten as ``<stem>.agent.pt`` next to the original, the rows' ``step``
is overwritten with -1 (the replayable rows' link to their episodes), and it writes no format, no checkpoint keys and no
env schema pair. So ``record`` is a thin wrapper over `export_numpy.reference` and `wnet.load_wnet` instead.

**Part 2: the migration (W4), at the switch's commit and after it** (README 3.1 and 3.2).

    uv run python -m sts_train.migrate_switch migrate --list IN          # the dry run: prints, writes nothing
    uv run python -m sts_train.migrate_switch migrate IN OUT
    uv run python -m sts_train.migrate_switch compare REF.npz MIGRATED --rows PARITY.npz

- **``migrate IN OUT``** writes the migrated checkpoint and prints two tables. *The key table*: every top-level key in
  exactly one line (`key_rules`): ``model`` migrated tensor by tensor; ``whead`` carried after it loads strictly into
  the new build's ``w``; **every optimizer state dropped** (`OPTIMIZER_KEYS`; any other key that holds an optimizer's
  ``state_dict`` stops the script by name); the schema keys rewritten to the new env's; the arguments and the run
  records carried verbatim; a key no line names carried and listed (question Q3), unless it holds tensors (a state dict
  with no rule: refused unless ``--carry KEY``); ``migrated_from`` added (the source's sha256, the schema pairs, this
  script's version and commit, the redraw seed, the dropped keys). *The tensor table*, per tensor of the new build its
  old shape, new shape and rule (`migrate_state`): the same name and shape copied; ``E_type``'s rows **by token-type
  name** from the old list of the checkpoint's configuration (written here, `OLD_COMBAT_TYPES` ...); the tensors the
  switch adds, by name, at zero (`NEW_ZERO_TABLES`, the new number keys and flags) or at their initial values
  (``E_orb``, ``E_stance``, ORB's mixer and type row); the appended ids' rows of the identity tables redrawn
  (`IDENTITY_TABLES`; ``Delta_card``'s zero); the card table's five buffers the new build's **after the assert by
  name** against the old 15 keys and 5 flags written here (`card_buffer_differences`); the action layout's and the
  encounter table's buffers asserted equal; anything else missing or of another shape refused, all refusals listed.
  ``migrated_from["model_sha256"]`` is `model_sha256` of the migrated ``model``.
  The steps: the source is checked (a file with schema keys must hold the pre-switch pair `PRE_SWITCH`; a W-like file
  holds none and its model must be the pre-switch build's shape, which the tensor rules check), the new model is built
  from the file's own arguments on the new env **under the fixed seed** `REDRAW_SEED`, the state is mapped, strictly
  loaded as a whole, and written. IN is never overwritten; a line ``old sha256 -> new sha256`` is appended to
  `SHA_TABLE` beside OUT. Two migrations of one file at one commit on one host write the same bytes.
- **``migrate --list IN``** prints the same tables and writes nothing; it exits 1 on anything ``migrate`` would refuse.
- **Initial values and the seed.** Every value a migration draws is the new build's own initial value under
  `REDRAW_SEED` (torch's generator): reproducible on one host and torch version (PyTorch's kernels decide the last bits
  of a seeded draw, as they do of an output); ``migrated_from`` records the seed, torch's version and the capability.
  No Ironclad state reads any of them (the id-range assert below), so the migrated function does not depend on them.
- **A file already migrated is refused**, not passed through: a second ``migrated_from`` would replace the original's
  sha256, which is what later tools match (`sts_bridge.search`'s ``UNTRAINED_CRITICS`` reads
  ``source.migrated_from.sha256``), and a copy under another hash would be one more file for no change. It is
  recognised by ``migrated_from``, by the env's own schema pair, or (a W-like file) by tensors the switch adds.
- **`pre_switch`** is the recogniser the guards call (README 3.4): why a loaded checkpoint or a bare state dict is a
  pre-switch one, or None; `pre_switch_refusal` the message, which names this script.
- **`widen`** builds the 2.0 row of a recorded 1.26 Ironclad row (README 3.2's table); **`replay_rows`** replays the
  rows that carry a step in this env, and the widened rows must equal the replayed ones in every table the network
  reads outside the three stated exclusions `REPLAY_EXCLUDED`, on the rows whose select Toolbox opened the opener's
  two columns (`TOOLBOX_COLUMNS`: schema 2.0 shows that opener, 1.26 showed none), and the cells the refreshed card
  values correct (`corrected_cells`: schema 2.0's hand rows hold what the card's own ``applyPowers`` gives
  now, 1.26's the cache of its last refresh; `CORRECTED_COLUMNS`' note) (`replay_differences`);
  **`appended_id_reads`** is the
  id-range assert: no row reads an identity row past the pre-port ids (`PRE_PORT_IDS`), which is what makes the redrawn
  rows unreachable from a reference.
- **``compare REF.npz MIGRATED --rows PARITY.npz``** (each step printed as it completes; the replay check first, an
  error in it caught, printed and failing the run while the passes still run) runs the migrated network on the
  reference's rows, widened, in ``record``'s setting, and prints per head (``logits`` over the legal actions, ``logits_batched``, ``value``,
  ``value_v``, ``value_w``, ``value_wnet``) whether it is equal bit for bit, the largest difference and the row it is
  at, then the greedy action: on the reference's CPU model, capability, thread count and torch **exact** is
  required, with the greedy action equal on every row: the FUNCTION verdict. On another identity it does not judge
  (`TOLERANCE`'s note: F1 of the training session's review of W0): it says to record the reference again on this
  machine at its pinned pre-switch commit and exits `RERECORD_EXIT` (3), unless ``--tolerance`` (`TOLERANCE`, 1e-4
  for logits and values) or ``--fixture-bound`` (`REF_BOUND`, the fixture's) is given. Each reference carries its own
  meta (commit, machine, torch), so references from two recording sessions on one host are compared alike. Then the same with the deduplication on,
  a REPORT against `DEDUP_REPORT_BOUND` (1e-4 on every head) that never fails the run, and the network on the replayed
  rows: the outputs must be the widened rows' bit for bit, since ``E_lasttype`` is zero at the migration, but on the
  rows that hold a corrected card value, whose outputs (W's and V's heads among them) are reported apart with their
  largest and mean differences, without a verdict; the corrected cells are counted by card, context and column and
  printed (`corrected_counts`: the training session's conditions 1 and 3, note 042). The VERDICT, and the exit code,
  are the function verdict and the replay check.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import io
import json
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path

import numpy as np

# The env's schema pair before the switch (schema 1.26: README 3.1, step 1 of ``migrate``). `fixture` refuses another.
PRE_SWITCH = {"version": [1, 26], "schema_hash": "91c39ffb8d66b3ce", "static_digest": "d7ba0924b7f48600"}
RECORDER = "migrate_switch.record/1"  # REF.npz's ``meta.recorder``: the format of the file this module writes
# The only cards an Ironclad meets whose encoding the switch changes: each gains a typed-effect key at encoder draft 16
# (Ghostly is Apparition). The fixture keeps every row that holds one (`_rows`), and ``record`` counts such rows
# (``meta.rows.switch_cards``): the training session's review of W0, note 035, F2.
SWITCH_CARDS = ("Panacea", "Ghostly")


# ---- the checkpoint formats (README 3.1) ---------------------------------------------------------------------------
@dataclass(frozen=True)
class Format:
    """One checkpoint format: ``name``; ``family`` "policy" or "w"; ``required``: the keys every file of it holds;
    ``optional``: the keys it may hold (a key carried from the file it started from, an optimizer state only some of its
    files keep); ``written_by``: its save site; ``tag``: how it is told from the other formats of its family."""

    name: str
    family: str
    required: frozenset
    optional: frozenset
    written_by: str
    tag: str


_PPO = frozenset({"model", "args", "schema_hash", "schema_raw", "static_digest", "env_config", "eval_env_config",
                  "git_hash", "source", "global_step"})
# ppo.py's optional records (its `_save_checkpoint`'s ``**extra`` and the reward terms' states) and the older key
# ``optimizer`` (distill_train.py:3490 strips it from a refit's carry).
_PPO_OPT = frozenset({"elite_bonus", "hallway_potion_tax", "key_bonus", "boss_bonus", "ema_updates", "optimizer"})
# A distill refit (distill_train.py:4470-4472) writes these and carries every other key of the file it started from.
_REFIT = frozenset({"model", "args", "schema_hash", "schema_raw", "static_digest", "git_hash", "source", "distill_step",
                    "refit_env_config"})
# Records other tools add to a policy file, which a fit then carries (README 3.1's run records).
_RECORDS = frozenset({"grown_from", "w_fit", "vtrunk", "vcontrast"})
_CARRIED = _PPO | _PPO_OPT | _REFIT | _RECORDS | {"distill_step", "pi3c"}  # what a fit's carry may bring along
_W_KIT = frozenset({"model", "whead", "args", "init_args", "step", "held_bce", "calibration", "opt"})

FORMATS: tuple[Format, ...] = (
    Format("ppo", "policy", _PPO, _PPO_OPT | _RECORDS,
           "ppo.py:6448-6467 (ckpt_<step>.pt, agent.pt, ema/<name>)", "no pi3c, distill_step or refit_env_config"),
    Format("distill-fresh", "policy", _PPO | {"distill_step"}, _RECORDS,
           "distill_train.py:4474-4477", "distill_step without refit_env_config"),
    Format("distill-refit", "policy", _REFIT, (_CARRIED - {"optimizer"}) - _REFIT,
           "distill_train.py:4470-4472 (the start's keys carried, :3490-3491; pi.macro_fit's path)",
           "refit_env_config, no pi3c record"),
    Format("pi-fit/1", "policy", frozenset({"model", "args", "schema_raw", "pi3c"}), _CARRIED | {"pi3c_opt"},
           "pi/fit.py:579-587 (the start's keys carried, :389; pi3c_opt in ckpt_<step>.pt only)",
           "pi3c.format == 'pi-fit/1'"),
    Format("pi3c-kit", "policy", frozenset({"model", "args", "schema_raw", "pi3c"}), _CARRIED | {"pi3c_opt"},
           "docs/research/2026-11-20-pi3c-chapter-kit/b300/data/vpwin/pi3c/scripts/pi3c.py:1074-1081 (archived)",
           "pi3c.harness == 'pi3c', no pi3c.format"),
    Format("wfit/1", "w", frozenset({"format", "model", "whead", "args", "init_args", "step", "target_steps", "held_parts",
                                     "pool_root_real", "held_bce", "calibration", "opt", "source"}), frozenset(),
           "wfit.py:744-750", "format == 'wfit/1'"),
    Format("wfit2-kit", "w", _W_KIT, frozenset(),
           "docs/research/2026-11-20-pi3c-chapter-kit/b300/data/wfit2/scripts/wfit2.py:735-737 (archived)",
           "no format, no harness"),
    Format("vpfit-kit", "w", _W_KIT | {"harness"}, frozenset(),
           "docs/research/2026-11-20-pi3c-chapter-kit/b300/data/vpwin/fit/scripts/vpfit.py:933-935 (archived)",
           "harness == 'vpfit', no format"),
)
BY_NAME = {f.name: f for f in FORMATS}
W_KEYS = ("model", "whead", "init_args")
POLICY_KEYS = ("model", "args", "schema_raw")


class FormatError(SystemExit):
    """A checkpoint this module does not recognise (a SystemExit: the command line prints the message and exits 1)."""


def formats_text() -> str:
    """The formats this module recognises, one line each with the keys that tell it (for refusals and ``--help``)."""
    lines = [f"W-like (keys {', '.join(W_KEYS)}) or policy-like (keys {', '.join(POLICY_KEYS)}); then:"]
    for f in FORMATS:
        lines.append(f"  {f.name:<14} {f.family:<6} {f.tag}; holds {', '.join(sorted(f.required))}  [{f.written_by}]")
    return "\n".join(lines)


def _family(ck: dict) -> str | None:
    if all(k in ck for k in W_KEYS):
        return "w"
    if all(k in ck for k in POLICY_KEYS):
        return "policy"
    return None


def _pick(ck: dict, family: str) -> str | None:
    """The format's name by its tag (`Format.tag`), or None."""
    if family == "w":
        if "format" in ck:
            return "wfit/1" if ck["format"] == "wfit/1" else None
        if "harness" in ck:
            return "vpfit-kit" if ck["harness"] == "vpfit" else None
        return "wfit2-kit"
    rec = ck.get("pi3c")
    if rec is not None:
        if not isinstance(rec, dict):
            return None
        if rec.get("format") == "pi-fit/1":
            return "pi-fit/1"
        return "pi3c-kit" if rec.get("format") is None and rec.get("harness") == "pi3c" else None
    if "refit_env_config" in ck:
        return "distill-refit"
    if "distill_step" in ck:
        return "distill-fresh"
    return "ppo"


def _nested(v) -> str:
    """A nested record one level deep: its scalar values in full, the rest by type (the tags ``pi3c.format`` and
    ``pi3c.harness`` among them)."""
    if not isinstance(v, dict):
        return type(v).__name__
    return "{" + ", ".join(f"{k}: {repr(x) if isinstance(x, (str, int, float, bool)) or x is None else type(x).__name__}"
                           for k, x in sorted(v.items(), key=lambda kv: str(kv[0]))) + "}"


def recognise(ck, path: str = "the checkpoint", strict: bool = True) -> tuple[Format, list[str], list[str]]:
    """``(format, unlisted keys, missing keys)`` of a loaded checkpoint (module docs "The formats"). FormatError, naming
    what it holds and every format, for a file of neither family; with ``strict`` also for one whose tag matches no
    format or that lacks a key its format always holds. Not ``strict`` (``record``: it reads only the network): such a
    file is taken as its family's (format ``unknown <family>-like`` when no tag matches), its missing keys returned."""
    if not isinstance(ck, dict):
        raise FormatError(f"migrate_switch: {path} is a {type(ck).__name__}, not a checkpoint dictionary. The formats "
                          f"this recorder knows:\n{formats_text()}")
    keys = sorted(map(str, ck))
    fam = _family(ck)
    name = _pick(ck, fam) if fam else None
    if name is None and fam is not None and not strict:
        return Format(f"unknown {fam}-like", fam, frozenset(W_KEYS if fam == "w" else POLICY_KEYS), frozenset(), "?",
                      "no tag matched"), [k for k in keys if k not in (W_KEYS if fam == "w" else POLICY_KEYS)], []
    if name is None:
        why = ("neither W-like nor policy-like" if fam is None else
               f"{fam}-like, but its tag matches no format (format {ck.get('format')!r}, harness {ck.get('harness')!r}, "
               f"pi3c {_nested(ck.get('pi3c'))})")
        raise FormatError(f"migrate_switch: {path} is not a checkpoint format this recorder knows ({why}). Its top-level keys: "
                          f"{keys}. The formats it knows:\n{formats_text()}\n(`python -m sts_train.migrate_switch inspect "
                          f"{path}` prints its keys and tensors: send that listing back.)")
    fmt = BY_NAME[name]
    missing = sorted(fmt.required - set(ck))
    if missing and strict:
        raise FormatError(f"migrate_switch: {path} looks like the format {name} ({fmt.tag}) but lacks its keys {missing}. Its "
                          f"top-level keys: {keys}. The formats this recorder knows:\n{formats_text()}")
    return fmt, sorted(k for k in keys if k not in fmt.required | fmt.optional), missing


# ---- inspect -------------------------------------------------------------------------------------------------------
def _is_state_dict(v) -> bool:
    import torch

    return isinstance(v, dict) and bool(v) and all(isinstance(t, torch.Tensor) for t in v.values())


def _is_opt_state(v) -> bool:
    return isinstance(v, dict) and set(v) == {"state", "param_groups"}


def _short(v, limit: int = 600) -> str:
    if isinstance(v, (str, int, float, bool)) or v is None:
        s = repr(v)
    elif isinstance(v, dict):
        s = "dict " + _nested(v)
    elif isinstance(v, (list, tuple)):
        s = f"{type(v).__name__} of {len(v)}"
    else:
        s = type(v).__name__
    return s if len(s) <= limit else s[:limit] + f"... ({len(s)} chars)"


class UnreadableError(SystemExit):
    """A file ``torch.load`` cannot read (a SystemExit: the command line prints the message and exits 1)."""


def load_ckpt(path: str):
    """``torch.load`` of ``path`` on the CPU, memory-mapped where the file allows it (an old pickle without torch's zip
    container cannot be mapped); UnreadableError saying so when torch cannot read it at all."""
    import torch

    try:
        return torch.load(path, map_location="cpu", weights_only=False, mmap=True)
    except Exception:  # noqa: BLE001  (then the unmapped load, whose error is the one to show)
        try:
            return torch.load(path, map_location="cpu", weights_only=False)
        except Exception as e:  # noqa: BLE001
            raise UnreadableError(f"migrate_switch: {path} cannot be read by torch.load (not a torch checkpoint?): "
                                  f"{type(e).__name__}: {str(e).splitlines()[0] if str(e) else ''}") from None


def inspect_lines(path: str) -> list[str]:
    """``inspect``'s listing of one file (module docs)."""
    out = [f"file {path}", f"  sha256 {sha256(path)}, {Path(path).stat().st_size} bytes"]
    try:
        ck = load_ckpt(path)
    except UnreadableError as e:
        return out + ["  " + str(e)]
    try:
        fmt, unlisted, _ = recognise(ck, path)
        out.append(f"  format {fmt.name} ({fmt.family}-like; {fmt.written_by})")
        if unlisted:
            out.append(f"  keys this recorder's table does not name for {fmt.name} (listed, not refused): {unlisted}")
    except FormatError as e:
        out.append("  format NOT RECOGNISED: " + str(e).splitlines()[0])
    if not isinstance(ck, dict):
        return out
    out.append(f"  top-level keys ({len(ck)}):")
    for k in sorted(ck, key=str):
        v = ck[k]
        if _is_state_dict(v):
            n = sum(int(t.numel()) for t in v.values())
            out.append(f"    {k}: state dict, {len(v)} tensors, {n:,} values")
        elif _is_opt_state(v):
            st, pg = v["state"], v["param_groups"]
            n = sum(len(g.get("params", ())) for g in pg)
            hyper = {h: pg[0].get(h) for h in ("lr", "betas", "eps", "weight_decay") if pg and h in pg[0]}
            out.append(f"    {k}: optimizer state, {len(st)} parameter states, {len(pg)} groups over {n} parameters, {hyper}")
        elif k in ("args", "init_args") and isinstance(v, dict):  # (the architecture: in full)
            out.append(f"    {k}: {json.dumps(v, sort_keys=True, default=str)}")
        elif k == "schema_raw" and isinstance(v, dict):
            out.append(f"    {k}: schema {v.get('schema_version')}, hash {v.get('schema_hash')}, static {v.get('static_digest')}")
        else:
            out.append(f"    {k}: {_short(v)}")
    for k in sorted(ck, key=str):
        if _is_state_dict(ck[k]):
            out.append(f"  tensors of {k}:")
            out.extend(f"    {n} {list(t.shape)} {str(t.dtype).replace('torch.', '')}" for n, t in ck[k].items())
    return out


# ---- record --------------------------------------------------------------------------------------------------------
def sha256(path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def save_npz(path, arrays: dict[str, np.ndarray]) -> None:
    """``np.savez_compressed``'s format with fixed zip entry times and order, so equal arrays give equal bytes (numpy's
    own writer stamps each entry with the current time)."""
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for name in sorted(arrays):
            buf = io.BytesIO()
            np.lib.format.write_array(buf, np.asanyarray(arrays[name]), allow_pickle=False)
            zf.writestr(zipfile.ZipInfo(name + ".npy", date_time=(1980, 1, 1, 0, 0, 0)), buf.getvalue(),
                        compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)


def load_rows(rows: Path, need: list[str]) -> tuple[dict[str, np.ndarray], dict]:
    """The rows file's arrays (``obs.<table>``, and ``kind``, ``source``, ``step`` when present) and its ``meta``;
    SystemExit naming the tables it lacks of ``need``."""
    with np.load(rows, allow_pickle=False) as z:
        arrays = {k: z[k] for k in z.files if k.startswith("obs.") or k in ("kind", "source", "step")}
        meta = json.loads(str(z["meta"])) if "meta" in z.files else {}
    missing = [t for t in need if "obs." + t not in arrays]
    if missing:
        have = sorted(k[4:] for k in arrays if k.startswith("obs."))
        raise SystemExit(f"migrate_switch record: {rows} has no tables {missing}, which this network reads (it has {have}; "
                         "the rows are an export's parity.npz: obs.<table> arrays)")
    return arrays, meta


def rows_pre_switch(env_schema) -> bool:
    """Whether a rows file's ``meta.env_schema`` is `PRE_SWITCH`'s: an export's parity.npz writes ``version`` and ``hash``
    (export_numpy.py:650, :957), the fixture's rows.npz the whole pair; a static digest, when written, must match too."""
    if not isinstance(env_schema, dict):
        return False
    return (list(env_schema.get("version") or []) == PRE_SWITCH["version"]
            and env_schema.get("schema_hash", env_schema.get("hash")) == PRE_SWITCH["schema_hash"]
            and env_schema.get("static_digest", PRE_SWITCH["static_digest"]) == PRE_SWITCH["static_digest"])


def _schema_pair(schema) -> dict:
    return {"version": list(schema.version), "schema_hash": schema.schema_hash, "static_digest": schema.static_digest}


def switch_card_rows(obs: dict[str, np.ndarray], schema) -> dict[str, np.ndarray]:
    """For each card of `SWITCH_CARDS`, whether each row's observation holds it anywhere: in any column the schema
    declares a card id (``cards.card_id``: every pile, the deck and the offers; ``powers.card_id``; ``act_deck.card_id``;
    an id is stored as its index + 1). ``obs``: ``{table: rows}``, rows first; a table it lacks is not read."""
    import sts_env

    names = sts_env.vocab_names()["card"]
    cols = [(t, c.offset) for t in schema.obs_tables if t in obs for c in schema[t].columns
            if c.kind == "id" and c.vocab == "card"]
    n = len(next(iter(obs.values()))) if obs else 0
    held = {}
    for card in SWITCH_CARDS:
        cid, hit = names.index(card) + 1, np.zeros(n, dtype=bool)
        for t, o in cols:
            hit |= (obs[t][..., o] == cid).reshape(n, -1).any(axis=1)
        held[card] = hit
    return held


def _policy(path: str):
    """A policy-like file's agent as `eval.load_checkpoint` builds it (on its own schema), its tables and schema."""
    import torch
    import sts_env

    from . import eval as evaluation

    agent, tables, _cfg, ckpt = evaluation.load_checkpoint(path, torch.device("cpu"))
    return agent, tables, sts_env.Schema(ckpt["schema_raw"]), None


def _w_like(path: str, schema_from: str | None):
    """A W-like file's assembled agent (`wnet.load_wnet`: ``model``, ``whead`` in ``w``), its tables, the schema it is built
    on (``schema_from``'s, a policy-like file's ``schema_raw``; else the env's), the `wnet.WNet` and the file whose schema
    was used (None: the env's)."""
    import torch
    import sts_env

    from .wnet import load_wnet

    if schema_from:
        sf = load_ckpt(schema_from)
        if not isinstance(sf, dict) or "schema_raw" not in sf:
            raise SystemExit(f"migrate_switch record: --schema-from {schema_from} holds no schema_raw (a policy-like checkpoint)")
        schema, used = sts_env.Schema(sf["schema_raw"]), schema_from
    else:
        schema, used = sts_env.VecEnv(1, num_threads=1).schema(), None
    try:
        net = load_wnet(path, schema, torch.device("cpu"))
    except ValueError as e:
        raise SystemExit(f"migrate_switch record: {e}") from None
    return net.agent, [t for t in net.tables if t != "mask"], schema, net, used


# What a recorded output depends on beyond the network and the rows (the review of 2026-11-23, findings 1 and 2): PyTorch's
# CPU kernel level (`torch.backends.cpu.get_cpu_capability()`: layer_norm, softmax, sigmoid and the attention kernel give
# other last bits under AVX2 and under DEFAULT) and the thread count (8 threads against 1 move logits and values in the
# last bits on most rows). Two references agree bit for bit only when both are the same (`IDENTITY`); otherwise within
# `REF_BOUND` for the fixture's small networks (`match`'s layers). Measured on port1 (EPYC 7K62, AVX2): at most 9.4e-7
# (the recheck: DEFAULT against AVX2 at the kept size, d 256, 8 layers; a factor of 2 below the bound), 7.9e-7 (logits
# against logits_batched, the kept size), 7.2e-7 (1 thread against 8, the kept size), 4.8e-7 (AVX2 against DEFAULT, the
# fixture's networks). A trained network's outputs and noise are larger: a real network takes T2's tolerances.
# The CPU model is part of the identity (measured on xxxxxx, 2026-11-23, by the Mac session): the fixture's references,
# recorded on port1's EPYC 7K62 (Zen 2) at AVX2, are not bit-equal on xxxxxx's EPYC 9554 (Zen 4) under
# `ATEN_CPU_CAPABILITY=avx2`, one thread (12 of the recording tests, differences up to 3.6e-7): one kernel level does not
# pin the last bits across CPU generations (the BLAS and oneDNN paths choose by the CPU too).
REF_BOUND = 2e-6
IDENTITY = ("cpu", "capability", "threads")
FLOAT_OUTPUTS = ("logits", "logits_batched", "value", "value_v", "value_w", "value_wnet")


def machine() -> dict:
    """What the outputs' last bits depend on besides the network and the rows (`REF_BOUND`'s comment): the thread count,
    the CPU kernel level, the CPU's model line, numpy's version, torch's parallel settings and MKL's two switches that
    choose its code paths (``mkl_env``: ``MKL_ENABLE_INSTRUCTIONS``, ``MKL_CBWR``; the review of W0, F6)."""
    import os
    import platform

    import torch

    model = None
    try:
        with open("/proc/cpuinfo") as f:
            model = next((line.split(":", 1)[1].strip() for line in f if line.startswith("model name")), None)
    except OSError:
        pass
    return {"threads": torch.get_num_threads(), "capability": torch.backends.cpu.get_cpu_capability(),
            "cpu": model or platform.processor() or platform.machine(), "numpy": np.__version__,
            "parallel_info": torch.__config__.parallel_info(),
            "mkl_env": {k: os.environ.get(k) for k in ("MKL_ENABLE_INSTRUCTIONS", "MKL_CBWR")}}


def match(got: dict, got_meta: dict, want: dict, want_meta: dict, bound: float | dict | None = None) -> dict:
    """Two recordings of one network on one rows file (``REF.npz`` arrays and meta: ``want`` the reference): the largest
    absolute difference of each float output (``logits`` over the legal actions), whether every output is equal bit for
    bit, which of `IDENTITY` differ, and the ``verdict``. ValueError when ``tokens``, ``kind`` or the legal set
    (``logits > -1e8``) differ: not the same rows or not the same network.

    **The three layers** (the recheck of 2026-11-23, note 12):

    1. **The same identity** (CPU model, capability and thread count equal): ``exact``, and anything else is a failure:
       ``NOT EXACT at the same CPU, capability and thread count`` (another function; the text names torch's version
       when it differs from the reference's, the other cause a bit can have).
    2. **A mismatch on the fixture's small networks:** every difference at most ``bound``, default `REF_BOUND` (measured
       on networks of that size): ``within REF_BOUND (<what differs>)``, else ``BEYOND REF_BOUND``.
    3. **A mismatch on a real network:** the design's T2 tolerances (README section 3.2: ``logits`` over the legal
       actions 1e-4 with the deduplication on, the values ``value``, ``value_v``, ``value_w``, ``value_wnet`` 1e-5),
       passed by the caller as ``bound``, a dict by output name (an output it does not name: `REF_BOUND`); the verdict
       then says ``within the given bound`` / ``BEYOND the given bound``.

    Every difference must be within its bound, so a NaN anywhere fails. ``greedy`` is not compared here: under
    ``within`` the caller compares and reports it on its own (T2 asks for the greedy action equal on every row)."""
    legal = want["logits"] > -1e8
    if not np.array_equal(np.asarray(got["logits"]) > -1e8, legal):
        raise ValueError("migrate_switch match: the legal actions differ (logits > -1e8): not the same rows or not the same "
                         "network")
    for k in ("tokens", "kind"):
        if k in want and not np.array_equal(got[k], want[k]):
            raise ValueError(f"migrate_switch match: {k} differs: not the same rows or not the same network")
    named = bound is not None
    bounds = {k: REF_BOUND for k in FLOAT_OUTPUTS}
    if isinstance(bound, dict):
        bounds.update(bound)
    elif bound is not None:
        bounds = {k: float(bound) for k in FLOAT_OUTPUTS}
    diff, exact, inside = {}, True, True
    for k in FLOAT_OUTPUTS:
        if k not in want:
            continue
        a, b = np.asarray(got[k], dtype=np.float64), np.asarray(want[k], dtype=np.float64)
        exact &= bool(np.array_equal(got[k], want[k]))
        if k.startswith("logits"):
            a, b = a[legal], b[legal]
        diff[k] = float(np.abs(a - b).max()) if a.size else 0.0  # (NaN when either holds one: np.max propagates it)
        inside &= bool(diff[k] <= bounds[k])  # (False for a NaN)
    gm, wm = got_meta.get("machine") or {}, want_meta.get("machine") or {}
    differs = {k: [wm.get(k), gm.get(k)] for k in IDENTITY if wm.get(k) != gm.get(k)}
    label = "the given bound" if named else "REF_BOUND"
    if exact:
        verdict = "exact"
    elif not differs:
        other = [f"{n}: reference {x}, now {y}" for n, x, y in (("torch", want_meta.get("torch"), got_meta.get("torch")),)
                 if x != y]
        verdict = ("NOT EXACT at the same CPU, capability and thread count (another function"
                   + (", or what else differs: " + "; ".join(other) if other else "") + ")")
    elif inside:
        verdict = f"within {label} (" + "; ".join(f"{k} mismatch: reference {x}, now {y}" for k, (x, y) in differs.items()) + ")"
    else:
        verdict = f"BEYOND {label}"
    return {"verdict": verdict, "exact": exact, "max_abs_diff": diff, "identity_differs": differs,
            "bound": bounds if named else REF_BOUND}


def record(ckpt: str, rows: str, out: str | None = None, schema_from: str | None = None) -> tuple[dict, dict]:
    """``record`` (module docs): ``(arrays, meta)``, written to ``out`` when given. Refuses an env that is not the
    pre-switch pair (`PRE_SWITCH`): the reference is of before the switch."""
    import torch
    import sts_env

    from . import eval as evaluation
    from . import export_numpy
    from .source import source_info
    from .wnet import feeds_less

    env_schema = sts_env.VecEnv(1, num_threads=1).schema()
    if _schema_pair(env_schema) != PRE_SWITCH:
        raise SystemExit(f"migrate_switch record: the env is {_schema_pair(env_schema)}, not the pre-switch schema {PRE_SWITCH}: "
                         "the recorder runs at a commit of main before the switch")
    with np.load(rows, allow_pickle=False) as z:
        rows_schema = json.loads(str(z["meta"])).get("env_schema") if "meta" in z.files else None
    if not rows_pre_switch(rows_schema):
        raise SystemExit(f"migrate_switch record: {rows} was written by an env of schema {rows_schema} (its meta.env_schema), "
                         f"not the pre-switch schema {PRE_SWITCH}: the references are recorded on rows of before the switch "
                         "(an export's parity.npz of schema 1.26, or the fixture's rows.npz)")
    ck = load_ckpt(ckpt)
    fmt, unlisted, missing_keys = recognise(ck, ckpt, strict=False)
    keys = sorted(map(str, ck))
    ck_pair = {k: ck.get(k) for k in ("schema_hash", "static_digest")}
    if isinstance(ck.get("schema_raw"), dict):
        ck_pair["version"] = ck["schema_raw"].get("schema_version")
    model_keys = set(map(str, ck["model"])) if isinstance(ck.get("model"), dict) else set()
    del ck
    if fmt.family == "w":
        agent, tables, schema, net, used = _w_like(ckpt, schema_from)
    else:
        if schema_from:
            raise SystemExit("migrate_switch record: --schema-from is for a W-like file (a policy-like file holds its schema)")
        agent, tables, schema, net = _policy(ckpt)
        used = None
    # `eval.load_weights` lets the tensors named by `eval.LATE_KEYS` be missing, and a missing one keeps a fresh build's
    # unseeded values: a reference of such a file could not be reproduced (the review of W0, F5). The file must hold them.
    late = sorted(k for k in agent.state_dict() if k.endswith(evaluation.LATE_KEYS))
    lacking = [k for k in late if k not in model_keys]
    if lacking:
        raise SystemExit(f"migrate_switch record: {ckpt} lacks {lacking}, tensors of eval.LATE_KEYS {evaluation.LATE_KEYS} that "
                         "eval.load_weights lets be missing; they would take a fresh build's unseeded values, so the reference "
                         "could not be reproduced")
    agent.amp = False
    if hasattr(agent, "use_layout"):
        agent.use_layout("padded")
    agent.encoder.dedup = False
    agent.eval()
    names = list(dict.fromkeys(list(tables) + ["mask"]))
    src, rows_meta = load_rows(Path(rows), names)
    n = len(src["obs.mask"])
    items = [{"obs": {t: src["obs." + t][i] for t in names}} for i in range(n)]
    out_arr = export_numpy.reference(agent, names, items)
    extra = {}
    if net is not None:
        wv = np.zeros(n, dtype=np.float32)
        with torch.no_grad():
            for i, it in enumerate(items):
                wv[i] = float(net({k: torch.from_numpy(np.ascontiguousarray(it["obs"][k][None])) for k in net.tables})[0])
        out_arr["value_wnet"] = wv
        less = feeds_less(agent)
        # `export_numpy.w_fit_logits`' check: for an agent whose W tower takes nothing else, its own W is the fit's logit.
        gap = float(np.abs(wv.astype(np.float64) - out_arr["value_w"].astype(np.float64)).max()) if n else 0.0
        extra["wnet"] = {"agent_w_max_abs_diff": gap if not less else None, "feeds_less": less, "schema_from": used and Path(used).name,
                         "schema_from_sha256": used and sha256(used)}
        if not less and gap > 1e-4:
            raise SystemExit(f"migrate_switch record: {ckpt}'s assembled agent's W differs from load_wnet's logit by {gap:.3g}")
    col = schema.col("scalars", "decision_kind")
    out_arr["kind"] = src["kind"] if "kind" in src else src["obs.scalars"][:, col].astype(np.int64)
    for k in ("source", "step"):
        if k in src:
            out_arr[k] = src[k]
    out_arr["greedy"] = np.asarray([export_numpy.greedy_action(torch.from_numpy(r)) for r in out_arr["logits"]], dtype=np.int64)
    with_step = int((src["step"] >= 0).sum()) if "step" in src else 0
    held = switch_card_rows({k[4:]: v for k, v in src.items() if k.startswith("obs.")}, env_schema)
    meta = {
        "recorder": RECORDER,
        "checkpoint": {"file": Path(ckpt).name, "sha256": sha256(ckpt), "bytes": Path(ckpt).stat().st_size, "format": fmt.name,
                       "family": fmt.family, "keys": keys, "unlisted_keys": unlisted, "missing_keys": missing_keys,
                       "late_keys": late},
        "rows": {"file": Path(rows).name, "sha256": sha256(rows), "n": n, "with_step": with_step,
                 "env_schema": rows_meta.get("env_schema"), "switch_cards": {c: int(h.sum()) for c, h in held.items()},
                 "switch_cards_with_step": int((np.logical_or.reduce(list(held.values())) & (src["step"] >= 0)).sum())
                 if "step" in src else 0},
        "machine": machine(),
        "schema": {"checkpoint": ck_pair, "built_on": _schema_pair(schema), "env": _schema_pair(env_schema)},
        "source": source_info(),
        "torch": torch.__version__,
        "settings": {"device": "cpu", "dtype": "float32", "layout": "padded", "dedup": False, "batch": 64,
                     "logits": "masked (illegal -1e9), one observation at a time; logits_batched 64 at a time",
                     "greedy": f"the bridge's rule: the lowest legal index within {export_numpy.TIE} of the largest logit"},
        "outputs": sorted(k for k in out_arr if k not in ("kind", "source", "step")),
        "stacks": getattr(agent, "stacks", "one"),
        **extra,
    }
    out_arr["meta"] = np.asarray(json.dumps(meta, sort_keys=True))
    if out:
        save_npz(out, out_arr)
    return out_arr, meta


# ---- the fixture (README 3.2, T1) ----------------------------------------------------------------------------------
# The kept networks' switches (README 3.2: meta, history, acts, final, paths, wing, gold, route on; draw and s off; wing
# follows the schema) and pi3's shape (a W_pi per group, two stacks, a W tower), small.
POLICY_ARGS = {"model": "transformer", "d_model": 8, "layers": 2, "heads": 2, "pad_multiple": 8, "amp": 0, "buckets": 1,
               "enc": "meta=1,history=1,acts=1,final=1,paths=1,gold=1,route=1", "value_heads": "kind", "policy_heads": "kind3",
               "stacks": "shared", "w_tower": 2, "w_tower_detach": 1, "lr": 1e-4}
ENV_CONFIG = {"stall_turns": 20, "illegal": "flag",
              "sts": {"episode": "run", "neow_fraction": 1.0, "final_act": True, "gold_escrow": True}}
# The optimizers' parameter sets, as the fits choose them (copied: importing the fits pulls in their dependencies).
PI_FROZEN = ("v.", "w.", "w_tower.", "v_tower.", "a_head.", "wi.")  # pi/fit.py:84 (pi3c.py's the same)
W_NEVER = ("w_pi.", "v.", "w.", "v_tower.", "a_head.", "wi.")  # wfit.py:107
W_TRAINED = ("w_tower.", "featurizer.", "encoder.", "trunk.", "trunk_m.")  # wfit.py:108
ENV_TESTS_DATA = Path(__file__).resolve().parents[1] / "sts_env" / "tests" / "data"
FILES = {"ppo": "ppo.pt", "distill-fresh": "distill_fresh.pt", "distill-refit": "distill_refit.pt", "pi-fit/1": "pi_fit.pt",
         "pi3c-kit": "pi3c_kit.pt", "wfit/1": "wfit.pt", "wfit2-kit": "wfit2_kit.pt", "vpfit-kit": "vpfit_kit.pt"}
# The rows kept of each episode: every 6th decision, the first of each decision kind, and every decision whose observation
# holds a card of `SWITCH_CARDS`.
ROW_EVERY = 6
# The fourth episode's config (`_cards_episode`): a run started at an Act-1 first-floor fight of the uniform sampler (a row
# start: ``deck_extra`` applies to it, not to a Neow start; such a start holds no keys, so ``final_act`` is off) with the
# two cards after the starter deck (in this order: the order is part of the episode), at A0.
CARDS_CONFIG = {"stall_turns": 20, "illegal": "raise", "sts": {"episode": "run", "neow_fraction": 0.0, "final_act": False,
                                                               "gold_escrow": True, "deck_extra": ["Ghostly", "Panacea"]}}


def _episodes() -> list[dict]:
    """The four recorded Ironclad episodes: two won A20 runs through the Heart (``python/sts_env/tests/data``), one of
    random legal play at A0 from Neow, and one of random legal play with the switch's two cards in the deck
    (`_cards_episode`; the last two with their seed and actions recorded here)."""
    heart = json.loads((ENV_TESTS_DATA / "heart_kill_a20.json").read_text())
    portal = json.loads((ENV_TESTS_DATA / "portal_declined_a20.json").read_text())
    eps = [
        {"name": "heart_kill_a20", "file": "python/sts_env/tests/data/heart_kill_a20.json", "seed": int(heart["seed"]),
         "config": {**heart["config"], "sts": {**heart["config"]["sts"], "run_ends_at_kill": False}},
         "actions": [int(a) for a in heart["actions"]]},
        # The agent's own leave click at the portal (action 414) is the env's own since 2026-11-11 (the file's _about).
        {"name": "portal_declined_a20", "file": "python/sts_env/tests/data/portal_declined_a20.json",
         "seed": int(portal["seed"]), "config": portal["config"],
         "actions": [int(a) for i, a in enumerate(portal["actions"]) if i != portal["portal_t"]]},
    ]
    eps.append(_random_episode())
    eps.append(_cards_episode())
    return eps


def _cards_episode() -> dict:
    """Panacea and Apparition (`SWITCH_CARDS`) where an Ironclad's real rows almost never show them: uniformly random legal
    play under `CARDS_CONFIG` from a fight with both cards in the deck, on through the run until the death (46 decisions
    at this seed: both cards in hand, in the draw, discard and exhaust piles, Apparition played (Intangible), and the deck
    holding both at the rewards, the map, an event and a shop)."""
    return _random_episode(seed=7_000_000_047, name="cards_a0", cfg=CARDS_CONFIG)


def _random_episode(seed: int = 7_000_000_017, n: int = 400, name: str = "random_a0", cfg: dict | None = None) -> dict:
    """One episode of uniformly random legal play (the generator seeded by ``seed``), at most ``n`` decisions: by default
    at A0 from Neow (Act 1's events, map, rewards and fights); under ``cfg`` when given."""
    import sts_env
    from sts_env import rollout

    cfg = cfg or {"stall_turns": 20, "illegal": "raise", "sts": {"episode": "run", "neow_fraction": 1.0, "neow_ascension": [0, 0],
                                                                 "final_act": True, "gold_escrow": True}}
    env = sts_env.VecEnv(1, 1, seed=0, config=cfg)
    env.set_seed_queue(0, np.asarray([seed], dtype=np.uint64))
    ring = env.alloc_ring(2)
    env.reset(0)
    rng = np.random.default_rng(seed)
    acts = []
    for step in range(n):
        si, so = step % 2, (step + 1) % 2
        a = int(rng.choice(np.flatnonzero(ring["mask"][si][0])))
        acts.append(a)
        env.step(np.asarray([a], dtype=np.int32), so)
        if rollout.done(ring)[so][0]:
            break
    return {"name": name, "file": None, "seed": seed, "config": cfg, "actions": acts}


def _rows(episodes: list[dict]) -> tuple[dict[str, np.ndarray], dict]:
    """The fixture's rows in an export's ``parity.npz`` layout (``obs.<table>`` of every table the env writes, ``kind``,
    ``source``: the episode's index in ``meta.sources``, ``step``: the decision's index in it), replayed from each
    episode's seed and actions; ``meta.sources`` holds those (the rows replay in a later env)."""
    import sts_env

    schema = sts_env.VecEnv(1, num_threads=1).schema()
    tables = list(schema.obs_tables)
    col = schema.col("scalars", "decision_kind")
    kinds = schema.enums["decision_kind"]
    parts, sources = [], []
    for e, ep in enumerate(episodes):
        acts = np.asarray(ep["actions"], dtype=np.int32)
        out = schema.alloc_rows(len(acts), tables)
        res = sts_env.replay_games(ep["config"], np.asarray([ep["seed"]], dtype=np.uint64), acts,
                                   np.asarray([0, len(acts)], dtype=np.int64), None, out, num_threads=1)
        if int(res["status"][0]) != 0:
            raise RuntimeError(f"migrate_switch fixture: the episode {ep['name']} did not replay: {res}")
        k = out["scalars"][:, col].astype(np.int64)
        first = {int(np.flatnonzero(k == v)[0]) for v in np.unique(k)}
        cards = set(np.flatnonzero(np.logical_or.reduce(list(switch_card_rows(out, schema).values()))).tolist())
        keep = sorted({i for i in range(len(acts)) if i % ROW_EVERY == 0} | first | cards)
        parts.append((out, keep, e, k))
        sources.append({**ep, "decisions": len(acts), "rows": len(keep)})
    arrays = {f"obs.{t}": np.concatenate([o[t][keep] for o, keep, _, _ in parts]) for t in tables}
    arrays["kind"] = np.concatenate([k[keep] for _, keep, _, k in parts])
    arrays["source"] = np.concatenate([np.full(len(keep), e, dtype=np.int64) for _, keep, e, _ in parts])
    arrays["step"] = np.concatenate([np.asarray(keep, dtype=np.int64) for _, keep, _, _ in parts])
    meta = {"n": int(len(arrays["kind"])), "sources": sources, "env_schema": _schema_pair(schema),
            "kinds": {kinds[v]: int((arrays["kind"] == v).sum()) for v in sorted(set(arrays["kind"].tolist()))},
            "picked": f"every {ROW_EVERY}th decision of each episode, the first of each decision kind, and every decision "
                      f"whose observation holds {' or '.join(SWITCH_CARDS)}",
            "switch_cards": {c: int(h.sum()) for c, h in
                             switch_card_rows({t: arrays[f"obs.{t}"] for t in tables}, schema).items()}}
    arrays["meta"] = np.asarray(json.dumps(meta, sort_keys=True))
    return arrays, meta


def _networks(schema) -> tuple[dict, dict, dict, list[str]]:
    """The fixture's two networks: the policy's state dict (every parameter moved off its initialisation, the zero-
    initialised ``Delta_card``, mixers' last layers and relation biases included, so the outputs read them), the W pair's
    ``model`` (the policy's, moved again: a fit fine-tunes the trunk) and ``whead`` (the agent's ``w`` moved), and the
    agent's parameter names in order (the optimizers' order)."""
    import torch

    from .models import build_agent

    torch.manual_seed(0)
    agent, _ = build_agent(POLICY_ARGS, schema)
    torch.manual_seed(1)
    with torch.no_grad():
        for p in agent.parameters():
            p.add_(torch.randn_like(p) * 0.1)
    policy = {k: v.detach().clone() for k, v in agent.state_dict().items()}
    torch.manual_seed(2)
    wmodel = {k: (v + 0.05 * torch.randn_like(v)) if v.is_floating_point() else v.clone() for k, v in policy.items()}
    whead = {k[2:]: v + 0.3 * torch.randn_like(v) for k, v in policy.items() if k.startswith("w.")}
    return policy, wmodel, whead, [n for n, _ in agent.named_parameters()]


def _adam_state(tensors: list, adamw: bool, lr: float) -> dict:
    """A real optimizer's ``state_dict`` after one step over copies of ``tensors``, the gradients a fixed function of the
    values (no random numbers: the same state from the same tensors on any machine)."""
    import torch

    params = [torch.nn.Parameter(t.detach().clone().float()) for t in tensors]
    opt = (torch.optim.AdamW if adamw else torch.optim.Adam)(params, lr=lr, eps=1e-5, **({"weight_decay": 0.0} if adamw else {}))
    for p in params:
        p.grad = torch.cos(p.detach() * 1.7 + 0.3)
    opt.step()
    return copy.deepcopy(opt.state_dict())


def _save_pt(obj: dict, path: Path) -> str:
    import torch

    torch.save(obj, path)
    return sha256(path)


def materialize(fixture_dir, out_dir) -> dict[str, Path]:
    """The fixture's eight checkpoint files (one per format of `FORMATS`, named by `FILES`) in ``out_dir``, as each save
    site writes them (module docs; README 3.1), from ``networks.npz`` and ``fixture.json``: ``{format: path}``. The same
    bytes on every call under one torch version (``fixture.json``'s ``files`` holds their sha256 and key lists, and it
    names torch's version: under another version torch.save's bytes may differ, and the tensors and keys are what a test
    checks then; a sha256 mismatch is never raised here). The five policy formats hold the one policy, the
    three W formats the one W pair; the run records are small placeholders of each record's own shape."""
    import torch

    fixture_dir, out_dir = Path(fixture_dir), Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    spec = json.loads((fixture_dir / "fixture.json").read_text())
    with np.load(fixture_dir / "networks.npz", allow_pickle=False) as z:
        nets = {k: torch.from_numpy(z[k].copy()) for k in z.files}
    sd = lambda prefix: {k[len(prefix):]: v for k, v in nets.items() if k.startswith(prefix)}  # noqa: E731
    policy, wmodel, whead = sd("policy/"), sd("wmodel/"), sd("whead/")
    for name, d, order in (("policy", policy, spec["state_dict_order"]), ("wmodel", wmodel, spec["state_dict_order"]),
                           ("whead", whead, spec["whead_order"])):
        if sorted(d) != sorted(order):
            raise RuntimeError(f"migrate_switch materialize: networks.npz's {name} does not hold fixture.json's tensors")
    policy = {k: policy[k] for k in spec["state_dict_order"]}
    wmodel = {k: wmodel[k] for k in spec["state_dict_order"]}
    whead = {k: whead[k] for k in spec["whead_order"]}
    args, schema_raw, cfg = spec["policy_args"], spec["schema_raw"], spec["env_config"]
    pair = {"schema_hash": spec["env_schema"]["schema_hash"], "schema_raw": schema_raw,
            "static_digest": spec["env_schema"]["static_digest"]}
    src = {"commit": "0" * 40, "dirty": False, "from": "git", "fixture": "migrate_switch fixture"}
    pnames = spec["parameter_order"]
    paths, shas = {}, {}

    def put(fmt: str, obj: dict) -> None:
        paths[fmt] = out_dir / FILES[fmt]
        shas[fmt] = _save_pt(obj, paths[fmt])

    # ppo.py:6448-6467 (a stage checkpoint).
    put("ppo", {"model": policy, "args": args, **pair, "env_config": cfg, "eval_env_config": cfg, "git_hash": src["commit"],
                "source": src, "global_step": 4096})
    # distill_train.py:4474-4477 (a fresh distillation).
    put("distill-fresh", {"model": policy, "args": {**args, "amp": 0}, **pair, "env_config": cfg, "eval_env_config": cfg,
                          "git_hash": src["commit"], "source": src, "global_step": 3 * 512, "distill_step": 3})
    # distill_train.py:4470-4472 (a refit of the ppo file: its keys carried, :3490-3491).
    ppo = torch.load(paths["ppo"], map_location="cpu", weights_only=False)
    carry = {k: v for k, v in ppo.items() if k not in ("model", "optimizer", "args", "schema_raw", "schema_hash", "static_digest",
                                                       "git_hash", "source")}
    put("distill-refit", {**carry, "model": policy, "args": {**args, "refit_of": {"path": "/runs/fixture/ppo.pt", "sha256":
                          shas["ppo"], "global_step": 4096}}, **pair, "git_hash": src["commit"], "source": src,
                          "distill_step": 5, "refit_env_config": cfg})
    # pi/fit.py:579-587 (a ckpt_<step>.pt of a fit started from the refit: its keys carried, :389; pi3c_opt kept).
    refit = torch.load(paths["distill-refit"], map_location="cpu", weights_only=False)
    trained = [policy[n] for n in pnames if not n.startswith(PI_FROZEN)]
    pi_opt = _adam_state(trained, adamw=False, lr=args["lr"])
    carry = {k: v for k, v in refit.items() if k not in ("model", "pi3c", "pi3c_opt")}
    put("pi-fit/1", {**carry, "model": policy, "pi3c": {"step": 2, "init_sha256": shas["distill-refit"], "args": {"lr": 1e-5},
                     "run": "fixture", "rows": "/rows/fixture", "eval": {"gain_dec": 0.0}, "harness": "sts_train.pi.fit",
                     "format": "pi-fit/1", "source": src, "prev": None}, "pi3c_opt": pi_opt})
    # pi3c.py:1074-1081, archived (a ckpt_<step>.pt of the kit's fit started from the ppo file).
    carry = {k: v for k, v in ppo.items() if k not in ("model", "pi3c", "pi3c_opt")}
    put("pi3c-kit", {**carry, "model": policy, "pi3c": {"step": 2, "init_sha256": shas["ppo"], "args": {"lr": 1e-5},
                     "run": "fixture", "rows": "/rows/fixture", "eval": {"gain_dec": 0.0}, "harness": "pi3c"},
                     "pi3c_opt": pi_opt})
    # The W fits: AdamW over the trained parameters of the agent (wfit.py:455-475) and the head copy's.
    wtrained = [wmodel[n] for n in pnames if n.startswith(W_TRAINED) and not n.startswith(W_NEVER)] + list(whead.values())
    w_opt = _adam_state(wtrained, adamw=True, lr=args["lr"])
    calib = {"a": 1.25, "b": -0.125, "fit_rows": 64, "from": "fixture"}
    fit_args = {"name": "wfit_fixture", "init_ckpt": "/runs/fixture/ppo.pt", "lr": 1e-4}
    # wfit.py:744-750 (a final.pt).
    put("wfit/1", {"format": "wfit/1", "model": wmodel, "whead": whead, "args": fit_args, "init_args": args, "step": 3,
                   "target_steps": 3, "held_parts": ["part_0"], "pool_root_real": "/pool/fixture", "held_bce": 0.5,
                   "calibration": calib, "opt": w_opt, "source": src})
    # wfit2.py:735-737 and vpfit.py:933-935, archived (a final.pt: with_opt).
    put("wfit2-kit", {"model": wmodel, "whead": whead, "args": fit_args, "init_args": args, "step": 3, "held_bce": 0.5,
                      "calibration": calib, "opt": w_opt})
    put("vpfit-kit", {"model": wmodel, "whead": whead, "args": {**fit_args, "head": "tied:MAP"}, "init_args": args, "step": 3,
                      "held_bce": 0.5, "calibration": calib, "opt": w_opt, "harness": "vpfit"})
    return paths


def fixture(out: str, refs: bool = True) -> dict:
    """``fixture`` (module docs): writes ``networks.npz``, ``fixture.json``, ``rows.npz`` and ``ref/<file>.npz`` into
    ``out``; returns ``fixture.json``'s content. Refuses an env that is not schema 1.26's pair (`PRE_SWITCH`). ``refs``
    False: the references are not recorded (``ref/`` is left empty; a test's cheaper rebuild)."""
    import tempfile

    import sts_env

    schema = sts_env.VecEnv(1, num_threads=1).schema()
    pair = _schema_pair(schema)
    if pair != PRE_SWITCH:
        raise SystemExit(f"migrate_switch fixture: the env is {pair}, not the pre-switch schema {PRE_SWITCH}: the fixture is the "
                         "reference of before the switch and is built at a pre-switch commit only")
    out_dir = Path(out)
    (out_dir / "ref").mkdir(parents=True, exist_ok=True)
    policy, wmodel, whead, pnames = _networks(schema)
    nets = {**{f"policy/{k}": v for k, v in policy.items()}, **{f"wmodel/{k}": v for k, v in wmodel.items()},
            **{f"whead/{k}": v for k, v in whead.items()}}
    save_npz(out_dir / "networks.npz", {k: v.numpy() for k, v in nets.items()})
    rows, rows_meta = _rows(_episodes())
    save_npz(out_dir / "rows.npz", rows)
    spec = {
        "about": "The switch's T1 fixture (python/sts_train/migrate_switch.py, `fixture`; README 3.2): built at a pre-switch "
                 "commit; `materialize` writes the eight checkpoint files from networks.npz and this file.",
        "env_schema": pair, "schema_raw": schema.raw, "policy_args": POLICY_ARGS, "env_config": ENV_CONFIG,
        "state_dict_order": list(policy), "whead_order": list(whead), "parameter_order": pnames,
        "rows": {"file": "rows.npz", "n": rows_meta["n"], "kinds": rows_meta["kinds"], "switch_cards": rows_meta["switch_cards"],
                 "sources": [{k: s[k] for k in ("name", "file", "seed", "decisions", "rows")} for s in rows_meta["sources"]]},
    }
    (out_dir / "fixture.json").write_text(json.dumps(spec, indent=1, sort_keys=True) + "\n")
    with tempfile.TemporaryDirectory() as tmp:
        paths = materialize(out_dir, tmp)
        import torch

        spec["torch"] = torch.__version__
        spec["capability"] = torch.backends.cpu.get_cpu_capability()
        spec["files"] = {f: {"file": FILES[f], "sha256": sha256(paths[f]),
                             "keys": sorted(torch.load(paths[f], map_location="cpu", weights_only=False))} for f in FILES}
        (out_dir / "fixture.json").write_text(json.dumps(spec, indent=1, sort_keys=True) + "\n")
        for f, p in paths.items() if refs else ():
            record(str(p), str(out_dir / "rows.npz"), str(out_dir / "ref" / (Path(FILES[f]).stem + ".npz")))
            print(f"migrate_switch fixture: recorded {f} ({p.name})", flush=True)
    return spec


# ---- the migration (W4; README 3.1) --------------------------------------------------------------------------------
# What follows runs at the switch's commit and after it (schema 2.0, encoder draft 16): `migrate`, `widen`, the replay
# check, the id-range assert, `compare`, and the recogniser of a pre-switch checkpoint that the guards call.
MIGRATION = "migrate_switch.migrate/1"  # ``migrated_from.script``: this script's version
# The fixed seed of every initial value a migration writes: the new build is made under it, and ORB's row of ``E_type``,
# ``E_orb``, ``E_stance``, ORB's mixer and the appended ids' identity rows are that build's draw.
REDRAW_SEED = 20261123
REFUSAL = ("a pre-switch checkpoint (schema 1.26, encoder draft 15): migrate it with "
           "`python -m sts_train.migrate_switch migrate IN OUT`")

# Draft 15's lists, written out: the running code no longer has them. (tests/switch_draft15_names.py is the record,
# printed from `origin/main` c96b64ab; tests/test_migrate_switch.py holds these to it.)
# The token types as `inventory.token_types` gave them: the nine combat types, OPTION and MAPNODE under ``meta``, ROOM
# under ``paths``, S under ``s``. A type's row of the old ``E_type`` is its index in its configuration's list.
OLD_COMBAT_TYPES = ("GLOBAL", "VALUE", "PLAYER", "MONSTER", "CARD", "POWER", "RELIC", "POTION", "ACTION")
OLD_META_TYPES = ("OPTION", "MAPNODE")
OLD_PATHS_TYPES = ("ROOM",)
OLD_S_TYPES = ("S",)
# The typed effects' keys and flags in the order of the old card buffers' columns (``featurizer.eff_src`` and
# ``eff_const``: 15 columns; ``eff_flag``: 5). No checkpoint stores the names.
OLD_EFFECT_KEYS = ("dmg", "hits", "block", "vuln", "weak", "str", "enemy_str", "draw", "energy", "hp_loss", "heal", "exh",
                   "status", "gen", "magic")
OLD_EFFECT_FLAGS = ("exh_all", "random_tgt", "cond", "scales", "temp")
# The ids of before the port: an id column holds id + 1, so the pre-port rows of an identity table are 1 to these
# numbers and the appended ids' rows follow, up to the vocabulary's size (schema.rs's DIGEST_FROZEN_* of before).
PRE_PORT_IDS = {"card": 133, "relic": 151, "potion": 33, "power": 78}
# The identity tables (``encoder.tables.cat.<name>``) and the vocabulary whose ids index them. Their appended ids' rows
# are redrawn; ``Delta_card``'s (the upgrade's summand, zero at its initialisation) are zero.
IDENTITY_TABLES = {"E_card": "card", "E_card_up": "card", "Delta_card": "card", "E_relic": "relic", "E_potion": "potion",
                   "E_power": "power"}
# What the switch adds to the state dict, by name, and where each starts (README 3.1's table). Anything else the new
# build has and the checkpoint lacks is refused.
NEW_ZERO_TABLES = ("E_char", "E_lasttype")  # an Ironclad state indexes them: zero, so its sums are those of before
NEW_INITIAL_TABLES = ("E_orb", "E_stance")  # never reached from an Ironclad state: the new build's initial values
NEW_NUMBER_KEYS = ("global.mantra_gained", "global.frost_channeled", "global.lightning_channeled", "player.orb_slots",
                   "orb.slot", "orb.passive", "orb.evoke")  # zero (the drafts' rule for a new key)
NEW_EFFECT_KEYS = ("channel", "poison", "discard", "focus", "dex", "energy_next", "draw_next", "evoke", "mantra", "scry",
                   "artifact", "intangible")  # zero (Panacea and Apparition read one each)
NEW_EFFECT_FLAGS = ("orb_lightning", "orb_frost", "orb_dark", "orb_plasma", "wrath", "calm", "exit_stance", "discard_all",
                    "end_turn", "shiv")  # zero
NEW_MIXER = "encoder.mixer.ORB."  # the new type's mixer: the new build's initial values
E_TYPE = "encoder.tables.cat.E_type"
# The featurizer's persistent buffers. The card table's are rebuilt (the new build's) after the assert by name;
# the action layout's and the encounter table's are asserted equal to the new build's and copied.
CARD_BUFFERS = ("featurizer.ctype", "featurizer.ctarget", "featurizer.eff_src", "featurizer.eff_const", "featurizer.eff_flag")
EQUAL_BUFFERS = ("featurizer.lay_verb", "featurizer.lay_src", "featurizer.lay_tgt", "featurizer.enc_monster",
                 "featurizer.enc_count")

# The rule per top-level key (README 3.1): every key falls in exactly one line.
OPTIMIZER_KEYS = ("opt", "pi3c_opt", "optimizer")  # dropped in every format (the Mac session's note 026)
SCHEMA_KEYS = ("schema_hash", "schema_raw", "static_digest")  # rewritten to the new env's
ARGUMENT_KEYS = ("args", "init_args", "env_config", "eval_env_config", "refit_env_config")  # carried verbatim
RECORD_KEYS = ("format", "step", "global_step", "distill_step", "target_steps", "held_parts", "pool_root_real", "held_bce",
               "calibration", "source", "git_hash", "harness", "pi3c", "grown_from", "w_fit", "vtrunk", "vcontrast",
               "elite_bonus", "hallway_potion_tax", "key_bonus", "boss_bonus", "ema_updates")  # carried verbatim
SHA_TABLE = "migrate_switch.sha256.txt"  # beside the outputs: a line ``old sha256 -> new sha256`` per migration

# On another identity (the CPU model, its capability, the thread count or torch's version: not the reference's) `compare`
# does not judge by a tolerance (the training session's review of W0, finding F1, note 035): on one CPU, AVX2 against the
# native level moved pi3c10's logits by 2.8e-5, `value` 3.0e-5, `value_w` 3.6e-5 and W's `value_wnet` 1.2e-5 with no
# migration at all, beyond README 3.2's T2 values of 1e-5, while a realistic migration bug (a table left at its initial
# values instead of zero) moves the outputs by 1e-2 to 1e-1. So it says that the reference must be recorded again at its
# pinned pre-switch commit on this machine, and exits with `RERECORD_EXIT`. Where a tolerance remains, it is this one, for
# logits and values alike: the deduplicated REPORT (`DEDUP_REPORT_BOUND`) and a ``--tolerance`` given on purpose.
TOLERANCE = 1e-4
RERECORD_EXIT = 3  # `compare`'s exit code for "another identity: record the reference again here" (1 is FAIL)
# The pass with the deduplication on is a report, not a verdict (the review of W4, finding 1; W4-Q1's options (b) and (c)):
# its sums run in another order (the distinct bags ordered by a hash of their row indices, and draft 16's row space is
# another), README 3.2 measured 1.7e-5 of that noise on trained logits at the kept size, and a W logit is about 5 in size.
# Its largest difference per head is printed against this bound, on every head, as ``within`` / ``beyond``.
DEDUP_REPORT_BOUND = TOLERANCE
# The widening (README 3.2): the 1.26 layout's ``scalars`` width and ``schema_version``, and the six columns 2.0 added.
OLD_SCALARS, OLD_VERSION = 64, 1 * 256 + 26
NEW_SCALARS = ("character", "stance", "last_card_type", "mantra_gained", "frost_channeled", "lightning_channeled")
DERIVED_TABLES = ("counts", "hashes")
# The replay check's three exclusions (README 3.2), stated: the one new column that is not constant in an Ironclad fight,
# and the two derived tables.
REPLAY_EXCLUDED = ("scalars.last_card_type", "counts", "hashes")
# Columns a later schema added to a table the check compares, which the widening (a 2.0 layout's values) leaves at 0 and
# the replay writes: schema 2.1's four incoming-damage scalars (encoding draft 17's PLAYER numbers; zero rows in a
# migrated network, so no output can move by them). Left out of the
# old-columns equality wherever the schema has them.
LATER_SCALARS = ("incoming_exp", "incoming_max", "incoming_next_exp", "incoming_next_max")
# The observation tables a later schema added (schema 2.1's `intents`, the INTENT tokens' rows: a migrated network builds the
# tokens and attends to none): the widening writes them all zero (the derived tables are then computed over every table the
# env has), and the replay check leaves them out as it leaves the columns above out.
LATER_TABLES = ("intents",)
# Columns a later schema appended to a table of the recorded rows (schema 2.2's three `relics` columns, Orange Pellets'
# state: encoding draft 18's RELIC flags, whose rows a migrated network holds at zero, so no output can move by them):
# the widening appends them as zero (a 2.0 layout's rows hold none: the bits absent), and the replay check leaves them
# out as it leaves `LATER_SCALARS` out (the replay writes them where an episode holds the relic in a fight).
# Schema 2.3's two `powers` columns (the held card's cost and free flag: encoding draft 19's POWER key and flag, zero in a
# migrated network) likewise.
LATER_COLUMNS = {"relics": ("need_attack", "need_skill", "need_power"), "powers": ("card_cost", "card_free_to_play_once")}
# A fourth exclusion, on some rows only (the training session's call on question W1-Q1, 2026-11-23, relayed in the Mac
# session's note 033; W1's 59895218): Toolbox's choice of a colorless card at a fight's start (J:relics/Toolbox.java:20-23,
# the one creator of ChooseOneColorless) shows the relic as its select's opener from schema 2.0 on, where 1.26 showed
# none, an Ironclad's too. On a replayed row that names Toolbox as its opener (source kind RELIC, id Toolbox's + 1) where
# the recorded row names none (kind NONE, id 0), these two columns are left out of the old-columns equality, and the
# network's outputs on such rows are reported apart, without a verdict: they read ``E_selkind[RELIC]`` and
# ``E_relic[Toolbox]`` now (the paired readouts on the migrated policies are the evidence that it is harmless: the
# training session). Recognised by the opener the replay shows, so a row of any other opener, or a recorded row that
# named one, is compared in full.
TOOLBOX_COLUMNS = ("scalars.select_source_kind", "scalars.select_source_id")
# A fifth exclusion, on some cells only (the user's decision of 2026-11-23, the Mac session's note 041: the stale card values
# corrected in place; the training session's conditions, note 042): from schema 2.0 on, the ``cards`` rows of the hand
# (HAND) at a combat decision hold the values the card's own ``applyPowers`` gives now (the cards in play keep theirs:
# the orchestrator's answer to Q1, hand only, since their fields are their play's values against its target),
# where 1.26 wrote the fields Java cached at the card's last refresh (a held Body Slam after a block change, a retained
# hand after a turn start that draws nothing), and ``hand_dmg`` is ``calculateCardDamage`` on that refreshed card
# (crates/sts-env/src/sts/refresh.rs). A cell is corrected where the recorded row and the replayed one hold the same card
# at the same place (every other column of the ``cards`` row and its ``cards_b`` row equal), in a context of
# `CORRECTED_LOCS`, and differ in a column the refresh writes for that card: ``damage`` and ``block`` of any card, the
# base fields and ``magic`` of the cards whose ``applyPowers`` writes them (`REFRESH_WRITERS`); a ``hand_dmg`` cell where
# its hand row's ``base_damage`` is corrected (the hover starts from the refreshed base); a ``next_hand`` cell (schema
# 1.21's sampled next hands, whose card values are the retained hand rows' ``base_damage`` and ``base_block``,
# crates/sts-env/src/sts/draw.rs) on a row whose hand holds a corrected ``base_damage`` or ``base_block``
# (`DERIVED_FROM_CARDS`). Those cells, and no others, are
# left out of the old-columns equality, counted by card, context and column (`corrected_cells`, `corrected_counts`;
# ``compare`` prints them), and the network's outputs on the rows that hold one are reported apart, W's and V's heads
# among them, without a verdict (the paired readouts on the migrated policies are the evidence that it is harmless).
CORRECTED_COLUMNS = ("base_damage", "damage", "base_block", "block", "magic")
# The piles (`mc/pile-values`, the narrow proposal for the O12 check's class F2): on the draw, discard and exhaust piles'
# rows the field a state writer's ``applyPowers`` writes from the game's state (`PILE_WRITERS`: `REFRESH_WRITERS` but
# Ritual Dagger) is the refresh's, every other column and card the cache, and the piles' groups are the shown rows' (two
# copies whose written field differed only in the cache are one group now), so a pile's rows cannot be compared cell by
# cell. A row's pile part (its rows from the first pile row on, nothing else after it) is compared as the multiset of its
# cards, each group's row repeated ``count`` times: every column but ``count`` and the card's written field must be equal
# as multisets, and the written fields are then matched copy for copy and the copies that differ counted, by card, pile
# and column (`_pile_changes`); the pile part's ``cards_b`` and ``cards_draw`` rows (the same rows) are left out with
# it, and ``next_hand`` moves with it. All of that only on a row whose piles the refresh moved (``pile_rows``): a row
# whose pile copies are all equal is compared cell by cell in ``cards`` and `CARD_ROW_TABLES` (its groups and their
# order are then the recorded ones), so a difference in its draw odds is found (the review of `mc/pile-values`, finding
# 3: the pile part had been left out on every row with a pile).
PILE_LOCS = ("DRAW", "DISCARD", "EXHAUST")
CORRECTED_LOCS = ("HAND",) + PILE_LOCS
# The tables whose rows are the ``cards`` rows (left out with a moved pile part).
CARD_ROW_TABLES = ("cards_b", "cards_draw")
# The base fields and ``magic`` a class's ``applyPowers`` writes (its java id): Body Slam ``baseDamage = currentBlock``,
# Mind Blast the draw pile's size, Blizzard the Frost channeled; Stack the discard pile's size, Spirit Shield the other
# hand cards, Genetic Algorithm and Ritual Dagger their ``misc``; Halt ``magicNumber`` its Wrath block. (Thunder Strike's
# ``magic`` is not refreshed: its face shows ``baseMagicNumber``.)
# The tables computed from the card rows' values that the refresh moves with them (`corrected_cells`).
DERIVED_FROM_CARDS = ("next_hand",)
REFRESH_WRITERS = {"base_damage": ("Body Slam", "Mind Blast", "Blizzard"),
                   "base_block": ("Stack", "SpiritShield", "Genetic Algorithm", "RitualDagger"),
                   "magic": ("Halt",)}
# The columns a pile row takes from the refresh (crates/sts-env/src/sts/refresh.rs `pile_field`): the writers' own, but
# Ritual Dagger's ``base_block`` (its face shows no block).
PILE_WRITERS = {"base_damage": ("Body Slam", "Mind Blast", "Blizzard"),
                "base_block": ("Stack", "SpiritShield", "Genetic Algorithm"),
                "magic": ("Halt",)}


class MigrationError(SystemExit):
    """A file ``migrate`` or ``compare`` refuses (a SystemExit: the command line prints the message and exits 1)."""


def old_token_types(meta: bool = False, paths: bool = False, s: bool = False) -> list[str]:
    """Draft 15's token types under a configuration (`inventory.token_types` of before the switch)."""
    return (list(OLD_COMBAT_TYPES) + (list(OLD_META_TYPES) if meta else []) + (list(OLD_PATHS_TYPES) if paths else [])
            + (list(OLD_S_TYPES) if s else []))


def type_row_map(old_types: list[str], new_types: list[str]) -> dict[int, int]:
    """``E_type``'s row map, old row -> new row, **by type name** (README 2.1's table: for the kept networks 0-8 stay
    and 9, 10, 11 go to 10, 11, 12). ValueError for an old type the new list lacks."""
    gone = [t for t in old_types if t not in new_types]
    if gone:
        raise ValueError(f"the new encoder has no token type {gone} (its types: {new_types})")
    return {i: new_types.index(t) for i, t in enumerate(old_types)}


def remap_type_rows(old, fresh, old_types: list[str], new_types: list[str]):
    """The migrated ``E_type``: ``fresh`` (the new build's tensor: ORB's row at its initial value) with each old type's
    row of ``old`` at that type's new row."""
    out = fresh.clone()
    for i, j in type_row_map(old_types, new_types).items():
        out[j] = old[i]
    return out


def _tname(kind: str, key: str) -> str:
    """The state dict's name of a table (``cat``), a number key (``num``) or a flag (``flag``) of the spec."""
    return f"encoder.tables.{kind}." + key.replace(".", "__")


def new_tensor_rules() -> dict[str, str]:
    """``{tensor name: "zero" | "initial"}`` for every tensor the switch adds, ORB's mixer apart (`NEW_MIXER`, a prefix)."""
    out = {_tname("cat", t): "zero" for t in NEW_ZERO_TABLES}
    out.update({_tname("cat", t): "initial" for t in NEW_INITIAL_TABLES})
    out.update({_tname("num", k): "zero" for k in NEW_NUMBER_KEYS})
    out.update({_tname("num", "effect." + k): "zero" for k in NEW_EFFECT_KEYS})
    out.update({_tname("flag", "effect." + k): "zero" for k in NEW_EFFECT_FLAGS})
    return out


def _np(t) -> np.ndarray:
    return t.detach().cpu().numpy() if hasattr(t, "detach") else np.asarray(t)


def card_buffer_differences(old: dict, new: dict, new_keys: list[str], new_flags: list[str], card_names: list[str],
                            limit: int = 12) -> list[str]:
    """Why the checkpoint's card buffers (`CARD_BUFFERS` of the state dict ``old``) are not the new build's (``new``) on
    what the checkpoint knew; empty when they are (README 3.1). **By name**: column ``j`` of the old ``eff_src`` /
    ``eff_const`` is the key ``OLD_EFFECT_KEYS[j]`` and is held against the new column of that key (``new_keys``, the new
    spec's order), ``eff_flag`` likewise by `OLD_EFFECT_FLAGS` and ``new_flags``. For every pre-port card (rows 1 to
    133; row 0 is no card) the type, the two targets and every old key and flag must be equal. Past them the old rows
    must be what a pre-switch build has there: zero, except ``eff_src``'s ``magic`` column, which reads the live magic
    number on every row (the raw magic, `Featurizer._card_table`'s last line) and must equal the new build's."""
    lack = [k for k in CARD_BUFFERS if k not in old or k not in new]
    if lack:
        return [f"the card buffers {lack} are missing (from the checkpoint or from the new build)"]
    o, n = ({k.split(".", 1)[1]: _np(sd[k]) for k in CARD_BUFFERS} for sd in (old, new))
    rows, ko, fo = n["ctype"].shape[0], len(OLD_EFFECT_KEYS), len(OLD_EFFECT_FLAGS)
    want = {"ctype": (rows,), "ctarget": (rows, 2), "eff_src": (rows, ko), "eff_const": (rows, ko, 2), "eff_flag": (rows, fo)}
    out = [f"featurizer.{k}: the checkpoint's shape {list(o[k].shape)} is not the pre-switch build's {list(v)}"
           for k, v in want.items() if tuple(o[k].shape) != v]
    out += [f"the new spec has no effect key {k!r} (an old column has no place to go)" for k in OLD_EFFECT_KEYS if k not in new_keys]
    out += [f"the new spec has no effect flag {k!r}" for k in OLD_EFFECT_FLAGS if k not in new_flags]
    if n["eff_src"].shape != (rows, len(new_keys)) or n["eff_flag"].shape != (rows, len(new_flags)):
        out.append(f"the new build's eff_src {list(n['eff_src'].shape)} / eff_flag {list(n['eff_flag'].shape)} are not "
                   f"[{rows}, {len(new_keys)}] / [{rows}, {len(new_flags)}]")
    if out:
        return out
    pre = PRE_PORT_IDS["card"]
    card = lambda r: f"card id {r} ({card_names[r - 1]})" if 1 <= r <= len(card_names) else f"row {r}"  # noqa: E731
    diffs: list[str] = []

    def held(what: str, a: np.ndarray, b: np.ndarray, first: int) -> None:
        a, b = a.reshape(a.shape[0], -1), b.reshape(b.shape[0], -1)
        for r in np.flatnonzero((a != b).any(1)):
            diffs.append(f"{card(first + int(r))}, {what}: the checkpoint's {a[r].tolist()}, the new build's {b[r].tolist()}")

    known = slice(0, pre + 1)
    held("type", o["ctype"][known], n["ctype"][known], 0)
    held("targets (base, upgraded)", o["ctarget"][known], n["ctarget"][known], 0)
    for j, k in enumerate(OLD_EFFECT_KEYS):
        jn = new_keys.index(k)
        held(f"effect key {k!r} (its source)", o["eff_src"][known, j], n["eff_src"][known, jn], 0)
        held(f"effect key {k!r} (its constants)", o["eff_const"][known, j], n["eff_const"][known, jn], 0)
    for j, k in enumerate(OLD_EFFECT_FLAGS):
        held(f"effect flag {k!r}", o["eff_flag"][known, j], n["eff_flag"][known, new_flags.index(k)], 0)
    # Past the pre-port cards: what a pre-switch build has there.
    magic, magic_new = OLD_EFFECT_KEYS.index("magic"), new_keys.index("magic")
    rest = np.ones(ko, dtype=bool)
    rest[magic] = False
    zero = lambda a: np.zeros_like(a)  # noqa: E731
    held("type past the pre-port cards", o["ctype"][pre + 1:], zero(o["ctype"][pre + 1:]), pre + 1)
    held("targets past the pre-port cards", o["ctarget"][pre + 1:], zero(o["ctarget"][pre + 1:]), pre + 1)
    held("effect sources past the pre-port cards", o["eff_src"][pre + 1:][:, rest], zero(o["eff_src"][pre + 1:][:, rest]), pre + 1)
    held("effect constants past the pre-port cards", o["eff_const"][pre + 1:], zero(o["eff_const"][pre + 1:]), pre + 1)
    held("effect flags past the pre-port cards", o["eff_flag"][pre + 1:], zero(o["eff_flag"][pre + 1:]), pre + 1)
    held("effect key 'magic' (the raw magic's source) past the pre-port cards", o["eff_src"][pre + 1:, magic],
         n["eff_src"][pre + 1:, magic_new], pre + 1)
    return diffs[:limit] + ([f"... and {len(diffs) - limit} more"] if len(diffs) > limit else [])


def _shape(t) -> str:
    return "-" if t is None else str(list(t.shape))


def migrate_state(old: dict, fresh: dict, cfg, vocab: dict[str, list[str]], new_keys: list[str], new_flags: list[str],
                  seed: int = REDRAW_SEED) -> tuple[dict, list[tuple[str, str, str, str, str]], list[str], dict]:
    """The agent's state dict of before the switch (``old``) as the new build's (``fresh``: a new agent's own state dict,
    built under the seed), **tensor by tensor, by name** (README 3.1's table): ``(state, rows, refusals, redrawn)``.
    ``rows``: per tensor of the new build ``(name, rule, old shape, new shape, detail)``; ``refusals``: every reason the
    state cannot be migrated (then ``state`` is incomplete); ``redrawn``: ``{table: [first row, last row]}`` of the
    appended ids' rows. ``cfg``: the checkpoint's encoding configuration (its ``meta``, ``paths``, ``s`` size
    ``E_type``); ``vocab``: the env's vocabularies (`sts_env.vocab_names`); ``new_keys`` / ``new_flags``: the new spec's
    effect keys and flags in column order."""
    import torch

    from . import migrate_intents as MI
    from . import migrate_pellets as MP
    from .encoding import spec_data as S

    # The switch's rules carry draft 15 to draft 16. The running encoder is draft 18 (draft 17: the INTENT tokens; draft 18:
    # Orange Pellets' three RELIC flags), so the new build is first read as draft 16 had it (`migrate_pellets.strip_state`,
    # then `migrate_intents.strip_state`), and each later draft's own rule adds its part at the end, in order
    # (`migrate_intents.migrate_state`: ``beta_intent`` -30; `migrate_pellets.migrate_state`: three zero rows; the function the
    # switch's).
    # Since draft 19 (the held card's cost on POWER) likewise: the build read as draft 18 had it first
    # (`migrate_held_cost.strip_state`), and draft 19's rule adds its two zero tensors last.
    from . import migrate_held_cost as MH

    full = fresh
    full18 = MH.strip_state(full)
    full17 = MP.strip_state(full18)
    fresh = MI.strip_state(full17)
    rules = new_tensor_rules()
    out: dict = {}
    rows: list[tuple[str, str, str, str, str]] = []
    refusals: list[str] = []
    redrawn: dict[str, list[int]] = {}
    card_diffs = card_buffer_differences(old, fresh, new_keys, new_flags, list(vocab["card"]))
    if card_diffs:
        refusals.append("the card table's buffers are not the pre-switch build's of the new spec's cards, by name (featurizer."
                        "ctype, ctarget, eff_src, eff_const, eff_flag):\n      " + "\n      ".join(card_diffs))
    old_types, new_types = old_token_types(cfg.meta, cfg.paths, cfg.s), [t for t in cfg.token_types() if t not in S.DRAFT17_TYPE_FROM]

    def add(name: str, rule: str, detail: str, t) -> None:
        out[name] = t
        rows.append((name, rule, _shape(old.get(name)), _shape(fresh[name]), detail))

    def refuse(name: str, why: str) -> None:
        refusals.append(f"{name}: {why}")
        rows.append((name, "REFUSED", _shape(old.get(name)), _shape(fresh[name]), why))

    for name, new in fresh.items():
        mine = old.get(name)
        table = name.rsplit(".", 1)[-1]
        if name in rules or name.startswith(NEW_MIXER):
            if mine is not None:
                refuse(name, "the checkpoint already has this tensor, which the switch adds: not a pre-switch checkpoint")
            elif rules.get(name) == "zero":
                add(name, "zero", "new in draft 16", torch.zeros_like(new))
            else:
                add(name, "initial values", f"new in draft 16; the new build's draw under seed {seed}", new.clone())
        elif mine is None:
            refuse(name, "the new build has this tensor and the checkpoint lacks it; the switch does not add it")
        elif mine.dtype != new.dtype:
            refuse(name, f"dtype {mine.dtype} in the checkpoint, {new.dtype} in the new build")
        elif name == E_TYPE:
            if tuple(mine.shape[1:]) != tuple(new.shape[1:]) or new.shape[0] != len(new_types):
                refuse(name, f"the checkpoint's {_shape(mine)} cannot be mapped into the new build's {_shape(new)} "
                             f"({len(new_types)} types)")
            elif mine.shape[0] != len(old_types):
                refuse(name, f"{mine.shape[0]} rows in the checkpoint; its configuration (meta={int(cfg.meta)}, "
                             f"paths={int(cfg.paths)}, s={int(cfg.s)}) had {len(old_types)} before the switch and has "
                             f"{len(new_types)} after it: not a pre-switch checkpoint of this configuration")
            else:
                m = type_row_map(old_types, new_types)
                moved = ", ".join(f"{i} {old_types[i]} -> {j}" for i, j in m.items() if i != j) or "none moves"
                add(name, "rows by type name", f"old row -> new row: {moved}; the other {sum(i == j for i, j in m.items())} "
                    f"stay; row {new_types.index('ORB')} (ORB) at its initial value, seed {seed}",
                    remap_type_rows(mine, new, old_types, new_types))
        elif name in CARD_BUFFERS:
            if card_diffs:
                rows.append((name, "REFUSED", _shape(mine), _shape(new), "the assert by name failed"))
            else:
                add(name, "the new build's", "after the assert by name: rows 1-133 equal on the 15 old keys and 5 old flags, "
                    "the old rows past them a pre-switch build's", new.clone())
        elif name in EQUAL_BUFFERS:
            if tuple(mine.shape) != tuple(new.shape):
                refuse(name, f"a persistent buffer the switch does not change: shape {_shape(mine)} in the checkpoint, "
                             f"{_shape(new)} in the new build")
            elif not torch.equal(mine, new):
                said = lambda t: "filled" if bool(t.any()) else "all zero"  # noqa: E731
                refuse(name, f"a persistent buffer the switch does not change differs from the new build's at "
                             f"{int((mine != new).sum())} entries (the checkpoint's is {said(mine)}, the new build's {said(new)})")
            else:
                add(name, "copied", "asserted equal to the new build's", mine)
        elif tuple(mine.shape) != tuple(new.shape):
            refuse(name, f"shape {_shape(mine)} in the checkpoint, {_shape(new)} in the new build; the switch does not change it")
        elif table in IDENTITY_TABLES and name == _tname("cat", table):
            first, last = PRE_PORT_IDS[IDENTITY_TABLES[table]] + 1, len(vocab[IDENTITY_TABLES[table]])
            if not first <= last < mine.shape[0]:
                refuse(name, f"the vocabulary's {last} ids do not fit the table's {mine.shape[0]} rows past the pre-port "
                             f"{first - 1}")
                continue
            t = mine.clone()
            if table == "Delta_card":
                nonzero = int((t[first:last + 1] != 0).any(1).sum())
                t[first:last + 1] = 0
                add(name, "copied; the appended ids' rows zero", f"rows {first}-{last} zero, the table's initial value "
                    f"({nonzero} of them were not zero in the checkpoint)", t)
            else:
                t[first:last + 1] = new[first:last + 1]
                redrawn[table] = [first, last]
                add(name, "copied; the appended ids' rows redrawn", f"rows {first}-{last} the new build's draw under seed "
                    f"{seed}, at the table's initial scale; never read by an Ironclad state", t)
        else:
            add(name, "copied", "", mine)
    extra = [k for k in old if k not in fresh]
    if extra:
        refusals.append(f"the checkpoint has {len(extra)} tensors the new build lacks: {extra[:8]}{' ...' if len(extra) > 8 else ''}")
        rows.extend((k, "REFUSED", _shape(old[k]), "-", "the new build has no such tensor") for k in extra)
    if not refusals:  # encoding draft 17's part, by its own rule, over the state as draft 16 has it
        state16 = out
        out, rows17, bad17 = MI.migrate_state(state16, full17)
        rows.extend((name, "draft 17: " + rule, _shape(state16.get(name)), _shape(full[name]), detail) for name, rule, detail in rows17)
        refusals.extend("draft 17: " + r for r in bad17)
    if not refusals:  # encoding draft 18's part, likewise, over the state as draft 17 has it
        state17 = out
        out, rows18, bad18 = MP.migrate_state(state17, full18)
        rows.extend((name, "draft 18: " + rule, _shape(state17.get(name)), _shape(full[name]), detail) for name, rule, detail in rows18)
        refusals.extend("draft 18: " + r for r in bad18)
    if not refusals:  # encoding draft 19's part, likewise, over the state as draft 18 has it
        state18 = out
        out, rows19, bad19 = MH.migrate_state(state18, full)
        rows.extend((name, "draft 19: " + rule, _shape(state18.get(name)), _shape(full[name]), detail) for name, rule, detail in rows19)
        refusals.extend("draft 19: " + r for r in bad19)
    return out, rows, refusals, redrawn


def old_range_differences(old: dict, new: dict, cfg, vocab: dict[str, list[str]], new_keys: list[str], new_flags: list[str],
                          limit: int = 12) -> list[str]:
    """**The migrated state against the checkpoint on everything the checkpoint knew, independent of any rows** (the
    training session's review of W0, finding F3, note 035: pre-port ids that no recorded row holds, among them Writhe at
    133, the last row before the appended range, where an off-by-one redraw would land, are seen by neither T1 nor T2).
    Every tensor both hold under one name and shape must be equal, except: an identity table (`IDENTITY_TABLES`), whose
    rows 0 to the pre-port count (`PRE_PORT_IDS`) and past the vocabulary must be; ``E_type``, row by row through the
    type-name map; the card buffers (`CARD_BUFFERS`), whose type, targets and old keys' and flags' columns (by name) must be
    on rows 0 to 133. Why each is not, a line each (empty: the old ranges are the checkpoint's). A second pass over the
    result, written apart from `migrate_state` on purpose."""
    import torch

    out: list[str] = []
    old_types, new_types = old_token_types(cfg.meta, cfg.paths, cfg.s), list(cfg.token_types())
    for name, t in old.items():
        n = new.get(name)
        if n is None:
            continue  # (refused by `migrate_state`)
        table = name.rsplit(".", 1)[-1]
        if name == E_TYPE:
            for i, typ in enumerate(old_types):
                j = new_types.index(typ) if typ in new_types else None
                if j is None or j >= n.shape[0] or not torch.equal(n[j], t[i]):
                    out.append(f"{name}: the row of {typ} (old row {i}, new row {j}) is not the checkpoint's")
        elif name in CARD_BUFFERS:
            pre = PRE_PORT_IDS["card"] + 1
            col = {"featurizer.eff_src": (OLD_EFFECT_KEYS, new_keys), "featurizer.eff_const": (OLD_EFFECT_KEYS, new_keys),
                   "featurizer.eff_flag": (OLD_EFFECT_FLAGS, new_flags)}.get(name)
            pairs = [(t[:pre], n[:pre])] if col is None else [(t[:pre, j], n[:pre, col[1].index(k)]) for j, k in enumerate(col[0])
                                                           if k in col[1]]
            if col is not None and len(pairs) != len(col[0]):
                out.append(f"{name}: the new spec lacks an old column")
            for a, b in pairs:
                if a.shape != b.shape or not torch.equal(a, b):
                    out.append(f"{name}: rows 0-{pre - 1} (the pre-port cards) are not the checkpoint's by name")
                    break
        elif table in IDENTITY_TABLES and name == _tname("cat", table):
            voc = IDENTITY_TABLES[table]
            pre, last = PRE_PORT_IDS[voc], len(vocab[voc])
            keep = list(range(0, pre + 1)) + list(range(last + 1, t.shape[0]))
            if n.shape != t.shape:
                out.append(f"{name}: shape {list(n.shape)} in the migrated state, {list(t.shape)} in the checkpoint")
                continue
            bad = [r for r in keep if not torch.equal(n[r], t[r])]
            if bad:
                said = ", ".join(f"{r} ({vocab[voc][r - 1] if 1 <= r <= last else 'no id'})" for r in bad[:4])
                out.append(f"{name}: rows {said}{' ...' if len(bad) > 4 else ''} are not the checkpoint's: the old ids' rows "
                           f"0-{pre} and the rows past the vocabulary ({last}) must be copied unchanged")
        elif tuple(n.shape) == tuple(t.shape) and n.dtype == t.dtype and not torch.equal(n, t):
            out.append(f"{name}: not the checkpoint's ({int((n != t).sum())} entries differ), and the switch does not change it")
    return out[:limit] + ([f"... and {len(out) - limit} more"] if len(out) > limit else [])


def model_sha256(state: dict) -> str:
    """The sha256 of a state dict's content, in its order (the orchestrator's decision on W6-Q1 (a)): for each tensor,
    its name, dtype and shape, then its bytes. Exactly: for each ``(name, tensor)`` of ``state.items()``, the UTF-8 bytes
    of ``f"{name}\0{tensor.dtype}\0{','.join(map(str, tensor.shape))}\0"`` (``tensor.dtype`` as torch prints it, e.g.
    ``torch.float32``; a 0-d tensor's shape is the empty string), then the tensor's bytes as stored, contiguous, on the
    CPU (``tensor.detach().cpu().contiguous()`` viewed as bytes, in the machine's order: little-endian on every host
    this project uses). A pure function: the same tensors under the same names in the same order give the same digest
    on any machine; one value, one name, one dtype or the order changed gives another. `migrate` writes it of the
    migrated ``model`` as ``migrated_from["model_sha256"]``; the export writes it as ``source["model_sha256"]``, and the
    bridge's untrained-critics guard tells the migrated champion's own export from a refit of it by it."""
    import torch

    h = hashlib.sha256()
    for name, t in state.items():
        t = t.detach().cpu().contiguous()
        h.update(f"{name}\0{t.dtype}\0{','.join(map(str, t.shape))}\0".encode("utf-8"))
        h.update(t.reshape(-1).view(torch.uint8).numpy().tobytes())
    return h.hexdigest()


def _holds(v, pred, depth: int = 4) -> bool:
    """Whether ``v`` or anything nested in it (dicts, lists, tuples, to ``depth`` levels) satisfies ``pred``."""
    if pred(v):
        return True
    if depth <= 0:
        return False
    if isinstance(v, dict):
        return any(_holds(x, pred, depth - 1) for x in v.values())
    if isinstance(v, (list, tuple)):
        return any(_holds(x, pred, depth - 1) for x in v)
    return False


def _opt_like(v) -> bool:
    return isinstance(v, dict) and {"state", "param_groups"} <= set(v)


def key_rules(ck: dict, carry: tuple[str, ...] = ()) -> tuple[list[tuple[str, str, str]], list[str]]:
    """The rule per top-level key (README 3.1): ``(rows, refusals)``, a row ``(key, kind, action)`` per key of ``ck`` in
    the file's order, each key in exactly one line, then the added ``migrated_from``. A key no line names is carried and
    listed (default; question Q3), unless it holds an optimizer's ``state_dict`` (a dict with ``state`` and
    ``param_groups``, anywhere inside it: stops by name, so that no positional state passes unseen) or tensors (a state
    dict the script has no rule for: stops by name unless ``carry`` names the key)."""
    import torch

    rows, refusals = [], []
    tensor = lambda v: isinstance(v, torch.Tensor)  # noqa: E731
    for key in ck:
        k, v = str(key), ck[key]
        if k == "model":
            rows.append((k, "the agent's state dict", "MIGRATED tensor by tensor, by name (the tensor table)"))
        elif k == "whead":
            rows.append((k, "a second state dict (the W head)", "CARRIED verbatim, after it loads strictly into the new build's w"))
        elif k in OPTIMIZER_KEYS:
            rows.append((k, "optimizer state", "DROPPED" + (" (it holds None)" if v is None else "")))
        elif k in SCHEMA_KEYS:
            rows.append((k, "schema identity", "REWRITTEN to the new env's"))
        elif k == "migrated_from":
            rows.append((k, "the migration's record", "REFUSED: the file is already migrated"))
            refusals.append("the file holds migrated_from: it is already migrated (a second migration would lose the "
                            "original's sha256; see the module docs \"A file already migrated\")")
        elif _holds(v, _opt_like):
            rows.append((k, "optimizer state under a key this script does not name", "REFUSED"))
            refusals.append(f"the key {k!r} holds an optimizer's state_dict ('state' and 'param_groups'), which is positional: "
                            f"this script drops {list(OPTIMIZER_KEYS)} and knows no other; nothing was written")
        elif k in ARGUMENT_KEYS:
            rows.append((k, "arguments", "CARRIED verbatim"))
        elif k in RECORD_KEYS:
            rows.append((k, "run record", "CARRIED verbatim"))
        elif _holds(v, tensor) and k not in carry:
            rows.append((k, "unknown, holds tensors", "REFUSED"))
            refusals.append(f"the unknown key {k!r} holds tensors (a state dict this script has no rule for; a tensor of the "
                            f"encoder's old layout would pass unseen): send its `inspect` listing, or carry it as it is with "
                            f"--carry {k}")
        else:
            rows.append((k, "unknown", "CARRIED verbatim (unknown: listed; README 3.1, question Q3)"
                         + (" by --carry" if k in carry else "")))
    rows.append(("migrated_from", "added", "the source's sha256, the schema pairs, this script's version and commit, the "
                 "redraw seed, the dropped keys"))
    return rows, refusals


def _pair_of(ck: dict) -> dict | None:
    """A checkpoint's own schema pair (``version``, ``schema_hash``, ``static_digest``), or None when it holds none."""
    if not any(k in ck for k in SCHEMA_KEYS):
        return None
    raw = ck.get("schema_raw")
    v = raw.get("schema_version") if isinstance(raw, dict) else None
    return {"version": list(v) if v is not None else None, "schema_hash": ck.get("schema_hash"), "static_digest": ck.get("static_digest")}


def pre_switch(ck, args: dict | None = None) -> str | None:
    """**The recogniser of a pre-switch checkpoint** (README 3.4: the guards call it before a load or a growth): why
    ``ck`` is one, or None. ``ck``: a loaded checkpoint dictionary of any format, or a bare state dict. A file with
    schema keys is recognised by them (a schema major below 2 whose tables lack the switch's ``orbs``, or 1.26's hash;
    a 1.x description that holds ``orbs`` is a test's lower-draft world with the switch's columns,
    `tests/pre_switch_schema.with_switch`, whose network is of draft 16: W6); a file without (a W fit's, a bare state
    dict) by its tensors: ``featurizer.eff_src`` with draft 15's 15 columns, or an ``E_type`` with draft 15's row count
    for its configuration (``args``: its architecture's arguments; default the file's ``init_args`` or ``args``). A
    migrated file (``migrated_from``) is not one. `pre_switch_refusal` is the message a guard raises."""
    if not isinstance(ck, dict) or "migrated_from" in ck:
        return None
    pair = _pair_of(ck)
    if pair is not None:
        v = pair["version"]
        raw = ck.get("schema_raw")
        switched = isinstance(raw, dict) and any(isinstance(t, dict) and t.get("name") == "orbs" for t in raw.get("tables") or ())
        if (v is not None and int(v[0]) < 2 and not switched) or pair["schema_hash"] == PRE_SWITCH["schema_hash"]:
            return f"its schema is {'.'.join(map(str, v)) if v else '?'} (hash {pair['schema_hash']}, static {pair['static_digest']})"
        return None
    state = ck.get("model") if isinstance(ck.get("model"), dict) else ck
    src = state.get("featurizer.eff_src")
    if src is not None and src.shape[-1] == len(OLD_EFFECT_KEYS):
        return f"its featurizer.eff_src has {len(OLD_EFFECT_KEYS)} columns (draft 15's effect keys)"
    a = args if args is not None else (ck.get("init_args") or ck.get("args"))
    e_type = state.get(E_TYPE)
    if e_type is not None and isinstance(a, dict) and a.get("model", "mlp") == "transformer":
        from .models import parse_encoding

        cfg = parse_encoding(a.get("enc"))
        if e_type.shape[0] == len(old_token_types(cfg.meta, cfg.paths, cfg.s)):
            return f"its E_type has {e_type.shape[0]} rows, draft 15's for its configuration (draft 16 has one more: ORB)"
    return None


def pre_switch_refusal(ck, path: str = "the checkpoint", args: dict | None = None) -> str | None:
    """The guards' message for a pre-switch checkpoint (`pre_switch`), naming this script; for a checkpoint of after the
    switch and before encoding draft 17 (the INTENT tokens: its attention blocks have no ``beta_intent``) the message of
    that draft's own recogniser, naming its migration (`migrate_intents.pre_intents_refusal`); for one of draft 17 (before
    Orange Pellets' three RELIC flags) draft 18's, naming its (`migrate_pellets.pre_pellets_refusal`). Every loader's
    guard is this one call: the oldest draft a file is of names the script that carries it to the running encoder in one
    run. None for any other file."""
    why = pre_switch(ck, args)
    if why is not None:
        return f"{path} is {REFUSAL} ({why})"
    from .migrate_intents import pre_intents_refusal

    said = pre_intents_refusal(ck, path)
    if said is not None:
        return said
    from .migrate_pellets import pre_pellets_refusal

    said = pre_pellets_refusal(ck, path)
    if said is not None:
        return said
    from .migrate_held_cost import pre_held_refusal

    return pre_held_refusal(ck, path)


def pre_switch_data(meta: dict) -> str:
    """What a recorded-data refusal adds when the data are of before the switch (README 3.4: a dump's, a trace set's or a
    deep-label plan's schema is not the engine's): `pre_switch` on the pair ``meta`` records (``schema_hash``, and
    ``schema_raw``'s version where it holds one: a version below 2.0, or 1.26's hash), else ''. Recorded data are let go
    at the switch, not migrated (the design's D4); this script migrates checkpoints alone."""
    why = pre_switch({k: meta.get(k) for k in SCHEMA_KEYS})
    if why is None:
        return ""
    return ("; that schema is of before the switch (schema 2.0, encoder draft 16), and pre-switch data is not migrated "
            "(`python -m sts_train.migrate_switch` migrates checkpoints alone): use it at a pre-switch commit, or record it "
            "again at this one")


def _new_build(args: dict, seed: int = REDRAW_SEED):
    """The new model of a checkpoint's own arguments on the new env (README 3.1, step 2), built under ``seed`` (the global
    generator is left as it was): ``(agent, tables, schema)``."""
    import torch
    import sts_env

    from .models import build_agent

    if not isinstance(args, dict) or args.get("model", "mlp") != "transformer":
        raise MigrationError(f"migrate_switch: the checkpoint's arguments name the model {(args or {}).get('model', 'mlp')!r}; this "
                             "script migrates the transformer agent (every kept network is one)")
    env = sts_env.VecEnv(1, num_threads=1)
    with torch.random.fork_rng(devices=[]):
        torch.manual_seed(seed)
        agent, tables = build_agent(dict(args), env.schema(), env)
    return agent, tables, env.schema()


def plan(src: str, carry: tuple[str, ...] = (), seed: int | None = None) -> dict:
    """What ``migrate`` would do with ``src``, and the migrated checkpoint when nothing refuses (README 3.1, the steps):
    a report dict with ``keys`` (key, kind, action), ``tensors`` (name, rule, old shape, new shape, detail),
    ``refusals`` (empty: it migrates), ``notes``, ``format``, ``schema`` (from, to), ``out`` (the migrated checkpoint, or
    None) and ``migrated_from``. Writes nothing. FormatError for a file of neither family, UnreadableError for one torch
    cannot read. ``seed``: the initial values' seed (None: `REDRAW_SEED`, the fixed one; another only in tests, to show
    which outputs read a redrawn row)."""
    import torch
    import sts_env

    from .encoding import spec_data as S
    from .source import source_info

    seed = REDRAW_SEED if seed is None else int(seed)
    digest, size = sha256(src), Path(src).stat().st_size
    ck = load_ckpt(src)
    fmt, _unlisted, missing = recognise(ck, src, strict=False)
    rep: dict = {"src": str(src), "sha256": digest, "bytes": size, "format": fmt.name, "family": fmt.family,
                 "written_by": fmt.written_by, "notes": [], "tensors": [], "out": None, "whead": None}
    if fmt.name.startswith("unknown"):
        rep["notes"].append(f"its tag matches no format of its family (format {ck.get('format')!r}, harness {ck.get('harness')!r}, "
                            f"pi3c {_nested(ck.get('pi3c'))}): migrated by the rule per key all the same")
    if missing:
        rep["notes"].append(f"it lacks keys its format holds: {missing} (run records: nothing to carry)")
    rep["keys"], refusals = key_rules(ck, carry)
    env_schema = sts_env.VecEnv(1, num_threads=1).schema()
    to, own = _schema_pair(env_schema), _pair_of(ck)
    rep["schema"] = {"from": own, "to": to}
    # Step 1: the source. A file with schema keys must hold the pre-switch pair; a W-like file holds none, and its model
    # must differ from the new build's in exactly the ways of the tensor table (checked there).
    if own is not None and own != PRE_SWITCH:
        if own == to:
            refusals.append(f"its schema pair is the env's own {to}: not a pre-switch file (already migrated?)")
        else:
            refusals.append(f"its schema pair is {own}, not the pre-switch pair {PRE_SWITCH}: this script migrates schema 1.26 "
                            "(encoder draft 15) alone. A checkpoint of an older schema is first brought to 1.26 at a pre-switch "
                            "commit (--init-grow), recorded there, then migrated")
    if to == PRE_SWITCH:
        refusals.append(f"the env is the pre-switch schema {to}: `migrate` runs at the switch's commit or after it")
    args = ck.get("init_args") if fmt.family == "w" else ck.get("args")
    state = ck.get("model")
    if not isinstance(state, dict) or not _is_state_dict(state):
        refusals.append("its 'model' is not a state dict (a dictionary of tensors)")
    else:
        agent, _tables, _schema = _new_build(args, seed)
        fresh = agent.state_dict()
        new_state, rep["tensors"], bad, redrawn = migrate_state(state, fresh, agent.cfg, sts_env.vocab_names(), list(S.EFFECT_KEYS),
                                                                 list(S.EFFECT_FLAGS), seed)
        refusals += bad
        rep["counts"] = {"file": len(state), "new": len(fresh)}
        if not bad:
            ranges = old_range_differences(state, new_state, agent.cfg, sts_env.vocab_names(), list(S.EFFECT_KEYS),
                                           list(S.EFFECT_FLAGS))
            if ranges:
                refusals.append("the migrated state is not the checkpoint's on the old index ranges (ids that no recorded row "
                                "may hold: an off-by-one there would pass T1 and T2 unseen):\n      " + "\n      ".join(ranges))
            else:
                rep["old_ranges"] = (f"{sum(1 for k in state if k in new_state)} tensors of the checkpoint checked: each equal in "
                                     "the migrated state, the identity tables on rows 0 to the pre-port ids and past the "
                                     "vocabulary, E_type by type name, the card buffers by name on rows 0-133")
            try:  # (the whole state, strictly: every tensor of the new build, none besides)
                agent.load_state_dict(new_state)
            except RuntimeError as e:
                refusals.append(f"the migrated state does not load strictly into the new build: {str(e)[:400]}")
            if "whead" in ck:
                try:
                    agent.w.load_state_dict(ck["whead"])
                    rep["whead"] = f"{len(ck['whead'])} tensors, loads strictly into the new build's w"
                except (RuntimeError, AttributeError, TypeError) as e:
                    refusals.append(f"whead does not load strictly into the new build's w: {str(e)[:400]}")
    dropped = [str(k) for k in ck if str(k) in OPTIMIZER_KEYS]
    known = set(OPTIMIZER_KEYS + SCHEMA_KEYS + ARGUMENT_KEYS + RECORD_KEYS) | {"model", "whead", "migrated_from"}
    src_info = source_info()
    rep["migrated_from"] = {
        "script": MIGRATION, "sha256": digest, "file": Path(src).name, "bytes": size, "format": fmt.name,
        "schema": {"from": own, "to": to}, "source": {k: src_info.get(k) for k in ("commit", "dirty", "from")},
        "seed": seed, "torch": torch.__version__, "capability": torch.backends.cpu.get_cpu_capability(),
        "dropped": dropped, "unknown_keys": [str(k) for k in ck if str(k) not in known],
        "redrawn": redrawn if isinstance(state, dict) and _is_state_dict(state) else {},
    }
    rep["refusals"] = refusals
    if not refusals:
        out = {}
        for k, v in ck.items():
            if str(k) in OPTIMIZER_KEYS:
                continue
            out[k] = new_state if k == "model" else v
        for k, v in (("schema_hash", env_schema.schema_hash), ("schema_raw", env_schema.raw), ("static_digest", env_schema.static_digest)):
            if k in out:
                out[k] = v
        rep["migrated_from"]["model_sha256"] = model_sha256(new_state)  # (the migrated model's: W6's guard reads it)
        out["migrated_from"] = rep["migrated_from"]
        rep["out"] = out
    return rep


def _pair_text(p: dict | None) -> str:
    if p is None:
        return "none in the file"
    v = p.get("version")
    return f"{'.'.join(map(str, v)) if v else '?'} (hash {p.get('schema_hash')}, static {p.get('static_digest')})"


def plan_lines(rep: dict, brief: bool = False) -> list[str]:
    """The printed tables of a `plan`: the file, its format, the schema pairs, the key table (key, kind, action), the
    tensor table (name, old shape -> new shape, rule, detail; ``brief``: the plain copies folded into one line per
    prefix) and the refusals."""
    out = [f"file {rep['src']}", f"  sha256 {rep['sha256']}, {rep['bytes']} bytes",
           f"  format {rep['format']} ({rep['family']}-like; {rep['written_by']})"]
    out += [f"  note: {n}" for n in rep["notes"]]
    own = rep["schema"]["from"]
    out.append(f"  schema {_pair_text(own)} -> {_pair_text(rep['schema']['to'])}"
               + ("" if own is not None else " (a W-like file: its model's shapes are held to the pre-switch build's instead)"))
    w = max(len(k) for k, _, _ in rep["keys"])
    wk = max(len(kind) for _, kind, _ in rep["keys"])
    out.append(f"  keys ({len(rep['keys']) - 1} in the file, each in one line of the rule table; then the one added):")
    out += [f"    {k:<{w}}  {kind:<{wk}}  {action}" for k, kind, action in rep["keys"]]
    if rep.get("whead"):
        out.append(f"  whead: {rep['whead']}")
    if rep["tensors"]:
        by_rule: dict[str, int] = {}
        for _n, rule, *_ in rep["tensors"]:
            by_rule[rule] = by_rule.get(rule, 0) + 1
        c = rep.get("counts", {})
        out.append(f"  tensors of model ({c.get('file')} in the file, {c.get('new')} in the new build), by rule: "
                   + " | ".join(f"{rule}: {n}" for rule, n in by_rule.items()))  # (a rule's name may hold "; ")
        folded: dict[str, int] = {}
        for name, rule, old, new, detail in rep["tensors"]:
            if brief and rule == "copied" and not detail:
                prefix = ".".join(name.split(".")[:3 if name.startswith("encoder.tables.") else 1])
                folded[prefix] = folded.get(prefix, 0) + 1
                continue
            shapes = old if old == new else f"{old} -> {new}"
            out.append(f"    {name} {shapes}: {rule}" + (f" ({detail})" if detail else ""))
        if folded:
            out.append("    copied, same name and shape (folded by --brief): " + ", ".join(f"{p}.* {n}" for p, n in folded.items()))
    if rep.get("old_ranges"):
        out.append(f"  the old index ranges: {rep['old_ranges']}")
    if rep["refusals"]:
        out.append(f"  REFUSED ({len(rep['refusals'])}): nothing is written")
        out += [f"    - {r}" for r in rep["refusals"]]
    else:
        out.append("  nothing refused: `migrate IN OUT` writes the migrated file")
    return out


def migrate(src: str, dst: str | None = None, carry: tuple[str, ...] = (), overwrite: bool = False, seed: int | None = None) -> dict:
    """``migrate`` (module docs): the `plan` of ``src``, and with ``dst`` the migrated file written there (never over
    ``src``, never over an existing file unless ``overwrite``) and a line ``old sha256 -> new sha256`` appended to
    `SHA_TABLE` beside it. MigrationError, the refusals listed, when the plan refuses; then nothing is written.
    ``dst`` None: the dry run (``--list``); the caller reads ``refusals``."""
    import os

    import torch

    if dst is not None:
        d = Path(dst)
        if d.exists() and os.path.samefile(src, d):
            raise MigrationError(f"migrate_switch migrate: OUT is IN ({src}): the source is never overwritten")
        if d.exists() and not overwrite:
            raise MigrationError(f"migrate_switch migrate: {dst} exists: nothing written (--overwrite replaces it; never IN)")
    rep = plan(src, carry, seed)
    if dst is None:
        return rep
    if rep["refusals"]:
        raise MigrationError("\n".join(plan_lines(rep, brief=True)) + f"\nmigrate_switch migrate: {src} is refused; nothing written")
    d = Path(dst)
    tmp = d.with_name(d.name + ".tmp")
    torch.save(rep["out"], tmp)
    os.replace(tmp, d)
    rep["dst"], rep["new_sha256"] = str(d), sha256(d)
    with open(d.parent / SHA_TABLE, "a") as f:
        f.write(f"{rep['sha256']} -> {rep['new_sha256']}  {Path(src).name} -> {d.name}  ({rep['format']}, {MIGRATION}, "
                f"commit {rep['migrated_from']['source'].get('commit')})\n")
    return rep


# ---- the widening, the replay check, the id-range assert (README 3.2) ----------------------------------------------
def widen(obs: dict[str, np.ndarray], schema=None, derived: bool = False) -> dict[str, np.ndarray]:
    """Recorded Ironclad rows in the 1.26 layout (``{table: [N, ...]}``) as rows of the 2.0 layout (README 3.2's
    table): ``scalars`` [64] to [80], columns 0 to 63 copied and the rest zero, then ``schema_version`` the new schema's
    and, by name, ``character`` = IRONCLAD and ``stance``, ``last_card_type``, ``mantra_gained``, ``frost_channeled``,
    ``lightning_channeled`` = 0; ``orbs`` all zero; every other table (``mask`` among them) copied, with the columns a
    later schema appended to it as zeros (`LATER_COLUMNS`: schema 2.2's three of ``relics``); ``counts`` and
    ``hashes`` never copied: left out, or with ``derived`` recomputed from the widened row by the env's own function
    (`sts_env._native.derive_row`). ValueError for rows that are not 1.26's (another width, another
    ``schema_version``, a nonzero value in the columns 1.26 did not use) or a table whose shape is not the new
    schema's. ``schema``: the new env's (default: read from the env)."""
    import sts_env

    schema = schema or sts_env.VecEnv(1, num_threads=1).schema()
    sc = np.asarray(obs["scalars"])
    width = schema["scalars"].shape[0]
    vcol = schema.col("scalars", "schema_version")
    if sc.ndim != 2 or sc.shape[1] != OLD_SCALARS:
        raise ValueError(f"migrate_switch widen: scalars is {list(sc.shape)}, not [N, {OLD_SCALARS}]: not rows of schema 1.26")
    if not (sc[:, vcol] == OLD_VERSION).all():
        raise ValueError(f"migrate_switch widen: scalars.schema_version holds {sorted(set(sc[:, vcol].tolist()))[:4]}, not "
                         f"{OLD_VERSION} (1.26) in every row")
    cols = {name: schema.col("scalars", name) for name in NEW_SCALARS}
    reused = sorted(c for c in cols.values() if c < OLD_SCALARS)
    if reused and sc[:, reused].any():
        raise ValueError(f"migrate_switch widen: the columns {reused} of scalars, unused at 1.26, are not zero in these rows")
    wide = np.zeros((sc.shape[0], width), dtype=schema["scalars"].dtype)
    wide[:, :OLD_SCALARS] = sc
    wide[:, vcol] = int(schema.version[0]) * 256 + int(schema.version[1])
    for name, c in cols.items():
        wide[:, c] = schema.code("player_class", "IRONCLAD") if name == "character" else 0
    out = {"scalars": wide, "orbs": np.zeros((sc.shape[0], *schema["orbs"].shape), dtype=schema["orbs"].dtype)}
    out.update({t: np.zeros((sc.shape[0], *schema[t].shape), dtype=schema[t].dtype) for t in LATER_TABLES if t in schema.tables})
    for t in schema.obs_tables:
        if t in out or t in DERIVED_TABLES or t not in obs:
            continue
        a = np.asarray(obs[t])
        later = [c for c in LATER_COLUMNS.get(t, ()) if c in {x.name for x in schema[t].columns}]
        if later and a.ndim >= 2 and a.dtype == schema[t].dtype and a.shape[-1] + len(later) == schema[t].shape[-1]:
            # (a later schema's appended columns, `LATER_COLUMNS`: zero, the last of the table)
            a = np.concatenate([a, np.zeros((*a.shape[:-1], len(later)), dtype=a.dtype)], axis=-1)
        if tuple(a.shape[1:]) != tuple(schema[t].shape) or a.dtype != schema[t].dtype:
            raise ValueError(f"migrate_switch widen: the table {t} is {list(a.shape[1:])} {a.dtype} in the rows and "
                             f"{list(schema[t].shape)} {np.dtype(schema[t].dtype)} in the new schema: the switch does not change it")
        out[t] = a.copy()
    if derived:
        out.update(derive(out, schema))
    return out


def derive(rows: dict[str, np.ndarray], schema) -> dict[str, np.ndarray]:
    """``counts`` and ``hashes`` of rows of every other table, by the env's own function, a row at a time."""
    from sts_env._native import derive_row

    n = len(rows["scalars"])
    names = [t for t in schema.obs_tables if t not in DERIVED_TABLES]
    out = {t: np.zeros((n, *schema[t].shape), dtype=schema[t].dtype) for t in DERIVED_TABLES}
    for i in range(n):
        d = derive_row({t: rows[t][i] for t in names})
        for t in DERIVED_TABLES:
            out[t][i] = np.asarray(d[t]).reshape(schema[t].shape)
    return out


def replay_base_config(ck: dict) -> dict:
    """The config an export's parity episodes played under, from a policy-like checkpoint's own configs: what
    `eval.load_checkpoint` returns for it, with the stall rule (`export_numpy.parity`: ``with_stall(ck_cfg, ck_cfg,
    None)``). A whole episode's config is `export_numpy.neow_config` of it at the episode's ascension."""
    from . import eval as evaluation

    cfg = evaluation.without_key_forfeit(ck.get("eval_env_config") or ck.get("env_config", evaluation.DEFAULT_ENV_CONFIG))
    cfg = evaluation.with_eval_cap(evaluation.played_final_act(cfg))
    return evaluation.with_stall(cfg, cfg, None)


def replay_rows(src: dict[str, np.ndarray], rows_meta: dict, schema, base: dict | None = None, fallback: dict | None = None
                ) -> tuple[dict[str, np.ndarray], np.ndarray, list[str]]:
    """The rows that carry a step (``src``'s ``source`` and ``step``: an episode of ``rows_meta["sources"]`` and a
    decision in it), replayed in this env from each episode's seed and actions: ``(tables, at, notes)``, every
    observation table ``[R, ...]`` of the replayed rows, the rows' indices in the file, and what each episode replayed
    under. The config of an episode: its own ``config`` (the fixture's sources); else `export_numpy.neow_config` at its
    ``ascension`` of the first of: ``base`` (`replay_base_config` of the checkpoint the caller names: the one whose
    export made the rows), the config the rows' own meta records for the source ``greedy_rows`` (`export_numpy.parity`
    plays that source under the whole episodes' base config), ``fallback`` (the compared policy's own). MigrationError
    when an episode has no config, no seed or does not replay."""
    import sts_env

    from .export_numpy import neow_config

    if "step" not in src or "source" not in src:
        return {}, np.zeros(0, dtype=np.int64), ["the rows carry no source and step: nothing to replay"]
    at = np.flatnonzero(np.asarray(src["step"]) >= 0)
    sources = rows_meta.get("sources") or []
    recorded = next((s.get("config") for s in sources if s.get("name") == "greedy_rows" and s.get("config")), None)
    tables = list(schema.obs_tables)
    out = schema.alloc_rows(len(at), tables)
    notes = []
    for e in sorted(set(np.asarray(src["source"])[at].tolist())):
        sel = np.flatnonzero(np.asarray(src["source"])[at] == e)
        entry = sources[e] if 0 <= e < len(sources) else {}
        name = entry.get("name", f"source {e}")
        if "seed" not in entry or "actions" not in entry:
            raise MigrationError(f"migrate_switch: the rows' source {e} ({name}) has rows with a step but no seed and actions in "
                                 "the rows' meta: it cannot be replayed (--no-replay skips the check)")
        if not entry.get("config") and "ascension" not in entry:
            raise MigrationError(f"migrate_switch: the rows' source {e} ({name}) has neither a config nor an ascension: it cannot be "
                                 "replayed (--no-replay skips the check)")
        if entry.get("config"):
            cfg, how = entry["config"], "its own config"
        elif base is not None:
            cfg, how = neow_config(base, entry["ascension"]), f"the given checkpoint's config from Neow at ascension {entry['ascension']}"
        elif recorded is not None:
            cfg, how = neow_config(recorded, entry["ascension"]), ("the config the rows' meta records for greedy_rows, from Neow "
                                                                   f"at ascension {entry['ascension']}")
        elif fallback is not None:
            cfg, how = neow_config(fallback, entry["ascension"]), ("the compared checkpoint's own config from Neow at ascension "
                                                                   f"{entry['ascension']}")
        else:
            raise MigrationError(f"migrate_switch: no config to replay the rows' source {e} ({name}) under: give "
                                 "--replay-config-from CKPT, the checkpoint whose export made the rows (or --no-replay)")
        acts = np.asarray(entry["actions"], dtype=np.int32)
        steps = np.asarray(src["step"])[at][sel]
        if len(acts) == 0 or steps.max() >= len(acts):
            raise MigrationError(f"migrate_switch: the rows' source {e} ({name}) has a step {int(steps.max())} past its "
                                 f"{len(acts)} actions")
        want = np.zeros(len(acts), dtype=np.uint8)
        want[steps] = 1
        if int(want.sum()) != len(steps):
            raise MigrationError(f"migrate_switch: the rows' source {e} ({name}) holds a step twice")
        part = schema.alloc_rows(len(steps), tables)
        res = sts_env.replay_games(cfg, np.asarray([entry["seed"]], dtype=np.uint64), acts,
                                   np.asarray([0, len(acts)], dtype=np.int64), want, part, num_threads=1)
        if int(res["status"][0]) != 0:
            raise MigrationError(f"migrate_switch: the rows' source {e} ({name}, seed {entry['seed']}) does not replay in this env "
                                 f"under {how}: status {int(res['status'][0])} at action {int(res['t'][0])} of {len(acts)} "
                                 "(sts_env.replay: 1 illegal, 3 ended early, 5 unfinished). If the rows are another "
                                 "checkpoint's export, name it with --replay-config-from; --no-replay skips the check")
        order = np.argsort(steps, kind="stable")  # (the replay writes rows by decision; the file may hold them in any order)
        for t in tables:
            out[t][sel[order]] = part[t]
        notes.append(f"{name}: {len(steps)} rows of {len(acts)} decisions replayed under {how}")
    return out, at, notes


def toolbox_rows(wide_at: dict[str, np.ndarray], replayed: dict[str, np.ndarray], schema) -> np.ndarray:
    """A bool per replayed row: its select's opener is Toolbox (source kind RELIC, id Toolbox's + 1) and the recorded
    row's, widened (``wide_at``, the same rows), is none (`TOOLBOX_COLUMNS`)."""
    import sts_env

    kc, ic = (schema.col(*c.split(".")) for c in TOOLBOX_COLUMNS)
    toolbox = sts_env.vocab_names()["relic"].index("Toolbox") + 1
    r, w = replayed["scalars"], wide_at["scalars"]
    return ((r[:, kc] == schema.code("select_source_kind", "RELIC")) & (r[:, ic] == toolbox)
            & (w[:, kc] == schema.code("select_source_kind", "NONE")) & (w[:, ic] == 0))


def _pile_writes(card: int, names: list[str]) -> set[str]:
    """The columns a pile row of card id ``card`` takes from the refresh (`PILE_WRITERS`)."""
    return {c for c, w in PILE_WRITERS.items() if 0 < card <= len(names) and names[card - 1] in w}


def _pile_changes(a: np.ndarray, ab: np.ndarray | None, b: np.ndarray, bb: np.ndarray | None, schema, names: list[str]
                  ) -> tuple[int | None, list[tuple[str, str, str]]]:
    """One row's pile part (`PILE_LOCS`' note), ``a``/``ab`` the recorded row's ``cards``/``cards_b``, ``b``/``bb`` the
    replayed one's: ``(start, changes)``, ``start`` the part's first row (None: no pile row, or not the same cards as
    multisets: compared cell by cell, so reported) and ``changes`` a ``(card, pile, column)`` per copy and column the
    refresh moved."""
    from collections import Counter

    loc, cid, cnt = (schema.col("cards", c) for c in ("loc", "card_id", "count"))
    codes = [schema.code("loc", x) for x in PILE_LOCS]
    pa, pb = np.isin(a[:, loc], codes), np.isin(b[:, loc], codes)
    if not (pa.any() or pb.any()):
        return None, []
    start = int(np.flatnonzero(pa | pb)[0])
    if not all(((x[start:, loc] == 0) | np.isin(x[start:, loc], codes)).all() for x in (a, b)):
        return None, []
    col = {c: schema.col("cards", c) for c in CORRECTED_COLUMNS}

    def copies(x, xb):
        out = []
        for k in range(start, len(x)):
            if x[k, loc] == 0:
                continue
            w = _pile_writes(int(x[k, cid]), names)
            ident = tuple(int(v) if i not in (cnt, *(col[c] for c in w)) else None for i, v in enumerate(x[k]))
            ident += tuple(int(v) for v in (xb[k] if xb is not None else ()))
            vals = tuple(int(x[k, col[c]]) if c in w else None for c in CORRECTED_COLUMNS)
            out += [(ident, vals)] * int(x[k, cnt])
        return out

    ca, cb_ = copies(a, ab), copies(b, bb)
    if Counter(i for i, _ in ca) != Counter(i for i, _ in cb_):
        return None, []
    changes = []
    for ident in sorted(set(i for i, _ in ca), key=repr):
        old = Counter(v for i, v in ca if i == ident)
        new = Counter(v for i, v in cb_ if i == ident)
        same = old & new
        for x, y in zip(sorted((old - same).elements(), key=repr), sorted((new - same).elements(), key=repr)):
            card, pile = names[ident[cid] - 1], schema.enums["loc"][ident[loc]]
            changes += [(card, pile, c) for c, u, v in zip(CORRECTED_COLUMNS, x, y) if u != v]
    return start, changes


def corrected_cells(wide_at: dict[str, np.ndarray], replayed: dict[str, np.ndarray], schema) -> dict[str, np.ndarray]:
    """The cells the refreshed card values correct (`CORRECTED_COLUMNS`' note), between recorded rows widened
    (``wide_at``) and the same rows replayed: ``{"cards": bool [R, rows, columns], "hand_dmg": bool [R, 10, 6],
    "next_hand": bool [R, 16]}``, True where a cell is corrected (all False for a table either side lacks); with the
    piles (`PILE_LOCS`' note) also ``"pile_part"`` bool [R, rows] (the rows of a pile part, compared as multisets; left
    out of the cell-by-cell equality of ``cards`` and `CARD_ROW_TABLES` where its row's piles moved), ``"pile_rows"`` bool
    [R] (a row whose piles the refresh moved) and ``"pile_changes"`` a ``(row, card, pile, column)`` per copy and column
    moved."""
    import sts_env

    out = {t: np.zeros(np.shape(replayed[t]) if t in replayed else (0,), dtype=bool)
           for t in ("cards", "hand_dmg", *DERIVED_FROM_CARDS)}
    n = len(replayed["cards"]) if "cards" in replayed else 0
    out.update(pile_part=np.zeros(np.shape(replayed["cards"])[:2] if n else (0, 0), dtype=bool),
               pile_rows=np.zeros(n, dtype=bool), pile_changes=[])
    if "cards" not in wide_at or "cards" not in replayed:
        return out
    names = sts_env.vocab_names()["card"]
    a, b = np.asarray(wide_at["cards"]), np.asarray(replayed["cards"])
    cols = [schema.col("cards", c) for c in CORRECTED_COLUMNS]
    rest = np.ones(a.shape[-1], dtype=bool)
    rest[cols] = False
    place = (a[..., rest] == b[..., rest]).all(-1)
    if "cards_b" in wide_at and "cards_b" in replayed:
        place &= (np.asarray(wide_at["cards_b"]) == np.asarray(replayed["cards_b"])).all(-1)
    place &= np.isin(a[..., schema.col("cards", "loc")], [schema.code("loc", loc) for loc in CORRECTED_LOCS
                                                          if loc not in PILE_LOCS])
    card = a[..., schema.col("cards", "card_id")]
    cells = np.zeros(a.shape, dtype=bool)
    for name, c in zip(CORRECTED_COLUMNS, cols):
        writes = (np.isin(card, [names.index(n) + 1 for n in REFRESH_WRITERS[name]]) if name in REFRESH_WRITERS else True)
        cells[..., c] = place & writes & (a[..., c] != b[..., c])
    out["cards"] = cells
    if "hand_dmg" in wide_at and "hand_dmg" in replayed:
        hd = np.asarray(replayed["hand_dmg"])
        base = cells[:, :hd.shape[1], schema.col("cards", "base_damage")]
        out["hand_dmg"] = (np.asarray(wide_at["hand_dmg"]) != hd) & base[..., None]
    # The rows whose hand (rows 0 to 9, `hand_dmg`'s) holds a corrected base: their sampled next hands move with it.
    bases = [schema.col("cards", "base_damage"), schema.col("cards", "base_block")]
    moved = cells[:, :schema["hand_dmg"].shape[0]][..., bases].reshape(len(cells), -1).any(1)
    # The piles: each row's pile part compared as multisets; the sampled next hands draw from the draw pile's shown
    # groups, so they move with any change of the piles.
    ab = np.asarray(wide_at["cards_b"]) if "cards_b" in wide_at and "cards_b" in replayed else None
    bb = np.asarray(replayed["cards_b"]) if ab is not None else None
    for r in range(n):
        start, changes = _pile_changes(a[r], None if ab is None else ab[r], b[r], None if bb is None else bb[r], schema, names)
        if start is not None:
            out["pile_part"][r, start:] = True
            out["pile_rows"][r] = bool(changes)
            out["pile_changes"] += [(r, *c) for c in changes]
    moved = moved | out["pile_rows"]
    for t in DERIVED_FROM_CARDS:
        if t in wide_at and t in replayed:
            ne = np.asarray(wide_at[t]) != np.asarray(replayed[t])
            out[t] = ne & moved.reshape(-1, *([1] * (ne.ndim - 1)))
    return out


def corrected_counts(cells: dict[str, np.ndarray], wide_at: dict[str, np.ndarray], schema, source=None) -> dict:
    """`corrected_cells`' cells counted: ``{"cells", "rows", "games", "by": {"card context column": n}}``, the context
    the row's ``loc`` (``hand_dmg``'s cells under the context ``hover`` and the column ``hand_dmg``), ``games`` the
    distinct ``source`` values of the rows that hold one (None without ``source``)."""
    import sts_env

    names = sts_env.vocab_names()["card"]
    cards = np.asarray(wide_at["cards"]) if "cards" in wide_at else None
    by: dict[str, int] = {}
    if cards is not None and cells["cards"].any():
        cid, loc = schema.col("cards", "card_id"), schema.col("cards", "loc")
        col_names = {c.offset: c.name for c in schema["cards"].columns}
        for r, k, c in zip(*np.nonzero(cells["cards"])):
            card = names[int(cards[r, k, cid]) - 1]
            key = f"{card} / {schema.enums['loc'][int(cards[r, k, loc])]} / {col_names[c]}"
            by[key] = by.get(key, 0) + 1
    if cards is not None and cells["hand_dmg"].any():
        cid = schema.col("cards", "card_id")
        for r, h, _t in zip(*np.nonzero(cells["hand_dmg"])):
            key = f"{names[int(cards[r, h, cid]) - 1]} / hover / hand_dmg"
            by[key] = by.get(key, 0) + 1
    for t in DERIVED_FROM_CARDS:
        if t in cells and cells[t].any():
            by[f"(derived) / {t} / {t}"] = int(cells[t].sum())
    for _r, card, pile, column in cells.get("pile_changes", ()):
        key = f"{card} / {pile} / {column}"
        by[key] = by.get(key, 0) + 1
    rows = cells["cards"].reshape(len(cells["cards"]), -1).any(1) if cells["cards"].size else np.zeros(0, dtype=bool)
    for t in ("hand_dmg", *DERIVED_FROM_CARDS):
        if t in cells and cells[t].size:
            rows = rows | cells[t].reshape(len(cells[t]), -1).any(1)
    if len(cells.get("pile_rows", ())):
        rows = rows | cells["pile_rows"]
    games = None if source is None else len(set(np.asarray(source)[rows].tolist()))
    return {"cells": int(sum(by.values())), "rows": int(rows.sum()), "games": games, "by": dict(sorted(by.items())),
            "row_mask": rows}


def replay_differences(wide: dict[str, np.ndarray], replayed: dict[str, np.ndarray], at: np.ndarray, schema, read: list[str]
                       ) -> tuple[list[str], list[str], int, np.ndarray]:
    """The widened rows ``wide[at]`` against the replayed rows, outside the three exclusions (`REPLAY_EXCLUDED`), on
    the rows `toolbox_rows` names the select opener's two columns (`TOOLBOX_COLUMNS`), and the cells the refreshed card
    values correct (`corrected_cells`): ``(differences, other, moved, toolbox)``: the differences in the tables the agent
    reads (``read``; empty: the widening is the env's row), those in the other tables both hold (reported, not part of
    the verdict), the number of rows whose ``last_card_type`` the replay wrote (where the two differ by design), and the
    Toolbox rows (a bool per replayed row)."""
    lct = schema.col("scalars", "last_card_type")
    toolbox = toolbox_rows({"scalars": wide["scalars"][at]}, replayed, schema)
    corrected = corrected_cells({t: wide[t][at] for t in ("cards", "cards_b", "hand_dmg", *DERIVED_FROM_CARDS) if t in wide},
                                replayed, schema)
    opener = [schema.col(*c.split(".")) for c in TOOLBOX_COLUMNS]
    names = {c.offset: c.name for c in schema["scalars"].columns}
    diffs, other = [], []
    for t in schema.obs_tables:
        if t in DERIVED_TABLES or t in LATER_TABLES or t not in wide or t not in replayed:
            continue
        a, b = wide[t][at], replayed[t]
        ne = (a != b).reshape(len(at), -1)
        if t == "scalars":
            ne[:, lct] = False
            ne[np.ix_(toolbox, opener)] = False
            later = [c.offset for c in schema["scalars"].columns if c.name in LATER_SCALARS]
            ne[:, later] = False  # (schema 2.1's columns: `LATER_SCALARS`)
        if t in LATER_COLUMNS:  # (schema 2.2's appended columns: `LATER_COLUMNS`; `ne` is [rows, table rows x columns])
            off = [c.offset for c in schema[t].columns if c.name in LATER_COLUMNS[t]]
            ne.reshape(len(at), -1, schema[t].shape[-1])[:, :, off] = False
        if t in corrected and corrected[t].size:
            ne &= ~corrected[t].reshape(len(at), -1)
        if t in ("cards", *CARD_ROW_TABLES) and corrected["pile_part"].size:
            # Only where the row's piles moved (`PILE_LOCS`' note): elsewhere the pile part is compared cell by cell.
            moved_part = corrected["pile_part"] & corrected["pile_rows"][:, None]
            ne &= ~np.repeat(moved_part, ne.shape[1] // moved_part.shape[1], axis=1)
        if not ne.any():
            continue
        rows_bad = np.flatnonzero(ne.any(1))
        cols_bad = sorted(set(np.nonzero(ne)[1].tolist()))
        where = (f"columns {[names.get(c, c) for c in cols_bad[:8]]}" if t == "scalars" else f"{len(cols_bad)} entries of the table")
        (diffs if t in read else other).append(f"{t}: {len(rows_bad)} rows differ ({where}); the first at file rows "
                                               f"{at[rows_bad[:5]].tolist()}")
    return diffs, other, int((replayed["scalars"][:, lct] != wide["scalars"][at][:, lct]).sum()), toolbox


def appended_id_reads(feat, obs: dict, vocab: dict[str, list[str]], limit: int = 12) -> list[str]:
    """**The id-range assert** (README 3.2): every read of an identity table's row past the pre-port ids in ``obs`` (a
    batch of the featurizer's tables, torch), a line each naming the row of the batch, the token type, the table and the
    id; empty when no row indexes one, which is what makes the redrawn rows unreachable from a reference. Read from the
    featurizer's own bags (every row a token sums), so every column that reads those tables is covered: the piles, the
    powers and the cards they hold, the relics, the potions, the options' entities, the select's opener."""
    import torch

    rows = feat.rows
    bad_bags = [t for t in getattr(feat, "bag_tables", ()) if t in IDENTITY_TABLES]
    if bad_bags:
        raise MigrationError(f"migrate_switch: a ROOM bag reads the identity table {bad_bags}: the id-range assert does not cover it")
    with torch.no_grad():
        bags = feat(obs)
    out = []
    for table, voc in IDENTITY_TABLES.items():
        if table not in rows.cat:
            continue
        lo, hi = rows.cat_base[table] + PRE_PORT_IDS[voc] + 1, rows.cat_base[table] + rows.cat[table]
        for kind, idx in bags.idx.items():
            hit = ((idx >= lo) & (idx < hi)).nonzero()
            b = bags.b[bags.slices[kind]]
            for r, k in hit.tolist():
                i = int(idx[r, k]) - rows.cat_base[table]
                name = vocab[voc][i - 1] if i - 1 < len(vocab[voc]) else "past the vocabulary"
                out.append(f"row {int(b[r])}: a {kind} token reads {table}[{i}] ({name}), an id the port appended (the pre-port "
                           f"{voc} ids end at {PRE_PORT_IDS[voc]})")
    return out[:limit] + ([f"... and {len(out) - limit} more"] if len(out) > limit else [])


# ---- compare (README 3.2: T1 on the fixture, T2 on a real network) -------------------------------------------------
def _load_migrated(path: str):
    """A migrated file's network as ``record`` loads a pre-switch one: ``(family, agent, tables, net)``, the padded
    layout, float32, the deduplication off, eval mode."""
    ck = load_ckpt(path)
    fmt, _, _ = recognise(ck, path, strict=False)
    if "migrated_from" not in ck:
        why = pre_switch_refusal(ck, path)
        raise MigrationError(f"migrate_switch compare: {why or path + ' holds no migrated_from: not a file `migrate` wrote'}")
    record_of = ck["migrated_from"]
    del ck
    if fmt.family == "w":
        agent, tables, _schema, net, _used = _w_like(path, None)
    else:
        agent, tables, _schema, net = _policy(path)
    agent.amp = False
    if hasattr(agent, "use_layout"):
        agent.use_layout("padded")
    agent.encoder.dedup = False
    agent.eval()
    return fmt, agent, list(tables), net, record_of


def _outputs(agent, names: list[str], net, rows: dict[str, np.ndarray], batch: int = 64) -> dict[str, np.ndarray]:
    """``record``'s outputs of ``agent`` (and of ``net``, a W-like file's `wnet.WNet`) on ``rows`` (``{table: [N, ...]}``)."""
    import torch

    from . import export_numpy

    n = len(rows["mask"])
    items = [{"obs": {t: rows[t][i] for t in names}} for i in range(n)]
    out = export_numpy.reference(agent, names, items, batch=batch)
    if net is not None:
        wv = np.zeros(n, dtype=np.float32)
        with torch.no_grad():
            for i, it in enumerate(items):
                wv[i] = float(net({k: torch.from_numpy(np.ascontiguousarray(it["obs"][k][None])) for k in net.tables})[0])
        out["value_wnet"] = wv
    out["greedy"] = np.asarray([export_numpy.greedy_action(torch.from_numpy(r)) for r in out["logits"]], dtype=np.int64)
    return out


def head_lines(got: dict, want: dict, bounds: dict | None = None, skip: tuple[str, ...] = ()) -> tuple[list[str], dict]:
    """Per output head of ``want`` (`FLOAT_OUTPUTS`): whether it is equal bit for bit, the largest absolute difference
    (``logits`` over the legal actions) and the row (and action) it is at, against its bound when ``bounds`` gives one;
    then the greedy action. ``(lines, {head: (exact, max, row)})``."""
    legal = want["logits"] > -1e8
    lines, stats = [], {}
    for k in FLOAT_OUTPUTS:
        if k not in want or k not in got or k in skip:
            continue
        a, b = np.asarray(got[k], dtype=np.float64), np.asarray(want[k], dtype=np.float64)
        d = np.abs(a - b)
        if k.startswith("logits"):
            d = np.where(legal, d, 0.0)
        nan = int(np.isnan(d).sum())
        flat = int(np.nanargmax(d)) if d.size and nan < d.size else 0
        row = flat // d.shape[1] if d.ndim == 2 else flat
        worst = float("nan") if nan else (float(d.reshape(-1)[flat]) if d.size else 0.0)
        exact = bool(np.array_equal(got[k], want[k]))
        stats[k] = (exact, worst, row)
        where = f"row {row}" + (f", action {flat % d.shape[1]}" if d.ndim == 2 else "")
        text = "exact (bit for bit)" if exact else f"max |difference| {worst:.3g} at {where}" + (f"; {nan} NaN" if nan else "")
        if bounds is not None and not exact:
            text += f"; bound {bounds[k]:g}: {'within' if worst <= bounds[k] else 'BEYOND'}"
        lines.append(f"    {k:<14} {text}")
    if "greedy" in want and "greedy" in got:
        ne = np.flatnonzero(np.asarray(got["greedy"]) != np.asarray(want["greedy"]))
        stats["greedy"] = (len(ne) == 0, float(len(ne)), int(ne[0]) if len(ne) else -1)
        lines.append(f"    {'greedy':<14} " + ("equal on every row" if len(ne) == 0 else
                                                f"DIFFERS on {len(ne)} rows (the first: {ne[:8].tolist()})"))
    return lines, stats


def compare(ref: str, migrated: str, rows: str, bound: dict | float | None = None, replay: bool = True, dedup_on: bool = True,
            dedup_bound: dict | float | None = None, config_from: str | None = None, out: str | None = None,
            echo: bool = False) -> dict:
    """``compare`` (module docs): a migrated network against the reference recorded from its source before the switch.
    ``{"ok", "function_ok", "lines", "match", "heads", "replay", "dedup_on"}``; ``lines`` is the printed report, each line
    printed as its step completes when ``echo`` (the command line). The steps, in this order: the files' checks and the
    id-range assert (MigrationError: MIGRATED is not the migration of REF's checkpoint, the rows are not REF's, or a row
    reads an appended id); **the replay check** first (the one step never run on a real export's whole episodes: an
    error in it is caught and reported on its own line, and fails the run, but the passes below still run); the pass with
    the deduplication off and **the function verdict** (`match`: exact on the reference's identity, else ``bound``:
    None: no tolerance, so on another identity nothing is judged: the result's ``status`` is "rerecord" and the lines
    say to record the reference again here; `REF_BOUND` for the fixture's small networks; `TOLERANCE` on purpose; the
    greedy action equal on every row); the pass with the deduplication on, **a REPORT, never a verdict** (each head's largest
    difference against ``dedup_bound``, default `DEDUP_REPORT_BOUND`: ``within`` / ``beyond``; its order noise says
    nothing about function preservation: the review's finding 1, W4-Q1); the network on the replayed rows. ``ok``, the
    exit code: the function verdict and the replay check."""
    import torch
    import sts_env

    lines: list[str] = []

    def say(line: str) -> None:
        lines.append(line)
        if echo:
            print(line, flush=True)

    with np.load(ref, allow_pickle=False) as z:
        want = {k: z[k] for k in z.files if k != "meta"}
        want_meta = json.loads(str(z["meta"]))
    fmt, agent, tables, net, record_of = _load_migrated(migrated)
    if record_of.get("sha256") != want_meta["checkpoint"]["sha256"]:
        raise MigrationError(f"migrate_switch compare: {migrated} was migrated from sha256 {record_of.get('sha256')}, and {ref} is the "
                             f"reference of {want_meta['checkpoint']['file']}, sha256 {want_meta['checkpoint']['sha256']}: not the "
                             "same network")
    if sha256(rows) != want_meta["rows"]["sha256"]:
        raise MigrationError(f"migrate_switch compare: {rows} (sha256 {sha256(rows)[:16]}) is not the rows file the reference was "
                             f"recorded on ({want_meta['rows']['file']}, sha256 {want_meta['rows']['sha256'][:16]})")
    say(f"compare {migrated} (format {fmt.name}; migrated from sha256 {record_of.get('sha256', '?')[:16]}, {record_of.get('script')}) "
        f"against {ref} (recorded at commit {(want_meta.get('source') or {}).get('commit')})")
    names = list(dict.fromkeys(tables + ["mask"]))
    schema = sts_env.VecEnv(1, num_threads=1).schema()
    src, rows_meta = load_rows(Path(rows), [t for t in names if t != "orbs" and t not in LATER_TABLES])  # (`widen` writes those)
    wide = widen({k[4:]: v for k, v in src.items() if k.startswith("obs.")}, schema)
    n = len(wide["mask"])
    # The id-range assert, before any comparison: no row reads an appended id's row (they are redrawn).
    reads = []
    for s in range(0, n, 256):
        part = appended_id_reads(agent.featurizer, {t: torch.from_numpy(np.ascontiguousarray(wide[t][s:s + 256])) for t in names},
                                 sts_env.vocab_names())
        reads += [f"file rows {s}-{min(s + 256, n) - 1}, {line}" for line in part]
    if reads:
        raise MigrationError("migrate_switch compare: the id-range assert fails: the rows read identity rows the migration "
                             "redrew, so they are not an Ironclad's of before the port and no reference holds for them:\n  "
                             + "\n  ".join(reads[:12]))
    say(f"  rows: {n} of {Path(rows).name}, widened to schema {'.'.join(map(str, schema.version))}; the id-range assert "
        f"passes (no row reads an id past the pre-port {PRE_PORT_IDS})")
    mach = machine()
    got_meta = {"machine": mach, "torch": torch.__version__}
    wm = want_meta.get("machine") or {}
    say(f"  identity: reference {wm.get('capability')}, {wm.get('threads')} thread(s), {wm.get('cpu')}, torch "
        f"{want_meta.get('torch')}; now {mach['capability']}, {mach['threads']} thread(s), {mach['cpu']}, torch {torch.__version__}")
    res: dict = {"rows": n, "replay": None, "dedup_on": None, "status": None}
    # Another identity (`IDENTITY` and torch's version): not judged by a tolerance unless one is given (`TOLERANCE`'s note).
    differs = {k: [wm.get(k), mach.get(k)] for k in IDENTITY if wm.get(k) != mach.get(k)}
    if want_meta.get("torch") != torch.__version__:
        differs["torch"] = [want_meta.get("torch"), torch.__version__]
    if differs and bound is None:
        src_rec = want_meta.get("source") or {}
        what = "; ".join(f"{k}: reference {x}, now {y}" for k, (x, y) in differs.items())
        say(f"  ANOTHER IDENTITY ({what}): the outputs' last bits depend on these, and a tolerance cannot tell order noise "
            "(up to 3.6e-5 on a real network) from a small migration bug, so this run is not judged against this reference.")
        say(f"    Record the reference again on this machine, at one thread under torch {torch.__version__}, at its pinned "
            f"pre-switch commit {src_rec.get('commit')} (the reference's meta.source; dirty {src_rec.get('dirty')}), from "
            f"the original checkpoint {want_meta['checkpoint']['file']} (sha256 {want_meta['checkpoint']['sha256'][:16]}) "
            f"and the same rows file: `python -m sts_train.migrate_switch record --ckpt <the original> --rows "
            f"{want_meta['rows']['file']} --out <REF.npz>`; then compare again here. (--tolerance judges within a bound "
            f"instead, {TOLERANCE:g} for logits and values: only on purpose.)")
        say(f"  VERDICT: NOT JUDGED (another identity: record the reference again here; exit {RERECORD_EXIT})")
        res.update(ok=False, function_ok=None, status="rerecord", identity_differs=differs, lines=lines)
        return res
    # 1. The replay check's env part, first: the env replays the episodes (no network pass).
    replayed, at, toolbox, corrected, replay_ok = None, np.zeros(0, dtype=np.int64), None, None, True
    if replay:
        try:
            base = replay_base_config(load_ckpt(config_from)) if config_from is not None else None
            fallback = replay_base_config(load_ckpt(migrated)) if fmt.family == "policy" else None
            replayed, at, notes = replay_rows(src, rows_meta, schema, base, fallback)
        except (MigrationError, Exception) as e:  # noqa: BLE001  (MigrationError is a SystemExit: caught by name)
            why = str(e) if isinstance(e, SystemExit) else f"{type(e).__name__}: {e}"
            say(f"  the replay check: FAILED before any network pass: {why}")
            say("    (the passes below run all the same; the run fails on this line. Send it back; a missing config is given with "
                "--replay-config-from CKPT, the checkpoint whose export made the rows)")
            res["replay"] = {"ok": False, "error": why}
            replay_ok = False
        else:
            say(f"  the replay check: {len(at)} of {n} rows carry a step")
            for note in notes:
                say(f"    {note}")
            if len(at):
                diffs, other, moved, toolbox = replay_differences(wide, replayed, at, schema, names)
                wide_at = {t: wide[t][at] for t in ("cards", "cards_b", "hand_dmg", *DERIVED_FROM_CARDS) if t in wide}
                counted = corrected_counts(corrected_cells(wide_at, replayed, schema), wide_at, schema,
                                           np.asarray(src["source"])[at])
                corrected = counted.pop("row_mask")
                say(f"    the widened rows against the replayed rows, outside {list(REPLAY_EXCLUDED)}"
                    + (f" and Toolbox's opener on {int(toolbox.sum())} rows" if toolbox.any() else "") + ": "
                    + ("equal in every table the network reads" if not diffs else "DIFFER"))
                for d in diffs:
                    say(f"      {d}")
                for d in other:
                    say(f"      (a table the network does not read) {d}")
                say(f"    scalars.last_card_type: the replay wrote it at {moved} rows (the widening writes 0: E_lasttype is zero "
                    "at the migration, so the outputs must not move)")
                say(f"    {' and '.join(TOOLBOX_COLUMNS)}: the replay names Toolbox as the select's opener at {int(toolbox.sum())} "
                    "rows where the recorded row names none (schema 2.0 shows Toolbox's choice; 1.26 showed none): left out "
                    "of the equality there, and the outputs on those rows reported apart, without a verdict")
                say(f"    the refreshed card values (the user's decision of 2026-11-23: the stale card values corrected in place): "
                    f"{counted['cells']} cells on {counted['rows']} rows of {counted['games']} games left out of the equality (the "
                    f"{' and '.join(CORRECTED_LOCS)} rows' {', '.join(CORRECTED_COLUMNS)} hold what the card's own applyPowers gives "
                    "now, where 1.26 held the cache of its last refresh, and hand_dmg is the hover on the refreshed card; the outputs "
                    "on those rows reported apart, without a verdict)" + (": by card, context and column" if counted["by"] else ""))
                for key, v in counted["by"].items():
                    say(f"      {key}: {v}")
                res["replay"] = {"ok": not diffs, "rows": int(len(at)), "differences": diffs, "other": other,
                                 "last_card_type_rows": moved, "toolbox_rows": int(toolbox.sum()), "corrected": counted,
                                 "error": None}
                replay_ok = not diffs
            else:
                res["replay"] = {"ok": True, "rows": 0, "error": None}
    else:
        say("  the replay check: not run (--no-replay)")
    # 2. The pass with the deduplication off: the function verdict.
    batch = int((want_meta.get("settings") or {}).get("batch", 64))
    got = _outputs(agent, names, net, wide, batch)
    got["kind"] = wide["scalars"][:, schema.col("scalars", "decision_kind")].astype(np.int64)
    r = match(got, got_meta, want, want_meta, bound)
    same = not differs
    bounds = None if same else (dict(bound) if isinstance(bound, dict) else {k: float(bound) for k in FLOAT_OUTPUTS})
    head, stats = head_lines(got, want, bounds)
    greedy_ok = stats.get("greedy", (True,))[0]
    inside = same or all(r["max_abs_diff"][k] <= bounds[k] for k in r["max_abs_diff"])  # (a NaN is beyond: NaN <= b is False)
    function_ok = bool((r["exact"] if same else (r["exact"] or inside)) and greedy_ok)
    say("  the deduplication off (the reference's setting), the widened rows: " + r["verdict"]
        + (" [the same CPU, capability, thread count and torch: exact is required]" if same else
           f" [another identity ({', '.join(differs)}): judged within the given tolerance, "
           f"{'within' if inside else 'BEYOND'} it]"))
    for h in head:
        say(h)
    say(f"  FUNCTION: {'PASS' if function_ok else 'FAIL'} (function preservation: the deduplication off on the widened rows, the "
        "greedy action on every row; with the replay check, what sets the exit code)")
    res.update(match=r, heads=stats, function_ok=function_ok, identity_differs=differs)
    # 3. The pass with the deduplication on: a report.
    if dedup_on:
        db = ({k: DEDUP_REPORT_BOUND for k in FLOAT_OUTPUTS} if dedup_bound is None else
              (dedup_bound if isinstance(dedup_bound, dict) else {k: float(dedup_bound) for k in FLOAT_OUTPUTS}))
        agent.encoder.dedup = True
        got_on = _outputs(agent, names, net, wide, batch)
        agent.encoder.dedup = False
        head_on, stats_on = head_lines(got_on, want, db)
        inside = all(s[0] or s[1] <= db[k] for k, s in stats_on.items() if k != "greedy") and stats_on.get("greedy", (True,))[0]
        say(f"  REPORT, the deduplication on (the passes' setting; not a verdict, never fails the run; bound "
            f"{sorted(set(db.values()))[0] if len(set(db.values())) == 1 else db} on every head and the greedy action): "
            f"{'within' if inside else 'beyond'}")
        for h in head_on:
            say(h)
        res["dedup_on"] = {"ok": inside, "report": "within" if inside else "beyond", "heads": stats_on, "bound": db}
    # 4. The network on the replayed rows: its outputs on the widened rows, bit for bit (one process).
    if replayed is not None and len(at):
        # (The tables of a later schema empty, as the widening writes them: the migrated network attends to none of their
        # tokens, but a longer sequence rounds its sums elsewhere, and this pass is held to the bit.)
        got_re = _outputs(agent, names, net, {t: np.zeros_like(replayed[t]) if t in LATER_TABLES else replayed[t] for t in names}, batch)
        sub = {k: (v[at] if isinstance(v, np.ndarray) and v.shape[:1] == (n,) else v) for k, v in got.items()}
        keep = lambda d, m: {k: (v[m] if isinstance(v, np.ndarray) and v.shape[:1] == (len(at),) else v)  # noqa: E731
                             for k, v in d.items()}
        apart = toolbox | corrected
        head_re, stats_re = head_lines(keep(got_re, ~apart), keep(sub, ~apart), None, skip=("logits_batched",))
        same_out = all(s[0] for s in stats_re.values())
        say("  the network on the replayed rows against itself on the widened rows (one process, bit for bit"
            + (", the Toolbox rows apart" if toolbox.any() else "")
            + (", the rows with a corrected card value apart" if corrected.any() else "") + "): "
            + ("exact" if same_out else "NOT EXACT"))
        for h in head_re:
            say("  " + h)
        stats_tb = None
        if toolbox.any():
            head_tb, stats_tb = head_lines(keep(got_re, toolbox), keep(sub, toolbox), None, skip=("logits_batched",))
            say(f"    on the {int(toolbox.sum())} Toolbox rows (reported, not judged: they read E_selkind[RELIC] and "
                "E_relic[Toolbox] now; the paired readouts are the evidence that it is harmless):")
            for h in head_tb:
                say("  " + h)
        stats_c = None
        if corrected.any():
            got_c, want_c = keep(got_re, corrected), keep(sub, corrected)
            head_c, stats_c = head_lines(got_c, want_c, None, skip=("logits_batched",))
            say(f"    on the {int(corrected.sum())} rows with a corrected card value (reported, not judged: they read the refreshed "
                "values now; the W and V heads among them, for the training session's condition 3):")
            for h in head_c:
                say("  " + h)
            legal = want_c["logits"] > -1e8
            means = {k: float(np.abs(np.where(legal, got_c[k] - want_c[k], 0.0)).sum() / max(int(legal.sum()), 1))
                     if k == "logits" else float(np.abs(np.asarray(got_c[k], np.float64) - want_c[k]).mean())
                     for k in FLOAT_OUTPUTS if k in got_c and k in want_c and k != "logits_batched"}
            say("      mean |difference| there: " + ", ".join(f"{k} {v:.3g}" for k, v in means.items()))
            stats_c = {"heads": stats_c, "mean_abs": means, "rows": int(corrected.sum())}
        res["replay"].update(ok=res["replay"]["ok"] and same_out, heads=stats_re, toolbox_heads=stats_tb,
                             corrected_heads=stats_c)
        replay_ok = replay_ok and same_out
    if replay:
        say(f"  REPLAY CHECK: {'PASS' if replay_ok else 'FAIL'}")
    ok = function_ok and replay_ok
    say(f"  VERDICT: {'PASS' if ok else 'FAIL'} (the function verdict and the replay check; the deduplicated pass is a report)")
    res.update(ok=bool(ok), lines=lines)
    if out:
        save_npz(out, {**{k: v for k, v in got.items()}, "meta": np.asarray(json.dumps({"compare": MIGRATION, "ok": bool(ok),
                 "function_ok": function_ok, "verdict": r["verdict"], "machine": mach, "torch": torch.__version__,
                 "reference": Path(ref).name, "migrated": Path(migrated).name, "migrated_sha256": sha256(migrated)},
                 sort_keys=True))})
    return res


# ---- the command line ----------------------------------------------------------------------------------------------
def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(
        prog="python -m sts_train.migrate_switch",
        description="The switch's migration tool (schema 1.26 to 2.0, encoder draft 15 to 16; docs/research/2026-11-22-"
                    "multichar/switch/README.md section 3). Before the switch: inspect, record (a kept network's outputs on "
                    "recorded observations: the reference), fixture. After it: migrate --list, migrate, compare.",
        epilog="Formats recognised (by their top-level keys):\n" + formats_text(),
        formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    i = sub.add_parser("inspect", help="print a checkpoint's top-level keys, tensors and shapes and its format; computes nothing",
                       description="Loads each file on the CPU (memory-mapped) and prints: its sha256 and size; the format "
                                   "recognised, or why none is; every top-level key with its type (small values in full); "
                                   "each optimizer state's size; every tensor of its state dicts (model, whead) with shape "
                                   "and dtype. Send the listing back when a real file surprises the recorder.")
    i.add_argument("ckpts", nargs="+", metavar="CKPT")
    r = sub.add_parser("record", help="record a checkpoint's outputs on a rows file (REF.npz)",
                       description="For a checkpoint of any recognised format and a rows file (an export's parity.npz), "
                                   "writes REF.npz: logits, logits_batched, value, tokens, greedy (and value_v, value_w with "
                                   "two stacks) for every row; value_wnet too for a W-like file; kind, source, step from the "
                                   "rows; meta (JSON): the checkpoint's and the rows' sha256, the format, the schema pair of "
                                   "the checkpoint and of the env, the commit. CPU, float32, padded layout, deduplication "
                                   "off. Refuses a checkpoint whose format it does not recognise, naming the formats, and "
                                   "one that lacks a tensor of eval.LATE_KEYS (a reference that could not be reproduced).")
    r.add_argument("--ckpt", required=True, help="the checkpoint file")
    r.add_argument("--rows", required=True, help="the observations: an export's parity.npz (obs.<table> arrays)")
    r.add_argument("--out", required=True, help="the output file (REF.npz)")
    r.add_argument("--schema-from", default=None, metavar="CKPT",
                   help="W-like files only: build the network on this policy-like checkpoint's schema (its schema_raw: the "
                        "W fit's init checkpoint); default the env's")
    r.add_argument("--torch-threads", type=int, default=1,
                   help="torch CPU threads (default 1). The thread count and the CPU's kernel level are part of a "
                        "reference's identity (its last bits): record every network, and compare later, on one host at one "
                        "thread count")
    f = sub.add_parser("fixture", help="build the switch's test fixture (small networks, four episodes' rows, references)",
                       description="At a pre-switch commit only: writes networks.npz, fixture.json, rows.npz and ref/*.npz "
                                   "into OUT (the tests' copy: python/sts_train/tests/data/switch).")
    f.add_argument("--out", required=True)
    f.add_argument("--torch-threads", type=int, default=1, help="torch CPU threads (default 1: tiny networks)")
    m = sub.add_parser("migrate", help="migrate a pre-switch checkpoint to schema 2.0 / encoder draft 16 (--list: the dry run)",
                       description="At the switch's commit or after it. `migrate --list IN` prints what would happen to every "
                                   "top-level key (migrated by name / carried / rewritten / dropped / unknown: carried) and to "
                                   "every tensor of the model (old shape, new shape, the rule), writes nothing, and exits 1 on "
                                   "anything it would refuse: run it first and send the text back if a key is unknown or a "
                                   "line says REFUSED. `migrate IN OUT` writes the migrated file (never over IN, never over "
                                   "an existing file without --overwrite), with a migrated_from record (the source's sha256, "
                                   "the schema pairs, this script's version and commit, the redraw seed, the dropped keys), and "
                                   "appends `old sha256 -> new sha256` to migrate_switch.sha256.txt beside OUT. Every optimizer "
                                   "state is dropped. A file already migrated is refused.")
    m.add_argument("src", metavar="IN", help="the pre-switch checkpoint (any recognised format)")
    m.add_argument("dst", metavar="OUT", nargs="?", default=None, help="the migrated file to write (omit with --list)")
    m.add_argument("--list", action="store_true", help="the dry run: print the key table and the tensor table, write nothing")
    m.add_argument("--brief", action="store_true", help="fold the tensors copied under the same name and shape into one line")
    m.add_argument("--carry", action="append", default=[], metavar="KEY",
                   help="carry this unknown top-level key verbatim although it holds tensors (refused otherwise); repeatable")
    m.add_argument("--overwrite", action="store_true", help="replace an existing OUT (never IN)")
    c = sub.add_parser("compare", help="a migrated network against the reference recorded from its source before the switch",
                       description="Prints each step as it completes. (1) The replay check: the rows that carry a step "
                                   "replayed in this env must equal the reference's rows widened to the new layout outside "
                                   "scalars.last_card_type, counts and hashes, on the rows whose select Toolbox opened its "
                                   "two select-source columns, and the cells the refreshed card values correct (hand "
                                   "rows, hand_dmg: counted by card, context and column and printed); an error here is printed "
                                   "on its own line and fails the run, and "
                                   "the passes still run. (2) The migrated network on the widened rows (CPU, float32, padded, "
                                   "deduplication off): per output head whether it equals the reference, else the largest "
                                   "difference and its row; then FUNCTION: PASS or FAIL. Exact equality is required, and the "
                                   "greedy action equal on every row: compare on the host, at the thread count and under the "
                                   "torch the reference was recorded with. On another CPU model, capability, thread count or "
                                   "torch it does not judge: it says to record the reference again on this machine at its "
                                   "pinned pre-switch commit and exits 3, unless --tolerance (1e-4) or --fixture-bound "
                                   "(2e-6, the fixture's small networks) is given. (3) REPORT: the same "
                                   "pass with the deduplication on, each head's largest difference against 1e-4, within or "
                                   "beyond: a report, never a verdict. (4) The network on the replayed rows: its outputs on "
                                   "the widened rows, bit for bit (the Toolbox rows and the rows with a corrected card value "
                                   "printed apart, the latter's largest and mean differences per head). VERDICT: the function "
                                   "verdict and the replay check. Exits 1 on FAIL, 3 on another identity.")
    c.add_argument("ref", metavar="REF.npz", help="the reference `record` wrote before the switch")
    c.add_argument("migrated", metavar="MIGRATED", help="the file `migrate` wrote from the reference's checkpoint")
    c.add_argument("--rows", required=True, help="the rows file the reference was recorded on (its sha256 is checked)")
    c.add_argument("--replay-config-from", default=None, metavar="CKPT",
                   help="a policy-like checkpoint (migrated or not) whose env config the rows' whole episodes played under: the "
                        "one whose export made the rows. Default: the config the rows' meta records, else MIGRATED's own")
    c.add_argument("--no-replay", action="store_true", help="skip the replay check")
    c.add_argument("--no-dedup-on", action="store_true", help="skip the pass with the deduplication on")
    c.add_argument("--fixture-bound", action="store_true",
                   help="on another CPU model, capability, thread count or torch, judge within REF_BOUND (2e-6: the fixture's "
                        "small networks, T1's) instead of refusing to judge")
    c.add_argument("--tolerance", type=float, nargs="?", const=TOLERANCE, default=None, metavar="X",
                   help="on another CPU model, capability, thread count or torch, judge logits and values within X (alone: "
                        f"{TOLERANCE:g}) instead of refusing to judge (exit {RERECORD_EXIT}: record the reference again on "
                        "this machine). Only on purpose: such a tolerance cannot tell order noise from a small migration bug")
    c.add_argument("--out", default=None, metavar="FILE.npz", help="also write the migrated network's outputs (REF.npz's arrays)")
    c.add_argument("--torch-threads", type=int, default=None,
                   help="torch CPU threads (default: the reference's recorded count, so that the comparison is exact on its host)")
    return p.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.cmd == "inspect":
        for c in args.ckpts:
            print("\n".join(inspect_lines(c)), flush=True)
        return 0
    import torch

    if args.cmd == "migrate":
        if args.list and args.dst is not None:
            raise SystemExit("migrate_switch migrate: --list writes nothing: give IN alone")
        if not args.list and args.dst is None:
            raise SystemExit("migrate_switch migrate: give OUT, or --list for the dry run")
        rep = migrate(args.src, None if args.list else args.dst, tuple(args.carry), args.overwrite)
        print("\n".join(plan_lines(rep, args.brief)), flush=True)
        if args.list:
            return 1 if rep["refusals"] else 0
        print(f"migrate_switch migrate: {args.src} (sha256 {rep['sha256']}) -> {rep['dst']} (sha256 {rep['new_sha256']}); dropped "
              f"{rep['migrated_from']['dropped']}; the line is appended to {Path(rep['dst']).parent / SHA_TABLE}", flush=True)
        return 0
    if args.cmd == "compare":
        with np.load(args.ref, allow_pickle=False) as z:
            recorded = (json.loads(str(z["meta"])).get("machine") or {}).get("threads")
        torch.set_num_threads(args.torch_threads or recorded or 1)
        if args.fixture_bound and args.tolerance is not None:
            raise SystemExit("migrate_switch compare: --fixture-bound and --tolerance are two bounds: give one")
        bound = REF_BOUND if args.fixture_bound else args.tolerance
        res = compare(args.ref, args.migrated, args.rows, bound=bound, replay=not args.no_replay, dedup_on=not args.no_dedup_on,
                      config_from=args.replay_config_from, out=args.out, echo=True)
        return 0 if res["ok"] else (RERECORD_EXIT if res.get("status") == "rerecord" else 1)
    torch.set_num_threads(args.torch_threads)
    if args.cmd == "record":
        arrays, meta = record(args.ckpt, args.rows, args.out, args.schema_from)
        c = meta["checkpoint"]
        m = meta["machine"]
        print(f"migrate_switch record: {c['file']} ({c['format']}, sha256 {c['sha256'][:16]}) on {meta['rows']['n']} rows of "
              f"{meta['rows']['file']} ({meta['rows']['with_step']} rows carry a step; rows holding "
              + ", ".join(f"{c} {k}" for c, k in meta["rows"]["switch_cards"].items())
              + f", {meta['rows']['switch_cards_with_step']} of them with a step), sha256 {meta['rows']['sha256'][:16]}: "
              f"{', '.join(meta['outputs'])} -> {args.out}; env {meta['schema']['env']}, commit {meta['source'].get('commit')}; "
              f"{m['threads']} threads, CPU capability {m['capability']}, {m['cpu']}; the file holds all "
              f"{len(c['late_keys'])} of its tensors of eval.LATE_KEYS"
              + (f"; keys not in the table: {c['unlisted_keys']}" if c["unlisted_keys"] else "")
              + (f"; keys its format holds that it lacks: {c['missing_keys']}" if c["missing_keys"] else ""), flush=True)
        return 0
    spec = fixture(args.out)
    print(f"migrate_switch fixture: {args.out}: {spec['rows']['n']} rows, {len(spec['files'])} formats", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
