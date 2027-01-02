# Apotheosis: A Superhuman Slay the Spire AI

An engine that plays Slay the Spire at a superhuman level. Plays the Ironclad and the Silent (the other characters are under development).
The model was trained with deep RL, using a transformer-backed architecture; more details are available in the [technical report](https://sts-apotheosis.github.io/report-001.pdf).

# Network Performance

| Heart kills from Neow at Ascension 20 | Ironclad | Silent |
|---|---|---|
| Greedy play (single forward pass per decision) (`./play`) | **94.7%** | **91.0%** |
| Play with `lite` search (`./play --search lite`) | **97.9%**| **96.6%** |
| Play with search (`./play --search full`) | **98.6%** | **96.5%**\* |

\*Measured with an intermediate checkpoint that is weaker than the released version.

# Getting Started
## Prerequisites
- Slay the Spire (we checked against the GOG build V2.2, but the mod should work with Steam installations too)
- The following mods:
  - [ModTheSpire](https://github.com/kiooeht/ModTheSpire) (3.30.0)
  - [BaseMod](https://github.com/daviscook477/BaseMod)
- [uv](https://docs.astral.sh/uv/)

## Installation
```sh
git clone https://github.com/StS-Apotheosis/Apotheosis.git self-sts
cd self-sts
uv sync
uv run python setup_game.py  # finds your game and the two mods, and writes where they are to game.json
./play                       # Ironclad by default: a whole Ascension 20 run on a random seed
./play --character silent    # the Silent
./play --search lite         # a much cheaper search (you'll need to download the PyTorch checkpoints; see below)
./play --search full         # use full search (lite search is the recommended one)
./play --resume              # resume a save at any point!
```
Note: `--search full` is *not* recommended; please use `lite` search.

## Keyboard Shortcuts
Most of these are also in **the control panel** at the top right of the game window: click its boxes, drag its sliders.
- `H`: hide/show the control panel
- `L`: toggle the log panel
- `C`: toggle the deck panel (off until you turn it on)
- `T`: hide/show the network's hints on the cards (the win probability stays). While the network plays they show before each of its moves, for as long as the delay: set the two sliders to 0.5 s or more (at no delay there are none). Fights run a little slower with them on.
- `P`: **pause the network's autoplay**, and take over. (This is most fun!) The network's choices are highlighted. Push `P` again to go back to network autoplay.
- `[`/`]`: slow down/speed up the autoplay in fights (the pace of everything else has its own slider)

## Other Options
```sh
./play                       # a random seed
./play --seed 1A2B3C         # a seed of your choice (the game's seed string)
./play --advise              # you play; the network advises (P hands the run to it and back)
./play --advise --no-hints   # you play with the win probability alone: no spoilers (T shows the hints)
./play --resume              # choose a save to resume from
./play --window 1600x900     # the window's size (16:9; remembered for the next runs)
./play --fullscreen          # full screen, for this run
./play --animation-speed 1.5 # the fights half as fast again (also a slider in the control panel)
./play --no-show-packs       # leave the card rewards the bot skips closed (it opens them for you to see, then moves on)
./play --no-fast-start       # start the game the slow way, if the fast start gives you trouble
./play --bridge communicationmod  # play through CommunicationMod, as before version 2.2, if the bot doesn't start (see "Troubleshooting")
./play --language zhs        # the game in simplified Chinese, for this run (zht: traditional)
./play --ascension 0         # another ascension (the network was trained at 20)
./play --rng-fix             # with the RNG Fix mod (subscribe to it in the Workshop, then run setup_game.py again)
./play --ban "fnp,rampage+"  # cards the bot may not pick, upgrade or play, for fun ("Banning cards" below)
./play --help                # every option
```

## Search
Two modes of search are supported: `--search lite` and `--search full`. Lite mode is **strongly recommended**.

On a M1 Max machine:
- `lite` search costs 25 minutes for Ironclad and 1.5 hours for Silent
- `full` search costs 2.5 hours for Ironclad and 5 hours for Silent
- For NVIDIA GPUs, search is significantly faster. 
  - I recommend testing `lite` first. (For GPU-less machines, greedy may be best.)

```sh
UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch    # torch (about 1 GB), once
./play --search lite                                              # a whole run with the search
./play --search lite --search-device cpu                          # on the CPU (slower; exact float64 features)
```

You need to download the PyTorch checkpoints first; see the **Releases** page. Their SHA-256 checksums are:
```
    11594bce493c0d9b1b515881c735bf8312de61149a94d4871e161a45664e6f8a  rd9.pt
    5c0d2c79b96f486cd016fcf126c49b1703f365fcf7e478b4fa4d8cb684e0a831  W_rd9.pt
    3ca56909f5e2a6b77a7bab22559c05b3bc312a46e69d5c91bcd470538baaa80f  silent_sbc3.pt
    48fe498a18889a32930fd5c50315eca973c9def10b3cede2566d97a91902d28c  W_silent_sbc3.pt
```
Place them in `models/torch`.

## Resuming a run in the middle
The mod supports loading a save, and resuming from any floor during a run. (You may prefer to use it with `--advise`, e.g. `./play --resume --advise`.)
Saves supported include:

- own runs from the mod
- Slay the Spire's own autosave (could only resume from the latest floor)
- RunResumer's saved runs

This works for runs of the Ironclad and of the Silent. The save says whose run it is, so leave `--character` out.

- **What comes back:** everything in the save (deck, relics, potions, HP, gold), the map, and the rest of the seed: the same choices meet the same fights and rewards. The game itself does not repeat two things: the cards offered by a card like Discovery, and, after a save from a fight's reward screen, what some later `?` rooms turn out to be.
- **What is refused, with the reason:** runs of the Defect and the Watcher; daily, custom and endless runs; and the save in the room after the Act 3 boss. Nothing is chosen in that room: with the three keys, take the next floor's save (or add `--advise` and click through it); without them the run ends there.

# Enjoy!
Please file issues if you encounter bugs or setup problems. I will try to help, but no guarantees.

# The Rest (Everything below is LLM-generated)

## What you see

- **The network plays** the whole run: Neow, the map, fights, rewards, shops, events, the three keys, and Act 4.
- **The win probability** (top left): a second network estimates at every map screen, and for the Ironclad a third at every turn
  of a fight, the chance that the run kills the Heart. It is drawn as a line over the run.
- **The log panel** (`L` hides it; the wheel scrolls it back through the run) lists what happened in each room: the cards offered and the one picked, what
  the shop sold, the campfire's choice. The choices between fights go by fast; this panel lets you read them.
- **The deck panel** (`C` shows it): your cards by name.
- **The control panel** (top right; it lights up under your cursor, and `H` hides it for this run): who plays, the
  search on or off (in a run started with `--search full` or `--search lite`), the hints, the panels, two sliders
  for the autoplay's pace (one for fights, one for everything else), and one for how fast the fights' animations go. The sliders, the log and
  the deck panel stay as you left them for the next run; `--delay`, `--macro-delay` and `--animation-speed` win over them.
- **The advisor** (`P`): press P in the game window and the run is yours. The network keeps thinking: its choice is
  marked on the game's own UI (a glow behind the card, a reticle on the target, the map node, the reward) with its
  probability, and alternatives it rates at 10% or more are marked fainter. Press P again to hand the run back.
  While the network plays with a delay, its choice is marked the same way before each move (with a search the choice
  is the search's and the percentages the network's own, so the mark may not have the highest; and a search longer than the
  delay leaves no time for them).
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
- **Two mods**:
  - [ModTheSpire](https://github.com/kiooeht/ModTheSpire) (3.30.0) and [BaseMod](https://github.com/daviscook477/BaseMod):
    from the Steam Workshop (subscribe, then start the game once from Steam so they download). Their GitHub release
    pages point to the Workshop, so without Steam, build them from source (Maven, JDK 8).
  - CommunicationMod is no longer needed (since version 2.2). If you have it, you can leave it installed.
- **[uv](https://docs.astral.sh/uv/)** (Python 3.11 or later; uv fetches one if needed). Nothing is compiled: the
  engine comes prebuilt for Windows (x64), macOS (Apple silicon) and
  Linux (x86_64, glibc 2.17 or later), and `uv sync` picks yours. Any other platform, Intel Macs included, builds it from
  source ("Building from source" below: install Rust and a C compiler first, then `uv sync` does the rest).
- About 310 MB of disk (more as a git clone, which holds the earlier versions too): the networks (275 MB, with this repository), the engine and numpy (30 MB). For the searches only:
  the character's two PyTorch checkpoints (120 MB, from the Releases page) and PyTorch itself (about 1 GB; on Windows its CUDA
  build, about 2 GB to download).
- **On Windows, a folder path in letters your system's language knows**: the game's Java cannot read others (Chinese letters on an
  English Windows, for example), unless the drive keeps short names. Spaces are fine.

## Install

```sh
git clone https://github.com/StS-Apotheosis/Apotheosis.git self-sts && cd self-sts
uv sync                      # numpy and the prebuilt engine for your platform (seconds, once)
uv run python setup_game.py  # finds your game and the two mods, and writes where they are to game.json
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
uv run python setup_game.py --mods ~/Downloads/sts-mods      # a folder holding the two jars
```

It copies nothing, links nothing and changes nothing in your install: it writes `game.json`, a list of paths (the
game's `desktop-1.0.jar`, the game's own Java, and the mods' jars) that you can also edit by hand; it is JSON,
so on Windows write a path's backslashes twice (`C:\\Games\\...`) or use forward slashes. `./play` starts the game's
Java from where it is, and runs the game in `bridge-game/` here with its own profile, its own settings and small
copies of the mods' jars, so your saves, your unlocks and your ModTheSpire settings are never touched. Run
`setup_game.py` again if the game or a mod moves.

To check that the network computes what it should on your machine, run
`uv run python -m sts_bridge.net models/rd9`. It replays recorded inputs through the network and exits 0 when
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
./play --language zhs        # the game in simplified Chinese, for this run (zht: traditional)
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
`--search`, 2 hours where the search is slow: on a Mac, a GTX card or the CPU, where a hard decision can take that long); `--idle-timeout SECONDS` changes that, 0 turns it off. The clock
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

**You can step in while the network plays:** play a card, end the turn, take a reward, choose a room. The network goes on from
wherever you leave it. While you have the deck, a pile, the map or a relic open, it waits until you close it (within
`--idle-timeout`, above). To take over, press P. The one thing we know it cannot follow: buying the Prismatic Shard.

## Playing with the search

`./play --search full` plays the full-strength search, `./play --search lite` a much cheaper one; add `--character silent`
for the Silent. Each character has its own networks and its own recipe for the two.

**Full.** At every decision of a fight it plays each option out to the end of the fight over 64 sampled draws of the hidden
cards (256 in the hardest fights), and between fights over at least 32 sampled futures to the end of the next fight. A second
network (the one whose name starts with `w_`) judges each of those futures by the chance that the run goes on to kill the Heart, and the
network picks with these values. In a fight, where the network's own move already comes out above 99% over 16 samples, it plays
that move without searching further, and outside boss fights the rest of that turn too (a shortcut we added after the measurements
below; by our estimate, made with an Ironclad network, it costs about 0.05 points). It starts thinking about the next move while the game
still animates the last one. Measured: the Ironclad 98.6% (4,040 of 4,096 runs); the Silent 96.5% (494 of 512 runs, with an
earlier network of hers, which wins 90.0% without the search).

**Lite.** The same search, made cheaper where it matters least: a fight that the network enters with a very good chance to win the
run is the network's own, without any search, and most others are played out over fewer samples. The Silent's elites, bosses and Act 4 keep
up to 256 samples, and an option that falls clearly behind is dropped on the way. Measured: the Ironclad 97.9% (1,959 of 2,000 runs); the Silent 96.6% (989 of 1,024 runs, with
the network in this release). The numbers are in
the character's recipe, `models/torch/recipe_lite_ironclad.json` and `recipe_lite_silent.json`.

It is our trainer's own search code, run with PyTorch, so it needs a second environment with torch in it (the
plain `.venv` stays numpy-only):

```sh
UV_PROJECT_ENVIRONMENT=.venv-torch uv sync --group bridge-torch    # torch (about 1 GB), once
./play --search lite                                              # a whole run with the cheaper search
./play --search full                                              # a whole run with the full search
./play --search full --search-device cpu                          # on the CPU (slower; exact float64 features)
```

**The device** (`--search-device`, default `auto`): Apple's GPU (MPS) on Apple silicon, an NVIDIA GPU (CUDA) on
Windows and Linux, else the CPU. On MPS a few input features are computed in float32 instead of float64 (MPS has no float64),
which can change a near-tie decision; the CPU is exact. Where it runs:
- **Apple silicon Macs**: MPS. Tested (an M1 Max).
- **Intel Macs**: not supported (PyTorch publishes no current build for them).
- **Windows and Linux**: PyTorch's build bundles CUDA 13, which needs an NVIDIA driver 580 or newer; with an older
  driver, or no NVIDIA GPU (AMD's cards are not used), `auto` runs on the CPU, which is several times slower. Untested with the game itself.
  - **RTX cards** play the search's lines in half precision, as our measurements of the full search did, two to three times as fast as at
    full precision. A move now and then differs from the full precision's, nearly always between two that are worth the same.
    Tried on Linux with an RTX 2060, a 4070 and a 5090. The first decisions take a few seconds longer, while the card records the search's
    passes, and the search takes up to 4 GB of the card's memory, or half of what is free when it starts.
  - **The GTX 16 series** plays at full precision, several times slower than an RTX card of its age.
  - **GTX 10 and older**: PyTorch no longer serves them. The search says so and runs on the CPU.

**Speed.** You want a graphics card for this, or an Apple silicon Mac: a processor alone takes hours for a cheap run. The closer the fights,
the more it searches, so runs differ a lot. Roughly how long the search thinks in an average run, on top of the game's own time:

| | Ironclad, `lite` | Ironclad, `full` | Silent, `lite` | Silent, `full` | the card timed on |
|---|---|---|---|---|---|
| NVIDIA RTX 5090 | 2 min | 5 min | 6 min | 25 min | one fight |
| NVIDIA RTX 4070 | 4 min | 10 min | 12 min | 50 min | whole runs |
| NVIDIA RTX 3060 | 8 min | 25 min | 30 min | 2 h | its specifications |
| NVIDIA RTX 2060 | 9 min | 25 min | 30 min | 2 h | one fight |
| Apple M1 Max | 25 min | 55 min | 1.5 h | 5 h | a whole run (`lite`), one fight (`full`) |
| NVIDIA GTX 1660 Super | 40 min | 2 h | 2.5 h | 9.5 h | part of a run |
| a processor alone (Ryzen 9 5900X) | 2.5 h | 8.5 h | 8.5 h | 44 h | one fight |

All of a run's searches are in it, those on the map, rewards and shops too. The times are calculated from the moves the search simulates in an
average run (about 2.4, 7.5, 7.5 and 40 million; measured in whole runs, the Ironclad's `full` alone estimated) and
the speed of the card; the last column says what that speed was timed on. A few hard runs make
up much of the averages: half of the Silent's runs with `lite` take under 19 minutes on the M1 Max, one in ten over 4 hours. The hard ones take several times as long: our first two whole
Ironclad runs with the full search on the M1 Max waited 30 and 123 minutes for it (it has become about half as fast again there since).
Single decisions can take minutes on a Mac: a run's longest with the Silent's `lite` is typically about a minute on the M1 Max, over 4 minutes in
one run of ten, and it was about 17 minutes once in 512 runs. An RTX 4070 needs about an eighth of that.
`./play` waits up to 24 hours for a run with a search; the Silent's full search on a processor alone would need more.

**The search's networks** are PyTorch checkpoints of the character's network and of its `w_` network, two files of 60 MB, too large for
the repository: download the ones of the character you play (`rd9.pt` and `W_rd9.pt`; for the Silent `silent_sbc3.pt` and
`W_silent_sbc3.pt`) from this repository's **Releases** page into `models/torch/` (beside the recipes), then check them with `shasum -a 256 models/torch/*.pt`
(`sha256sum` on Linux):

    11594bce493c0d9b1b515881c735bf8312de61149a94d4871e161a45664e6f8a  rd9.pt
    5c0d2c79b96f486cd016fcf126c49b1703f365fcf7e478b4fa4d8cb684e0a831  W_rd9.pt
    3ca56909f5e2a6b77a7bab22559c05b3bc312a46e69d5c91bcd470538baaa80f  silent_sbc3.pt
    48fe498a18889a32930fd5c50315eca973c9def10b3cede2566d97a91902d28c  W_silent_sbc3.pt

`./play` says which file is missing if one is. To rehearse without the game, the simulator plays the same
job:
`.venv-torch/bin/python -m sts_bridge.tests.fake_game models/rd9 --n 1 --ascension 20 --search full`.

## How it works

- **The mod** (`java/bridge-mod`, prebuilt as `mod/SelfStsBridge.jar`) starts the agent, sends it the game's state (the
  random number generators' states among it, which the agent needs to follow the game exactly), makes its moves through
  the game's own buttons, and draws the panels. It grew up beside
  [CommunicationMod](https://github.com/ForgottenArbiter/CommunicationMod), which did the first three until version 2.2.
- **The agent** (`python/sts_bridge`) keeps a *shadow* of the run in our engine (`crates/`, Rust). Every action is
  played in the shadow and in the game, and the two are compared after every step. The network (`models/`, run in
  numpy) reads the shadow's state and picks the next action. If the game and the shadow ever disagree though nobody
  touched the game, the agent stops the run and writes `divergence.json` in the run's folder, rather than play on from a
  state it misreads.
- **The networks** (`models/`; `python/sts_bridge/networks.json` says which one plays which character): each is a
  transformer, 8 layers of width 256, over the game's entities (cards, monsters, relics, potions, the map). Those
  named `w_...` and `v_...` are the win-probability panel's estimates at map screens and inside fights. The search
  (`--search full`, `--search lite`) uses the character's network and its `w_...` as PyTorch checkpoints (`models/torch/`, from the
  Releases page), the second to judge the lines it plays out.

## What the mod changes in the game

Nothing about how the game plays, with one exception: Secret Portal's playtime gate. The game offers the Secret Portal
event only after 800 seconds of play, and our simulator has no clock, so the mod opens that gate for the event's roll.
`./play --no-open-portal` keeps the game's rule; the agent then waits on the Act 3 map until the clock passes 800 s.
Everything else the mod does is reading state, drawing panels, making the network's moves through the game's own
buttons and keys, and, where you ask for it, showing the fights faster.

## Troubleshooting

- **"older than V2.2" or "its version cannot be read"**: `./play` plays V2.2 and newer. `./play --no-check-jar` plays
  any build; if it differs from V2.2 in a way that matters, the agent stops the run at the first difference.
- **The game doesn't start, or closes at once**: read `game.log` in the run's folder. The usual cause on Apple silicon is
  Rosetta missing for the game's own (Intel) Java (`softwareupdate --install-rosetta`). Otherwise try `--no-fast-start`.
- **The game starts, but the bot doesn't**: play through CommunicationMod, as before version 2.2. Install
  [CommunicationMod](https://github.com/ForgottenArbiter/CommunicationMod), version **1.2.1** (the Workshop or its GitHub
  releases), run `uv run python setup_game.py` again, and add `--bridge communicationmod` to your command. And please tell us.
- **"missing ..." when `./play` starts**: a path in `game.json` is no longer there (the game or a mod moved): run
  `setup_game.py` again, or correct the path in `game.json`.
- **"cannot read ... on its command line" on Windows**: the folder's path holds letters your system's language does not
  know. Move the folder to a path of plain letters, such as `C:\self-sts`.
- **A folder path with spaces** is a problem only with `--bridge communicationmod`, which splits the agent's command there: on
  macOS and Linux `./play` refuses such a path then; move the folder.
- **Windows**: we have no Windows computer with the game. Starting and stopping the game and the agent is tested on one
  with a stand-in for the game; the rest for Windows (finding Steam, the mods' settings kept in `bridge-game\home`) is
  unit-tested. If something fails, `game.log` and `agent.log` in the run's folder say where.
- **The search on an NVIDIA card**: if the search stops with a CUDA error, or its first line says that the fast passes failed, add
  `--search-plain`: the same search at full precision, two to three times slower on an RTX card. It falls back to that by itself where it
  notices that the card computes wrong or has too little free memory (then only until the memory is free again), and says so in `agent.log`. `--search-device cpu` leaves the
  card alone.
- **The mod jars**: `mod/SelfStsBridge.jar` (the mod) and `mod/SelfStsLaunch.jar` (a small launcher that tells
  ModTheSpire where your game's jar is, so nothing has to be linked or copied) are prebuilt. To build them yourself (a
  JDK 9 or later, bash), install CommunicationMod 1.2.1 (the build needs its jar), run `setup_game.py`, then `java/bridge-mod/build.sh`; it replaces the two jars in `mod/`
  (`git checkout mod` puts the prebuilt ones back).

## Repository layout

| Path | What |
|---|---|
| `play`, `play.cmd`, `setup_game.py` | start a run (macOS and Linux; Windows); find your game and the mods |
| `models/` | the networks (numpy weights and their metadata) |
| `models/torch/` | the searches' recipes; each character's two PyTorch checkpoints go here, from the Releases page (`--search full`, `--search lite`) |
| `mod/SelfStsBridge.jar`, `mod/SelfStsLaunch.jar`, `java/bridge-mod/` | the mod and its launcher, prebuilt, and their source |
| `python/sts_bridge/` | the agent: the game connection, the shadow, the network in numpy, the panels |
| `crates/`, `engine/` | the engine: the game's rules in Rust (`crates/`) and its Python package (`engine/`: `sts_env`; prebuilt for Windows, Linux and Apple silicon) |
| `python/sts_train/` | the modules of the trainer that the agent reads at play time: three for the network alone, and the search's code and the network's model for `--search full` and `--search lite` (the training code is not included) |
| `data/profile/` | the pinned game profile every run starts from, and the game jar's checksum |

## License

MIT (`LICENSE`). Slay the Spire belongs to Mega Crit, and the mods belong to their authors: see `NOTICE.md`.
