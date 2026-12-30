"""The win-probability display (``launch --w-model``, ``--v-model``; the user, 2026-11-16 and 2026-11-17): the predicted
probability that the run kills the Heart, at every map selection screen the run reaches (W) and, inside a fight, at the
start of each of the player's turns (the win-probability V), drawn in the game window by the bridge mod's overlay as a
sparkline with the latest value as text, ``xx.x%`` (version 10, ``java/bridge-mod`` ``HudOverlay``/``WPanel``).

**What W is.** A W fit's network (`sts_train.export_numpy --w-fit`: a copy of the policy's architecture fine-tuned so
that its W output, the W tower's VALUE readout through the MAP kind's head, is the logit of P(the run kills the Heart)
under one network's greedy play; `sts_train.wnet`'s module docs. Which W goes with which network: the table
`sts_bridge.networks`, ``networks.json``; a W fit to another network's play is said on the launch line, its ``w_note``).
It reads the same
public observation the policy reads (the shadow's env), nothing hidden. It is fit at **map selection screens** only (a MAP
decision with a legal CHOOSE_OPTION: `Net.map_screen`, `sts_train.search`'s module docs "The one room close"), so it is
evaluated there and nowhere else: one point per screen (each act's first one included, a corridor's single node too), about
55 a heart run. The probability is ``sigmoid(logit)``. A W export says so in ``agent.json``'s ``w_fit``; `refusal` turns any
other export away (a policy's own W is a value in reward units, not a probability).

**What V is** (``--v-model``; the user, 2026-11-17: "inside the combat, it could read V(x)"). The win-probability V's fit
(``runs/analysis/2026-11-17-vpwin/fit/vpfit.py``; the first one ``vp_pol_1794883043``: pi3's own weights fine-tuned along
the W path, exported by the same command as a W fit, ``agent.json``'s ``w_fit.rows`` ``"turn_start"``): the logit of the
same probability, P(the run kills the Heart) under one network's greedy play, **inside a fight**. Its target is one
number a fight, shared by all its turns: 0 when the run dies there, 1 when the Heart dies, else W at the next map
selection screen (the mean over 4 re-determinized continuations from the fight's last decision), so it speaks W's
language and, beside the W it was fit to, the series is one quantity. **The default since 1.8.0** is
``vp_rd9_o_1797683045``, rd9's own (its targets fw_rd9's); from 2026-11-20 ``vp_c10_1795162871``, pi3c10's own (vp_c7 resumed on pi3c10's games, its targets W(p3c10): the W beside it); from
2026-11-18 ``vp_c7_1794985723``, pi3c7w's own (vp_pol resumed on pi3c7w's games, its targets W(p3c6)). Beside a
W of another network's play it is not quite one quantity: the pair of pi3c6's W and pi3's vp_pol (the default for part
of 2026-11-18) dipped about 1.3 points at each Act-1 fight's first turn; under vp_c7 Acts 1-2 are level (two fake-game
runs). Late in a run whose W is low the line can still jump at a fight's first turn (one run: +5 points in Act 3, +18
to +23 at Act 4's fights; vp_pol the same there): V sees the hand and the encounter that W averaged over. It is fit at **turn starts** only, and evaluated there and nowhere else: one point a turn, about 160 a
heart run. The rule is the fit's own (``runs/analysis/2026-11-17-vpwin/gen/vtgt.py``, `WTrack._turn_start`): a fight is a
run of decisions in combat (``scalars.turn`` > 0) on one floor; a decision is a turn start when it is its fight's first
(the decision before it out of combat, or on another floor: the second Act 3 boss follows the first with no decision
between them under the rules of play before the afterstate nodes) or its turn exceeds the previous decision's; a turn
that opens on a select screen counts. (A second fight of one room that follows the first with no decision out of
combat between them has no first-turn point: the fit kept no such row.) Its read is the W
export's (`Net.forward`'s ``stack="macro"``: the W tower's VALUE readout), on the same public observation. Without a V
export the series is W's map screens alone, as before. What to expect: V sees the encounter and the opening hand, which
W at the map screen before averaged over, so the line may step at a fight's first turn; its typical miss against a
single fight's outcome is ~5 points, ~16 at low HP (notes/communication-mod-notes.md).

**The run's end** (`WTrack.finish`): a heart run that ends adds the truth as the series' last point (kind ``end``): 1 when
the Heart died, 0 otherwise (a death; an Act 3 victory without the keys). A run that stops short (a divergence, a
truncated run, a run that is not a heart run) adds none.

**Display only, by construction.** `WTrack.decision` reads the shadow's observation and mask (`Shadow.observation` is the
env's cached tables; `Net.forward` copies what it reads) and runs a second numpy network; it steps nothing, copies no env and
draws no random number, so every action, input, comparison and step hash is the same with the display on or off
(``tests/test_wtrack.py``: the same fake-game runs with and without, step for step). Its failure (a Rust panic included)
turns the display off for the run, never the run (`mirror.recoverable`).

**The channel.** The overlay's (`sts_bridge.overlay`): one UDP port on 127.0.0.1 that ``launch`` passes to
the game's JVM (``-Dselfsts.hud.port``) and to the job (``w_port``). The W track sends its own
datagram, ``{"v": 1, "seq", "w": {...}}`` (`payload`; no ``lines``), at every new point and every `KEEPALIVE` seconds from its
thread, so the overlay keeps the latest value on screen between map screens (it greys a panel after 4 s without a datagram
and hides it after 30 s). The mod keeps the latest ``lines`` and the latest ``w`` apart; a mod older than version 10 drops a
datagram without ``lines`` as malformed and the run plays on without the panel (the agent logs it).

**More points than the panel takes** (`thin`): the mod's panel reads at most `MAX_POINTS` (256) points and drops a
longer series whole (and a chart 166 units wide shows no more). A long heart run passes that late in Act 3, so the series
as sent gives up the inside of its past fights, oldest first, until it fits: such a fight keeps its first, lowest,
highest and last turn (its outline; these two stages touch neither the fight in progress nor a map screen); if every
past fight is down to its outline, they keep their lowest turn alone, oldest first; and if that is still too many (a
fight in progress of hundreds of turns), the newest 256 points whatever they are. ``w.ndjson`` always holds every point.

**The y-range** (`yrange`): the series' own range, widened about its middle to at least `MIN_SPAN` (10 points of
probability) and kept inside [0, 1]: a change of a point stays visible as a tenth of the chart's height, and the fight-to-fight
noise of a run that sits near one value (W's per-fight spread is a few points, notes/communication-mod-notes.md) is not blown
up to the chart's full height. The payload carries the range and its labels in whole percents, rounded outward (the
lower bound's floor, the upper's ceiling: they always bracket the line); the mod only draws.

**Records:** ``w.ndjson`` in the run's directory, one line per point (``i``, ``kind``: ``map`` | ``turn`` | ``end``,
``decision``: the agent decisions taken before it, ``floor``, ``act``, a turn's ``turn`` and ``fight`` (the run's fights
counted from 1), ``logit``, ``p``, ``ms``: the evaluation's time; the end's point has no ``logit``), and an ``agent.log``
line at the start and the end.
"""

