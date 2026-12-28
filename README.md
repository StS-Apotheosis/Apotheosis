# Apotheosis: A Superhuman Slay the Spire AI

An engine that plays Slay the Spire at a superhuman level. Currently supports only Ironclad (other characters are under development).
The model was trained with deep RL, using a transformer-backed architecture; more details are available in the [technical report](https://sts-apotheosis.github.io/report-001.pdf).

# Network Performance

| | Heart kills from Neow at Ascension 20 |
|---|---|
| Greedy play (single forward pass per decision) (`./play`) | **93.6%** |
| Play with search (`./play --search full`) | **98.0%** |

# Getting Started
## Prerequisites
- Slay the Spire (we checked against the GOG build V2.2, but the mod should work with Steam installations too)
- The following mods:
  - [ModTheSpire](https://github.com/kiooeht/ModTheSpire) (3.30.0)
  - [BaseMod](https://github.com/daviscook477/BaseMod)
  - [CommunicationMod](https://github.com/ForgottenArbiter/CommunicationMod), version 1.2.1
- [uv](https://docs.astral.sh/uv/)

## Installation
On macOS and Linux, please use a **folder without spaces** for the checkout.
```sh
git clone https://github.com/StS-Apotheosis/Apotheosis.git self-sts
cd self-sts
uv sync
uv run python setup_game.py  # finds your game and the three mods, and writes where they are to game.json
./play                       # a whole Ascension 20 run on a random seed
./play --search full         # use search (you'll need to download the PyTorch checkpoints; see below)
./play --resume              # resume a save at any point!
```

## Keyboard Shortcuts
- `L`: toggle the log panel
- `C`: toggle the deck panel
- `T`: hide/show the network's hints while you play (the win probability stays)
- `P`: **pause the network's autoplay**, and take over. (This is most fun!) The network's choices are highlighted. Push `P` again to go back to network autoplay.
- `[`/`]`: slow down/speed up the autoplay speed

## Other Options
```sh
./play                       # a random seed
./play --seed 1A2B3C         # a seed of your choice (the game's seed string)
./play --advise              # you play; the network advises (P hands the run to it and back)
./play --advise --no-hints   # you play with the win probability alone: no spoilers (T shows the hints)
./play --resume              # choose a save to resume from
./play --window 1600x900     # the window's size (16:9; remembered for the next runs)
./play --fullscreen          # full screen, for this run
./play --ascension 0         # another ascension (the network was trained at 20)
./play --rng-fix             # with the RNG Fix mod (subscribe to it in the Workshop, then run setup_game.py again)
./play --ban "fnp,rampage+"  # cards the bot may not pick, upgrade or play, for fun ("Banning cards" below)
./play --help                # every option
```

## Search
Playing with search (substantially more expensive; expect one to two and a half hours for a full run on an M1 Max)
```sh
UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch    # torch (about 1 GB), once
./play --search full                                              # a whole run with the search
./play --search full --search-device cpu                          # on the CPU (slower; exact float64 features)
```

You need to download the PyTorch checkpoints first; see the **Releases** page. Their SHA-256 checksums are:
```
    856acbf725da21a6bb7c0b56ab59be86f79243c37766f4e13a1a42d772d21ae0  pi3c10.pt
    c3474c0499c19f84f02456b9d989d68c758ba6abc8cc59f0e45e059b976b1af9  Wp3c10.pt
```
Place them in `models/torch`.

## Resuming a run in the middle
The mod supports loading a save, and resuming from any floor during a run. (You may prefer to use it with `--advise`, e.g. `./play --resume --advise`.)
Saves supported include:

- own runs from the mod
- Slay the Spire's own autosave (could only resume from the latest floor)
- RunResumer's saved runs

# Enjoy!
Please file issues if you encounter bugs or setup problems. I will try to help, but no guarantees.

# The Rest (Everything below is LLM-generated)

## What you see

- **The network plays** the whole run: Neow, the map, fights, rewards, shops, events, the three keys, and Act 4.
- **The win probability** (top left): a second network estimates at every map screen, and a third at every turn of a
  fight, the chance that the run kills the Heart. It is drawn as a line over the run.
- **The log panel** (`L` hides it) lists what happened in the last rooms: the cards offered and the one picked, what
  the shop sold, the campfire's choice. The choices between fights go by fast; this panel lets you read them.
- **The deck panel** (`C` hides it): your cards by name.
- **The advisor** (`P`): press P in the game window and the run is yours. The network keeps thinking: its choice is
  marked on the game's own UI (a glow behind the card, a reticle on the target, the map node, the reward) with its
  probability, and alternatives it rates at 10% or more are marked fainter. Press P again to hand the run back.
  `./play --advise` starts with you playing. **Without spoilers:** `T` hides everything the network would do and leaves
  the win probability, like the bar of a chess engine; `./play --advise --no-hints` starts that way.

## What you need

- **Slay the Spire** on **Windows**, **macOS** or **Linux**. The engine was checked against the GOG build V2.2
  (12-13-2020), and the bridge was developed and tested with it on macOS (Apple silicon). Windows and Linux are
  supported by the code but not yet tested with the real game.
  - **Steam** ships V2.3.4 (12-18-2022). Its changes since V2.2 concern other platforms, and `./play` plays it, saying
    so when the run starts: the bridge has not yet been tested on it. The agent compares every step with its simulator
    and stops the run at the first difference, so a change in the rules would end the run rather than mislead the
    agent.
- **Three mods**:
  - [ModTheSpire](https://github.com/kiooeht/ModTheSpire) (3.30.0) and [BaseMod](https://github.com/daviscook477/BaseMod):
    from the Steam Workshop (subscribe, then start the game once from Steam so they download). Their GitHub release
    pages point to the Workshop, so without Steam, build them from source (Maven, JDK 8).
  - [CommunicationMod](https://github.com/ForgottenArbiter/CommunicationMod), version **1.2.1**: the Workshop or its
    GitHub releases.
- **[uv](https://docs.astral.sh/uv/)** (Python 3.11 or later; uv fetches one if needed). Nothing is compiled: the
  engine comes prebuilt for Windows (x64), macOS (Apple silicon) and
  Linux (x86_64, glibc 2.17 or later), and `uv sync` picks yours. Any other platform, Intel Macs included, builds it from
  source ("Building from source" below: install Rust and a C compiler first, then `uv sync` does the rest).
- About 200 MB of disk (350 MB as a git clone): the networks (150 MB, with this repository), the engine and numpy (30 MB). For `--search full` only:
  its two PyTorch checkpoints (120 MB, from the Releases page) and PyTorch itself (about 1 GB; on Windows its CUDA
  build, about 2 GB to download).
- **On macOS and Linux, a folder path without spaces** for the release folder: CommunicationMod starts the agent with a
  command it splits at spaces. (On Windows the bridge uses the path's short name, so spaces are fine there.)

## Install

```sh
git clone https://github.com/StS-Apotheosis/Apotheosis.git self-sts && cd self-sts
uv sync                      # numpy and the prebuilt engine for your platform (seconds, once)
uv run python setup_game.py  # finds your game and the three mods, and writes where they are to game.json
./play                       # a whole Ascension 20 run on a random seed
```

On Windows the last line is `play`, in a Command Prompt or PowerShell (`.\play`).

Without git: download the source ZIP instead (the Releases page's "Source code (zip)" under the latest release, or
the repository page's Code > Download ZIP), unzip it into a folder of its own, and run the other three lines there.

**Windows on ARM** (Snapdragon laptops): the engine is prebuilt for x64 only. Before `uv sync`, run
`uv python pin cpython-3.13-windows-x86_64-none` in the folder: uv then uses an x64 Python, which Windows runs under its
x64 emulation, and installs the x64 engine. (Untested.)

`setup_game.py` looks for a Steam install and the Workshop mods by itself (on Windows it asks the registry where Steam
is, and also looks for a GOG install). Otherwise, point it at them:

```sh
uv run python setup_game.py --game "/path/to/SlayTheSpire"   # the folder holding desktop-1.0.jar (macOS: SlayTheSpire.app)
uv run python setup_game.py --mods ~/Downloads/sts-mods      # a folder holding the three jars
```

It copies nothing, links nothing and changes nothing in your install: it writes `game.json`, a list of five paths (the
game's `desktop-1.0.jar`, the game's own Java, and the three mods' jars) that you can also edit by hand; it is JSON,
so on Windows write a path's backslashes twice (`C:\\Games\\...`) or use forward slashes. `./play` starts the game's
Java from where it is, and runs the game in `bridge-game/` here with its own profile, its own settings and small
copies of the mods' jars, so your saves, your unlocks and your ModTheSpire settings are never touched. Run
`setup_game.py` again if the game or a mod moves.

To check that the network computes what it should on your machine, run
`uv run python -m sts_bridge.net models/pi3c10`. It replays recorded inputs through the network and exits 0 when
every output matches.

### Building from source

For developers who change the engine (`crates/`, `engine/`), and for platforms without a prebuilt engine (where
`uv sync` does this by itself). You need [Rust](https://rustup.rs) (rustup installs the pinned toolchain,
`rust-toolchain.toml`, by itself) and a C compiler and linker: Xcode's command line tools on macOS
(`xcode-select --install`), `build-essential` (or gcc) on Linux, Visual Studio's Build Tools ("Desktop development
with C++") on Windows. In `pyproject.toml`, replace the `self-sts-engine = [...]` entry under `[tool.uv.sources]` with
`self-sts-engine = { path = "engine" }`, then

```sh
uv sync                                          # compiles the engine (a few minutes)
uv sync --reinstall-package self-sts-engine      # again after each change to crates/ or engine/
```

`uv build --wheel engine` builds a wheel of the engine alone; the release's wheels are built the same way
(`.github/workflows/wheels.yml` is the Windows one's).

## Playing

(On Windows, `play` in place of `./play` everywhere below.)

```sh
./play                       # a random seed
./play --seed 1A2B3C         # a seed of your choice (the game's seed string)
./play --advise              # you play; the network advises (P hands the run to it and back)
./play --advise --no-hints   # you play with the win probability alone: no spoilers (T shows the hints)
./play --window 1600x900     # the window's size (16:9; remembered for the next runs)
./play --fullscreen          # full screen, for this run
./play --ascension 0         # another ascension (the network was trained at 20)
./play --rng-fix             # with the RNG Fix mod (subscribe to it in the Workshop, then run setup_game.py again)
./play --ban "fnp,rampage+"  # cards the bot may not pick, upgrade or play, for fun ("Banning cards" below)
./play --help                # every option
```

The game window opens a few seconds after you start, and closes by itself when the run ends. The terminal then
prints the run as a table: each floor, the choices made, HP, gold, and the win probability. Each run's records go to
`runs/bridge/<name>_<time>/`: `summary.txt` (that table), `messages.ndjson` (every message between the game and the
agent), `agent.log` and `game.log`.

If the game freezes while the network plays, it is closed after 10 minutes in which nothing was played (30 minutes with
`--search`, 2 hours where the search runs on the CPU); `--idle-timeout SECONDS` changes that, 0 turns it off. The clock
stands still while you play (P, `--advise`). For a loop that plays run after run: `./play` returns once the game is closed,
with exit code 0 when the run was won, lost or cut short as a stalemate (`TRUNCATED`, which counts as a loss). In a Windows
batch file, write `call play` or the loop stops after one run.

**Banning cards.** `./play --ban "feel no pain,rampage+,second wind-"` names cards the bot leaves alone, separated by
commas: it does not pick them, buy them, upgrade into them or play them. A name alone bans the card, `rampage+` only the
upgraded version, `second wind-` only the un-upgraded one. Upper and lower case are the same, and a few nicknames work
(`fnp`, `slambo`, `pstrike`); a name it does not know stops the start and suggests what you may have meant. A banned card
can still get into the deck where the bot does not choose (Match and Keep, a transform, a random card or upgrade): it
then stays in hand, unless something that plays cards off the draw pile by itself (Havoc, Mayhem, Distilled Chaos) plays
it. Your own moves are free. A resumed run keeps its ban; `--ban=` drops it. The networks never trained with banned
cards, so the bot plays worse, and the win probability, which does not know of the ban, reads too high.

**Don't click in the game window while the network plays.** The agent drives the game through CommunicationMod, and a
click of yours can end the run. To take over, press P.

## Playing with the search (98.0%)

`./play --search full` plays the full-strength search, the recipe that measured 98.0% (4,013 of 4,096 runs): at every
decision of a fight it plays each option out to the end of the fight over 64 sampled draws of the hidden cards (256 in
the hardest fights), and between fights over at least 32 sampled futures to the end of the next fight. A second network, `w_p3c10`,
judges each of those futures by the chance that the run goes on to kill the Heart, and the network picks with these
values. In a fight, where the network's own move already comes out above 99% over 16 samples, it plays that move without
searching further, and outside boss fights the rest of that turn too (a shortcut we added after measuring the 98.0%; by our
estimate, made with another network, it costs about 0.05 points). It starts thinking about the next move while the game still animates the last one.
It is our trainer's own search code, run with PyTorch, so it needs a second environment with torch in it (the
plain `.venv` stays numpy-only):

```sh
UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch    # torch (about 1 GB), once
./play --search full                                              # a whole run with the search
./play --search full --search-device cpu                          # on the CPU (slower; exact float64 features)
```

**The device** (`--search-device`, default `auto`): Apple's GPU (MPS) on Apple silicon, an NVIDIA GPU (CUDA) on
Windows and Linux, else the CPU. On MPS a few input features are computed in float32 instead of float64 (MPS has no float64),
which can change a near-tie decision; the CPU is exact. Where it runs:
- **Apple silicon Macs**: MPS. Tested (an M1 Max).
- **Intel Macs**: not supported (PyTorch publishes no current build for them).
- **Windows and Linux**: PyTorch's build bundles CUDA 13, which needs an NVIDIA driver 580 or newer; with an older
  driver, or no NVIDIA GPU, `auto` runs on the CPU, which is several times slower. Untested with the game itself.

**Speed:** on an M1 Max's GPU (MPS) our first two whole runs with this search (and another network of the same size) took 52 and 149 minutes, 30 and 123 of them spent waiting for the search: the closer the fights, the more it searches. In the longer run half of the searched decisions took under 3 seconds, one in ten more than 17, and the slowest 87. A fast NVIDIA card is several times quicker (an RTX 5090: about a second of waiting a decision on average), the CPU several times slower. `./play --search full` waits up to 24 hours for a run.

**The search's networks** are PyTorch checkpoints of `pi3c10` and `w_p3c10`, 60 MB each, too large for the
repository: download `pi3c10.pt` and `Wp3c10.pt` from this repository's **Releases** page into
`models/torch/` (beside the recipe, `recipe_full.json`), then check them with `shasum -a 256 models/torch/*.pt`
(`sha256sum` on Linux):

    856acbf725da21a6bb7c0b56ab59be86f79243c37766f4e13a1a42d772d21ae0  pi3c10.pt
    c3474c0499c19f84f02456b9d989d68c758ba6abc8cc59f0e45e059b976b1af9  Wp3c10.pt

`./play --search full` says which file is missing if one is. To rehearse without the game, the simulator plays the same
job:
`.venv-torch/bin/python -m sts_bridge.tests.fake_game models/pi3c10 --n 1 --ascension 20 --search full`.

## How it works

- **The mod** (`java/bridge-mod`, prebuilt as `mod/SelfStsBridge.jar`) runs beside
  [CommunicationMod](https://github.com/ForgottenArbiter/CommunicationMod). CommunicationMod sends the game's state to
  the agent and carries out its commands. Our mod adds to that state what the agent needs to follow the game exactly
  (the random number generators' states, among others), and draws the panels.
- **The agent** (`python/sts_bridge`) keeps a *shadow* of the run in our engine (`crates/`, Rust). Every action is
  played in the shadow and in the game, and the two are compared after every step. The network (`models/`, run in
  numpy) reads the shadow's state and picks the next action. If the game and the shadow ever disagree, the agent stops
  the run and writes `divergence.json` in the run's folder, rather than play on from a state it misreads.
- **The networks** (`models/`; `python/sts_bridge/networks.json` says which one plays which character): each is a
  transformer, 8 layers of width 256, over the game's entities (cards, monsters, relics, potions, the map). Those
  named `w_...` and `v_...` are the win-probability panel's estimates at map screens and inside fights. The search
  (`--search full`) uses `pi3c10` and `w_p3c10` as PyTorch checkpoints (`models/torch/`, from the Releases page), the second
  to judge the lines it plays out.

## What the mod changes in the game

Nothing about how the game plays, with one exception: Secret Portal's playtime gate. The game offers the Secret Portal
event only after 800 seconds of play, and our simulator has no clock, so the mod opens that gate for the event's roll.
`./play --no-open-portal` keeps the game's rule; the agent then waits on the Act 3 map until the clock passes 800 s.
Everything else the mod does is reading state, drawing panels, and making CommunicationMod's targeted commands face
the player toward the target in the Shield and Spear fight, as the game's own clicks do.

## Troubleshooting

- **"older than V2.2" or "its version cannot be read"**: `./play` plays V2.2 and newer. `./play --no-check-jar` plays
  any build; if it differs from V2.2 in a way that matters, the agent stops the run at the first difference.
- **The game doesn't start, or closes at once**: read `game.log` in the run's folder. The usual causes are another
  CommunicationMod version than 1.2.1, or, on Apple silicon, Rosetta missing for the game's own (Intel) Java
  (`softwareupdate --install-rosetta`).
- **"missing ..." when `./play` starts**: a path in `game.json` is no longer there (the game or a mod moved): run
  `setup_game.py` again, or correct the path in `game.json`.
- **A folder path with spaces**: CommunicationMod splits the agent's command at spaces. On macOS and Linux `./play`
  refuses such a path: move the folder. On Windows it uses the folder's short (8.3) name instead, and refuses only
  where the drive keeps none; then move the folder to a path without spaces, such as `C:\self-sts`.
- **Windows**: the code paths for Windows (finding Steam, starting and stopping the game, the mods' settings kept in
  `bridge-game\home`) are written and unit-tested but have not yet been run on a Windows machine. If something
  fails, `game.log` and `agent.log` in the run's folder say where.
- **The mod jars**: `mod/SelfStsBridge.jar` (the mod) and `mod/SelfStsLaunch.jar` (a small launcher that tells
  ModTheSpire where your game's jar is, so nothing has to be linked or copied) are prebuilt. To build them yourself (a
  JDK 9 or later, bash), run `java/bridge-mod/build.sh` after `setup_game.py`; it replaces the two jars in `mod/`
  (`git checkout mod` puts the prebuilt ones back).

## Repository layout

| Path | What |
|---|---|
| `play`, `play.cmd`, `setup_game.py` | start a run (macOS and Linux; Windows); find your game and the mods |
| `models/` | the networks (numpy weights and their metadata) |
| `models/torch/` | the search's recipe; its two PyTorch checkpoints go here, from the Releases page (`--search full`) |
| `mod/SelfStsBridge.jar`, `mod/SelfStsLaunch.jar`, `java/bridge-mod/` | the mod and its launcher, prebuilt, and their source |
| `python/sts_bridge/` | the agent: the game connection, the shadow, the network in numpy, the panels |
| `crates/`, `engine/` | the engine: the game's rules in Rust (`crates/`) and its Python package (`engine/`: `sts_env`; prebuilt for Windows, Linux and Apple silicon) |
| `python/sts_train/` | the modules of the trainer that the agent reads at play time: three for the network alone, and the search's code and the network's model for `--search full` (the training code is not included) |
| `data/profile/` | the pinned game profile every run starts from, and the game jar's checksum |

## License

MIT (`LICENSE`). Slay the Spire belongs to Mega Crit, and the three mods belong to their authors: see `NOTICE.md`.
