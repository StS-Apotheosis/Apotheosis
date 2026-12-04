# Notices

**Slay the Spire** is © Mega Crit Games. This project is not affiliated with or endorsed by Mega Crit. It contains no
game files: no jar, no game code, no art, no text. To play you need your own copy of the game, which `setup_game.py`
links to (it copies nothing).

**The engine** (`crates/`) is an independent reimplementation of the game's rules, written so that for a given seed and
the same choices it plays exactly as the game does. Its tables (`crates/sts-generated`) record the game's identifiers
and numbers (card costs, damage, monster hit points and the like).

**ModTheSpire, BaseMod and CommunicationMod** are separate projects by their own authors, under their own licenses.
They are not included: you download them yourself (README.md). The bridge mod (`java/bridge-mod`, prebuilt as
`mod/SelfStsBridge.jar`) is compiled against them and contains none of their code.

**Libraries** fetched when you build: the Rust crates pyo3, numpy, rayon, serde, serde_json and mimalloc, and the
Python package numpy, each under its own license.