from __future__ import annotations

import json
import math
import threading
import time
import traceback
from pathlib import Path

import numpy as np

from .recover import decision_index

PAYLOAD_VERSION = 1
KEEPALIVE = 1.5  # seconds between two sends of the same series (the overlay greys a panel after 4 s of silence)
MIN_SPAN = 0.10  # the y-range's least height, in probability (module docs)
LABEL = "Win"  # the value's label in the panel ("Win 91.2%"): P(the run kills the Heart)
MAX_POINTS = 256  # the most points a datagram carries: the mod's WPanel.MAX_POINTS (a longer series is dropped whole)
ROWS = {"map_screen": "--w-model", "turn_start": "--v-model"}  # an export's w_fit.rows -> the option that takes it


def sigmoid(z: float) -> float:
    """The probability of logit ``z`` (no overflow either way)."""
    if z >= 0:
        return 1.0 / (1.0 + math.exp(-z))
    e = math.exp(z)
    return e / (1.0 + e)


def pct(p: float) -> str:
    """``p`` as the panel's text: a percentage with one decimal, ``91.2%``."""
    return f"{100.0 * p:.1f}%"


def short(text: str) -> str:
    """`pct`'s text for the panel beside its chart: ``100%`` for ``100.0%``, which is wider than its room (the mod's
    `HudOverlay.renderW`: 118 units, of which ``Win 100.0%`` takes 120 to 125 and ``Win 97.3%`` under 110) and would be
    drawn squeezed, its edges ragged (the user, 2026-12-30)."""
    return "100%" if text == "100.0%" else text


