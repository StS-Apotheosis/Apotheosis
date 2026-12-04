//! Java: com/megacrit/cardcrawl/characters/ — the player (`AbstractPlayer`; the four classes,
//! `Ironclad`, `TheSilent`, `Defect` and `Watcher`, add their starting deck, relic and stats and
//! their per-class answers, which `abstract_player::create_character` and the dungeon read from
//! the generated character table by `Player::class`; a CombatSpec replaces the loadout).

pub mod abstract_player;
