"""The networks `sts_bridge.launch` plays without ``--model``: one table, ``networks.json`` beside this module, read by launch
and by the release builder (``tools/release/make_public.py``, which writes the release's own copy of it).

Each entry of ``networks`` is one policy export and what goes with it (paths relative to the checkout's root):

- ``character``: the class it plays (its ``agent.json``'s own; the release builder and the tests hold the two equal);
- ``model``: the export's directory; ``w``, ``v`` (optional): the win-probability panel's two networks beside it
  (`sts_bridge.wtrack`: P(the run kills the Heart) at map screens, and at a fight's turns). Both are fits of one network's
  play: where an entry borrows another network's, ``w_note`` / ``v_note`` says whose on the launch line (the user's rule,
  2026-11-18), and an entry without them has no panel;
- ``model_r2``, ``w_r2``, ``v_r2`` (optional): the bucket's directory launch names when the export is missing;
- ``model_sha256``, ``w_sha256``, ``v_sha256``: the checkpoint it was exported from (one of `checkpoints`), which the release
  builder checks;
- ``caps`` (optional): the env's play caps the network plays under where its export's ``env_config`` has none
  (``invincible_turn_plays``, ``turn_card_plays``; `sts_bridge.shadow.env_config` "The play caps");
- ``search`` (optional): what its search plays (``--search full``, ``--search lite``: `SEARCHES`; `sts_bridge.search_torch`), all of
  it here, so another network is another entry: ``ckpt`` and ``w``, the file names of its policy's and its W's torch checkpoints;
  ``recipes``, each search's settings (a file of ``tools/release/files``, the release's ``models/torch``); ``time``, what each
  costs a run, as the launch line says it; ``r2``, the bucket's directory of the two files; ``sha256``, theirs (the release
  builder checks and publishes them). An entry without it plays without those searches;
- ``wins``: its Heart kills from Neow at A20, greedy, as the beta's README says them; ``about``: one line for people.

``default`` names each class's entry (``./self.play --character silent``; no ``--character``: the Ironclad's).
"""

from __future__ import annotations

import dataclasses
import json
import os
from dataclasses import dataclass
from pathlib import Path

FILE = Path(__file__).resolve().parent / "networks.json"
# The env's play caps (`sts_env.vec_env`'s docs): top-level keys of the env config, 0 or absent: off.
PLAY_CAPS = ("invincible_turn_plays", "turn_card_plays")
# The searches of the trainer's own code (``launch --search NAME``; `sts_bridge.search_torch`): the same player, each its recipe.
SEARCHES = ("full", "lite")


@dataclass(frozen=True)
class Network:
    """One entry of the table (module docs)."""

    name: str
    character: str
    model: str
    model_r2: str | None = None
    model_sha256: str | None = None
    w: str | None = None
    w_r2: str | None = None
    w_sha256: str | None = None
    w_note: str | None = None
    v: str | None = None
    v_r2: str | None = None
    v_sha256: str | None = None
    v_note: str | None = None
    caps: dict[str, int] | None = None
    search: dict | None = None
    wins: str | None = None
    about: str | None = None


@dataclass(frozen=True)
class Networks:
    """The table (module docs)."""

    entries: dict[str, Network]
    default: dict[str, str]

    def of_class(self, character: str) -> Network | None:
        """The class's default entry, or None: no network plays it yet."""
        name = self.default.get(character)
        return None if name is None else self.entries[name]

    def of(self, model: str | Path, root: Path) -> Network | None:
        """The entry whose export ``model`` is, or None: the same files as the entry's under ``root`` (links followed), or
        another export of its checkpoint (``model_sha256``)."""
        from .net import model_files, resolve_model

        def files(path) -> str:
            return os.path.realpath(model_files(path)[0])

        for n in self.entries.values():
            try:
                if files(resolve_model(root / n.model)) == files(model):
                    return n
            except FileNotFoundError:
                continue
        try:
            made = checkpoints(json.loads(model_files(model)[0].read_text()))
        except (OSError, ValueError):
            return None  # (unreadable: Net.load says why)
        return next((n for n in self.entries.values() if n.model_sha256 in made), None)

    def edit(self, name: str, **changes) -> "Networks":
        """This table with entry ``name``'s fields changed (the tests')."""
        return dataclasses.replace(self, entries={**self.entries, name: dataclasses.replace(self.entries[name], **changes)})


def checkpoints(meta: dict) -> set[str]:
    """The sha256 of every file an export's ``agent.json`` (``meta``) says it was made from: its checkpoint, the one that was
    migrated from, and for a win-probability network the fit's own file (its checkpoint is made at the export). Not the fit's ``init``, the
    network it started from: a W would then pass for that policy."""
    source = meta.get("source") or {}
    return {(d or {}).get("sha256") for d in (source, source.get("migrated_from"), meta.get("w_fit"))} - {None}


def with_caps(env_config: dict, caps: dict[str, int] | None) -> dict:
    """An export's ``env_config`` with its table entry's ``caps`` where it names none of its own (a 0 of its own: off)."""
    return {**(caps or {}), **env_config}


def parse(table: dict) -> Networks:
    """The table of ``networks.json``'s object. ValueError naming what is wrong: an unknown key or cap, a class's default of
    another class, a name that is no entry, a V without a W, a search without its files or recipes."""
    fields = {f.name for f in dataclasses.fields(Network)} - {"name"}
    entries = {}
    for name, e in table["networks"].items():
        unknown = sorted(set(e) - fields)
        if unknown or not e.get("character") or not e.get("model"):
            raise ValueError(f"networks.json: {name}: " + (f"unknown keys {unknown}" if unknown else "needs character and model"))
        if e.get("v") and not e.get("w"):
            raise ValueError(f"networks.json: {name}: a v without a w (the panel's points inside fights join its map screens')")
        caps = e.get("caps", {})
        if not isinstance(caps, dict) or not all(k in PLAY_CAPS and type(n) is int and n > 0 for k, n in caps.items()):
            raise ValueError(f"networks.json: {name}: caps {caps}: positive numbers for {', '.join(PLAY_CAPS)}")
        search = e.get("search")
        if search is not None and not (all(isinstance(search.get(k), str) for k in ("ckpt", "w"))
                                       and all(set(search.get(k) or ()) == set(SEARCHES) for k in ("recipes", "time"))):
            raise ValueError(f"networks.json: {name}: search needs ckpt, w, and recipes and time for each of {', '.join(SEARCHES)}")
        entries[name] = Network(name=name, **e)
    default = dict(table["default"])
    for character, name in default.items():
        if name not in entries or entries[name].character != character:
            raise ValueError(f"networks.json: the {character}'s default {name!r} is " + (
                "no entry" if name not in entries else f"the {entries[name].character}'s"))
    if "ironclad" not in default:
        raise ValueError("networks.json: no default for the ironclad")
    return Networks(entries, default)


def load(path: str | Path = FILE) -> Networks:
    """The table in ``path`` (`parse`)."""
    return parse(json.loads(Path(path).read_text(encoding="utf-8")))
