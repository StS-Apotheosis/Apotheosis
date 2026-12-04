//! Java: com/megacrit/cardcrawl/events/shrines/ — the shrines and the special one-time events
//! Act 1 can reach (`Exordium.initializeShrineList`, `AbstractDungeon.initializeSpecialOneTimeEventList`
//! with `getShrine`'s per-act conditions; `generated::lists::ACTS[0].shrines`,
//! `SPECIAL_ONE_TIME_EVENTS`), and the one-time Designer, Duplicator and N'loth, which need TheCity
//! or TheBeyond (M5; Knowing Skull and The Joust are `events::city`'s, Secret Portal
//! `events::beyond`'s).

pub mod accursed_blacksmith;
pub mod bonfire;
pub mod designer;
pub mod duplicator;
pub mod face_trader;
pub mod fountain_of_curse_removal;
pub mod gold_shrine;
pub mod gremlin_match_game;
pub mod gremlin_wheel_game;
pub mod lab;
pub mod nloth;
pub mod note_for_yourself;
pub mod purification_shrine;
pub mod transmogrifier;
pub mod upgrade_shrine;
pub mod we_meet_again;
pub mod woman_in_blue;