def yrange(ps, min_span: float = MIN_SPAN) -> tuple[float, float]:
    """The chart's y-range for the probabilities ``ps`` (module docs): ``(lo, hi)`` with ``hi - lo`` at least ``min_span``
    (widened about the middle of the series' own range), inside [0, 1]."""
    lo, hi = float(min(ps)), float(max(ps))
    if hi - lo < min_span:
        mid = 0.5 * (lo + hi)
        lo, hi = mid - 0.5 * min_span, mid + 0.5 * min_span
        if lo < 0.0:
            lo, hi = 0.0, min_span
        elif hi > 1.0:
            lo, hi = 1.0 - min_span, 1.0
    return lo, hi


def fights(points: list[dict]) -> list[tuple[int, int]]:
    """The fights of the series: the index ranges ``[a, b)`` of consecutive ``turn`` points of one fight (their ``fight``
    numbers, `WTrack._turn_start`'s: two fights with no map screen between them are two)."""
    out, a = [], None
    for i, q in enumerate(points):
        inside = q.get("kind") == "turn"
        if a is not None and (not inside or q["fight"] != points[i - 1]["fight"]):
            out.append((a, i))
            a = None
        if inside and a is None:
            a = i
    if a is not None:
        out.append((a, len(points)))
    return out


def thin(points: list[dict], cap: int = MAX_POINTS) -> list[dict]:
    """The series as sent (module docs "More points than the panel takes"): ``points`` itself while it has at most ``cap``
    points; past that the past fights (`fights`; not one the series ends inside) give up their inside, oldest first,
    until it fits: first down to a fight's outline (its first, lowest, highest and last turn), then to its lowest turn
    alone; at last the newest ``cap`` points."""
    n = len(points)
    if n <= cap:
        return points
    past = [r for r in fights(points) if r[1] < n]
    keep = [True] * n
    over = n - cap
    for outline in (True, False):
        for a, b in past:
            if over <= 0:
                break
            idx = [k for k in range(a, b) if keep[k]]
            low = min(idx, key=lambda k: points[k]["p"])
            stay = {idx[0], low, max(idx, key=lambda k: points[k]["p"]), idx[-1]} if outline else {low}
            for k in idx:
                if k not in stay:
                    keep[k] = False
                    over -= 1
    return [q for q, k in zip(points, keep) if k][-cap:]


def payload(points: list[dict], seq: int) -> dict:
    """The datagram's JSON object for the series ``points`` (`WTrack.points`; as sent: `thin`): ``w.p`` the probabilities
    in order (4 decimals), ``w.act`` each point's act (the overlay marks where it changes), ``w.lo``/``w.hi`` the y-range
    (`yrange`) and ``w.lo_text``/``w.hi_text`` its labels (whole percents, outward: ``lo``'s floor and ``hi``'s ceiling,
    so they bracket the line), ``w.text`` the latest value (`pct`, `short`), ``w.label``."""
    points = thin(points)
    ps = [float(q["p"]) for q in points]
    lo, hi = yrange(ps)
    return {"v": PAYLOAD_VERSION, "seq": seq, "w": {
        "p": [round(p, 4) for p in ps], "act": [int(q["act"]) for q in points], "lo": round(lo, 4), "hi": round(hi, 4),
        # (rounded to 1e-6 first: 100 * 0.87 is 86.99999999999999)
        "lo_text": f"{math.floor(round(100 * lo, 6))}%", "hi_text": f"{math.ceil(round(100 * hi, 6))}%", "text": short(pct(ps[-1])),
        "label": LABEL}}


