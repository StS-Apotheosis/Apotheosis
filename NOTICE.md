# Notices

**Slay the Spire** is © Mega Crit Games. This project is not affiliated with or endorsed by Mega Crit. It contains no
game files: no jar, no game code, no art, no text. To play you need your own copy of the game, which `setup_game.py`
links to (it copies nothing).

The licenses here cover only what this project wrote (its code and its trained networks). They grant no rights in Slay
the Spire's name, trademarks or content (card, relic, potion, monster and event names, and the game's numbers), which
belong to Mega Crit Games.

**The engine** (`crates/`) is an independent reimplementation of the game's rules, written so that for a given seed and
the same choices it plays exactly as the game does. Its tables (`crates/sts-generated`) record the game's identifiers
and numbers (card costs, damage, monster hit points and the like).

**ModTheSpire, BaseMod and CommunicationMod** are separate projects by their own authors, under their own licenses.
They are not included: you download them yourself (README.md; CommunicationMod only for `--bridge communicationmod`). The
bridge mod (`java/bridge-mod`, prebuilt as `mod/SelfStsBridge.jar`) is compiled against them.

**What the bridge mod takes from CommunicationMod** (github.com/ForgottenArbiter/CommunicationMod): how it tells what the
game shows and in which order the choices count (`Shown`), how it starts a run from the main menu (`Pipe`), and how the
bot reads the game's texts (`python/sts_bridge/say.py`) follow CommunicationMod's code. CommunicationMod is under this
license:

```
MIT License

Copyright (c) 2019 ForgottenArbiter

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

**RNG Fix** (Steam Workshop 2181005326, by Nichilas; source github.com/nferris165/RngFix, MIT, © 2020 nferris165) is a
separate mod and is not included: `./play --rng-fix` uses your own copy. The engine's `crates/sts-engine/src/rng/fix.rs`
reimplements the mod's seeding of the game's random streams, read from the mod as its specification, so that the engine
plays in step with a game that runs it. That part came as a contribution by DarthCalculus (the repository's pull
request #2).

**Libraries** fetched when you build: the Rust crates pyo3, numpy, rayon, serde, serde_json and mimalloc, and the
Python package numpy, each under its own license.

**The fast start** (`Kept`, in our launcher `SelfStsLaunch.jar`) follows the code of ModTheSpire's Loader (github.com/kiooeht/ModTheSpire), which is under
this license:

```
MIT License

Copyright (c) 2018 Anthony Moore

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