def refusal(model: str | Path, rows: str = "map_screen") -> str | None:
    """Why the export at ``model`` cannot be ``--w-model`` (``rows`` ``"map_screen"``: not a W fit's export, `Net.w_fit`;
    a win-probability V's, valid inside a fight; no macro critic) or ``--v-model`` (``rows`` ``"turn_start"``: not a
    win-probability V's export), or None."""
    from .net import model_files

    try:
        meta = json.loads(model_files(model)[0].read_text())
    except (OSError, ValueError) as e:
        return f"no export there ({e})"
    fit = meta.get("w_fit")
    if not fit:
        what = "a W fit's export" if rows == "map_screen" else "a win-probability V's export"
        return (f"not {what} (agent.json has no 'w_fit': a policy's own W is a value in reward units, not a win "
                "probability; export the fit with sts_train.export_numpy --w-fit)")
    have = str(fit.get("rows") or "map_screen")  # (an export from before the key: a W fit's)
    if have != rows:
        mine = {"map_screen": "a W fit's export (valid at map selection screens, not inside a fight)",
                "turn_start": "a win-probability V's export (valid at a fight's turn starts, not at map selection screens)"}
        return f"{mine.get(have, f'an export for {have} rows')}: pass it as {ROWS.get(have, 'its own option')}"
    if (meta.get("model") or {}).get("stacks") != "shared":
        return "the export has no macro critic W (stacks 'shared')"
    return None


class WTrack:
    """The series of one run (module docs): ``net`` the W fit's `Net`, ``vnet`` the win-probability V's (None: the map
    screens alone), ``port`` the overlay's UDP port (None: records only), ``out`` the run's directory (None: no
    ``w.ndjson``), ``log`` the agent's log function."""

    def __init__(self, net, port: int | None, out: Path | None = None, log=None, vnet=None):
        from .overlay import Sender

        self.net = net
        self.vnet = vnet
        self.log_fn = log or (lambda m: None)
        sc = net.col["scalars"]
        self.col_floor, self.col_act = sc.get("floor"), sc.get("act")  # (every real export has both; a toy one may not)
        # The fit's rule for a turn start (`_turn_start`): the decision before's turn (0 out of combat) and floor, and the
        # run's fights so far. V's columns missing is V's failure: the map screens go on.
        self.v_turn = self.v_floor = None
        self.prev_turn, self.prev_floor, self.fight = 0, None, 0
        if vnet is not None:
            try:
                self.v_turn, self.v_floor = (int(vnet.col["scalars"][n]) for n in ("turn", "floor"))
            except Exception:  # noqa: BLE001
                self._v_off()
        self.points: list[dict] = []
        self.seq = 0
        self.failed = False
        self.closed = False
        self.last_decision = None
        self.sender = Sender(port) if port else None
        self.ndjson = open(out / "w.ndjson", "a", buffering=1) if out else None
        self.cond = threading.Condition()
        self.thread = None
        if self.sender is not None:
            self.thread = threading.Thread(target=self._loop, name="wtrack", daemon=True)
            self.thread.start()

    # -- the main loop's side --------------------------------------------------------------------
    def decision(self, sh) -> dict | None:
        """At the shadow's current decision (before its action): at a map selection screen W's point, at the start of a
        turn of a fight V's (appended, recorded and sent; returned), else nothing. Never raises: W's failure turns the
        display off, V's the points inside fights."""
        if self.failed:
            return None
        kind = "map"
        try:
            obs, mask = sh.observation(), sh.mask()
            sc = np.asarray(obs["scalars"]).reshape(-1)
            starts = self._turn_start(sc)  # (V's own failure there turns V off, never W)
            if self.net.map_screen(obs, mask):
                net = self.net
            elif starts:
                kind, net = "turn", self.vnet
            else:
                return None
            if decision_index(sh) == self.last_decision:
                return None
            t0 = time.perf_counter()
            _, z = net.forward(obs, mask, stack="macro")
            ms = 1000.0 * (time.perf_counter() - t0)
            point = {"i": len(self.points), "kind": kind, "decision": decision_index(sh),
                     "floor": int(sc[self.col_floor]) if self.col_floor is not None else 0,
                     "act": int(sc[self.col_act]) if self.col_act is not None else 0,
                     # (`_turn_start` left this decision's turn in ``prev_turn`` and its fight's number in ``fight``)
                     **({"turn": self.prev_turn, "fight": self.fight} if kind == "turn" else {}),
                     "logit": round(float(z), 6), "p": round(sigmoid(float(z)), 6), "ms": round(ms, 2)}
        except BaseException as e:  # noqa: BLE001 - the display must never stop the bridge (a panic neither)
            from .mirror import recoverable

            if not recoverable(e):
                raise
            if kind == "turn":  # V's failure: the map screens go on
                self._v_off()
            else:
                self.failed = True
                self.log_fn("W display off after an error:\n" + traceback.format_exc())
            return None
        self.last_decision = point["decision"]
        self._add(point)
        return point

    def _v_off(self) -> None:
        """V's failure (inside an ``except``): the points inside fights stop, the map screens go on."""
        self.vnet = None
        self.log_fn("V display off (the win probability inside fights; the map screens go on) after an error:\n"
                    + traceback.format_exc())

    def _turn_start(self, sc) -> bool:
        """Whether the decision whose scalars are ``sc`` is a turn start of a fight by the fit's rule (module docs "What V
        is"): in combat, and its fight's first decision (the decision before out of combat or on another floor) or its
        turn above the decision before's. Keeps the decision's turn and floor for the next call and counts the fights
        (a turn that falls on one floor is a second fight of the room: counted, no point). False without V; V's own
        failure here turns V off (`_v_off`)."""
        if self.vnet is None:
            return False
        try:
            turn, floor = int(sc[self.v_turn]), int(sc[self.v_floor])
            first = turn > 0 and (self.prev_turn == 0 or floor != self.prev_floor)
            starts = first or turn > self.prev_turn
            if first or 0 < turn < self.prev_turn:
                self.fight += 1
            self.prev_turn, self.prev_floor = turn, floor
            return starts
        except BaseException as e:  # noqa: BLE001
            from .mirror import recoverable

            if not recoverable(e):
                raise
            self._v_off()
            return False

    def _add(self, point: dict) -> None:
        self._write(point)
        with self.cond:
            self.points.append(point)
            self.seq += 1
            self.cond.notify()

    def end(self, result: dict | None) -> dict | None:
        """The run's end as the series' last point (module docs "The run's end"): for a heart run that ended (``result``
        ok, ``final_act``, the outcome a victory or a death), 1 when the Heart died and 0 otherwise; else nothing."""
        if self.failed or not self.points or not result or not result.get("ok") or not result.get("final_act") \
                or result.get("outcome") not in ("VICTORY", "DEATH"):
            return None
        last = self.points[-1]
        point = {"i": len(self.points), "kind": "end", "decision": int(result.get("decisions", last["decision"])),
                 "floor": int(result.get("floor", last["floor"])), "act": int(result.get("act", last["act"])),
                 "p": 1.0 if result.get("heart_killed") else 0.0, "ms": 0.0}
        self._add(point)
        return point

    def finish(self, result: dict | None = None) -> None:
        """The run's end: its own point (`end`), the series' summary to the log, a last send, the thread stopped."""
        try:
            self.end(result)
            maps = [q for q in self.points if q["kind"] == "map"]
            turns = [q for q in self.points if q["kind"] == "turn"]
            if maps:
                ps = [q["p"] for q in maps]
                line = (f"W: {len(ps)} map screens, first {pct(ps[0])}, last {pct(ps[-1])} (floor {maps[-1]['floor']}), "
                        f"range {pct(min(ps))} to {pct(max(ps))}")
            else:
                line = "W: no map selection screen reached"
            if turns:
                low = min(turns, key=lambda q: q["p"])
                line += (f"; V: {len(turns)} turn starts in {len(fights(self.points))} fights, lowest {pct(low['p'])} "
                         f"(floor {low['floor']}, turn {low['turn']})")
            if self.points and self.points[-1]["kind"] == "end":
                line += f"; the run's end {pct(self.points[-1]['p'])}"
            self.log_fn(line + ("; w.ndjson" if self.points else ""))
        except Exception:  # noqa: BLE001
            pass
        self.close()

    def close(self) -> None:
        with self.cond:
            self.closed = True
            self.cond.notify()
        if self.thread is not None:
            self.thread.join(timeout=2.0)
        if self.sender is not None:
            self.sender.close()
        if self.ndjson is not None:
            try:
                self.ndjson.close()
            except Exception:  # noqa: BLE001
                pass

    def _write(self, point: dict) -> None:
        if self.ndjson is not None:
            try:
                self.ndjson.write(json.dumps(point) + "\n")
            except Exception:  # noqa: BLE001
                pass

    # -- the thread: a send at each new point, the keepalive between ----------------------------
    def _loop(self) -> None:
        # `sent` starts at the first seq, so the thread sleeps until a point arrives (and after a failure: no point ever)
        sent = 0
        while True:
            with self.cond:
                if not self.closed and self.seq == sent:
                    self.cond.wait(timeout=KEEPALIVE)
                closed, seq = self.closed, self.seq
                pkt = payload(self.points, seq) if self.points and not self.failed else None
            if pkt is not None:
                self.sender.send(pkt)
            sent = seq
            if closed:
                return


def _load(path, rows: str, sh):
    """The export at ``path`` as the display's network for ``rows`` (`refusal`): ``(the Net, None)``, or ``(None, why
    not)``: not such an export, one of another class than the shadow's (`net.export_character`: a W or V is one class's
    play), or one whose schema the shadow's env cannot feed."""
    why = refusal(path, rows)
    if why is not None:
        return None, why
    from sts_env import VecEnv

    from .net import Net, export_character
    from .shadow import character_of

    theirs, mine = export_character(path), character_of(sh.cfg)
    if theirs != mine:
        return None, f"an export of the {theirs}'s play (agent.json's env_config), the shadow plays the {mine}"

    net = Net.load(path)
    trained = tuple(net.cfg["schema"]["version"])
    live = tuple(VecEnv(num_envs=1, num_threads=1, seed=0, config=sh.cfg).schema().version)
    if live[0] != trained[0] or live[1] < trained[1]:
        return None, f"the env's schema {live} cannot feed its schema {trained}"
    return net, None


def from_job(job: dict, sh, link) -> WTrack | None:
    """The track of a shadow job (``w_model``: the W export's absolute path; ``v_model``: the win-probability V's, or
    absent; ``w_port``: the overlay's port), or None without ``w_model``. Refuses (logged, None: the run plays on
    without the display) a W export that is not a W fit's (`refusal`), is of another class than the shadow's or whose
    schema the shadow's env cannot feed; a V export refused the same way, or one that fails to load, leaves the map
    screens alone (logged)."""
    path = job.get("w_model")
    if not path:
        return None
    net, why = _load(path, "map_screen", sh)
    if why is not None:
        link.log(f"W display off: --w-model {path}: {why}")
        return None
    vnet, vpath = None, job.get("v_model")
    if vpath:
        try:
            vnet, why = _load(vpath, "turn_start", sh)
        except Exception:  # noqa: BLE001 - V is the display's second network: never W's failure
            why = traceback.format_exc()
        if why is not None:
            link.log(f"V display off (the map screens alone): --v-model {vpath}: {why}")
    port = job.get("w_port")
    fit = net.w_fit or {}
    track = WTrack(net, int(port) if port else None, Path(job["out"]) if job.get("out") else None, log=link.log, vnet=vnet)
    line = f"W: {Path(path).name} (the fit {fit.get('checkpoint')}, step {fit.get('step')}) at each map selection screen"
    if vnet is not None:
        vfit = vnet.w_fit or {}
        line += f"; V: {Path(vpath).name} (the fit {vfit.get('checkpoint')}, step {vfit.get('step')}) at each turn start of a fight"
    link.log(line + (f", packets to 127.0.0.1:{port}" if port else ", no display (no port)"))
    return track
