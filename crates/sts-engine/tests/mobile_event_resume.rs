//! Rejoin settled event pages without replaying a choice or changing the next decision.
use sts_engine::canonical::{Value, load::extras};
use sts_engine::episode::Episode;
use sts_engine::events;
use sts_engine::game::Stop;
use sts_engine::generated::ids::{EventId, RelicId};
use sts_engine::relics::{self, Relic};
use sts_engine::rooms::Room;
use sts_engine::settle::DecisionKind;
use std::collections::BTreeSet;

fn start(id: EventId, seed: i64, asc: i32) -> Episode {
    let mut game = Episode::run(seed, asc, None, Stop::Never, Default::default()).unwrap().game;
    game.room = Room::event_room();
    game.player.c.gold = 500;
    if id == EventId::Nloth {
        let slot = game.player.relics.len();
        relics::instant_obtain_at(&mut game, Relic::make_copy(RelicId::Anchor), slot, true);
    }
    if id == EventId::Ghosts {
        game.player.c.max_hp = 74;
        game.player.c.hp = 30;
    }
    events::construct_event(&mut game, id);
    events::on_enter_room(&mut game);
    Episode::start(game).unwrap()
}

fn compare(e: &Episode) -> Result<(), String> {
    let resumed = Episode::adopt(&e.game, &e.last().state, &extras(&e.game))
        .map_err(|err| err.to_string())?;
    if resumed.last().state != e.last().state || resumed.last().legal != e.last().legal {
        return Err("state or legal inputs changed".into());
    }
    let original = &events::ev(&e.game).dialog.options;
    let rebuilt = &events::ev(&resumed.game).dialog.options;
    if original != rebuilt {
        return Err(format!("labels changed {original:?} -> {rebuilt:?}"));
    }
    for input in &e.last().legal {
        let mut before = e.clone();
        let mut after = resumed.clone();
        let expected = before.act(input).unwrap();
        let actual = after.act(input).unwrap();
        if actual.state != expected.state || actual.legal != expected.legal {
            return Err(format!("different next state for {input}"));
        }
    }
    Ok(())
}

#[test]
fn ghost_results() {
    for (asc, count) in [(0, 5), (14, 5), (15, 3), (20, 3)] {
        for (choice, max_hp, delta) in [("opt 0", 37, count), ("opt 1", 74, 0)] {
            let mut e = start(EventId::Ghosts, 100, asc);
            let size = e.game.player.master_deck.len();
            e.act(choice).unwrap();
            for _ in 0..2 {
                e = Episode::adopt(&e.game, &e.last().state, &extras(&e.game)).unwrap();
                assert_eq!(e.last().legal, ["opt 0"]);
                assert_eq!(e.game.player.c.max_hp, max_hp);
                assert_eq!(e.game.player.c.hp, 30);
                assert_eq!(e.game.player.master_deck.len(), size + delta);
            }
            e.act("opt 0").unwrap();
            assert_eq!(e.last().kind, DecisionKind::Map);
            assert_eq!(e.game.player.master_deck.len(), size + delta);
        }
    }
}

#[test]
fn match_after_removal() {
    // Use fixtures where the first two fixed positions match naturally.
    let mut cases = Vec::new();
    for seed in 100..200 {
        let mut e = start(EventId::MatchAndKeep, seed, 20);
        for action in ["opt 0", "opt 0", "opt 0", "opt 1"] {
            e.act(action).unwrap();
        }
        if e.last().legal.len() != 10 {
            continue;
        }
        for n in 0..2 {
            if n == 1 {
                e.act("opt 0").unwrap();
            }
            compare(&e).unwrap();
            cases.push(Value::obj([
                ("case", Value::str(&format!("MatchAndKeep/removed/{n}"))),
                ("seed", Value::Int(seed)), ("state", e.last().state.clone()),
                ("extras", extras(&e.game)),
            ]));
        }
        break;
    }
    assert_eq!(cases.len(), 2);
    if let Some(dest) = std::env::var_os("APO_EVENT_CASES") {
        let out = std::path::PathBuf::from(dest).with_file_name("boards.json");
        std::fs::write(out, Value::Arr(cases).to_canonical()).unwrap();
    }
}

#[test]
fn lab_reward() {
    let mut e = start(EventId::Lab, 100, 20);
    e.act("opt 0").unwrap();
    assert_eq!(e.last().kind, DecisionKind::CombatReward);
    let mut other = Episode::adopt(&e.game, &e.last().state, &extras(&e.game)).unwrap();
    assert_eq!(e.last().legal, other.last().legal);
    save_extra("Lab", &e);
    other.act("confirm").unwrap();
    assert_eq!(other.last().kind, DecisionKind::Map);
}

fn save_extra(id: &str, e: &Episode) {
    if let Some(dest) = std::env::var_os("APO_EVENT_CASES") {
        let out = std::path::PathBuf::from(dest).with_file_name(format!("{id}.json"));
        let case = Value::obj([
            ("case", Value::str(&format!("{id}/A20/100/resume"))), ("seed", Value::Int(100)),
            ("state", e.last().state.clone()), ("extras", extras(&e.game)),
        ]);
        std::fs::write(out, case.to_canonical()).unwrap();
    }
}

#[test]
fn between_colosseum_fights() {
    let mut g = start(EventId::Colosseum, 100, 20).game;
    let events::EventData::Colosseum(f) = &mut events::ev_mut(&mut g).data else { unreachable!() };
    f.screen = events::city::colosseum::CurScreen::PostCombat;
    events::reopen(&mut g);
    let e = Episode::start(g).unwrap();
    assert_eq!(e.last().legal, ["opt 0", "opt 1"]);
    compare(&e).unwrap();
    save_extra("Colosseum", &e);
}

#[test]
fn event_dialogs() {
    let mut failed = BTreeSet::new();
    let mut snapshots = Vec::new();
    let mut tested = 0;
    let mut classes = 0;
    for id in EventId::ALL {
        if matches!(id, EventId::Neow | EventId::SpireHeart) {
            continue;
        }
        classes += 1;
        let mut pages = BTreeSet::new();
        let mut checked = 0;
        let last_seed = match id {
            EventId::WheelOfChange | EventId::DeadAdventurer | EventId::ScrapOoze => 140,
            _ => 102,
        };
        for seed in 100..=last_seed {
            let asc = if seed == 101 { 0 } else { 20 };
            let mut pending = vec![(start(id, seed, asc), String::new())];
            while let Some((e, path)) = pending.pop() {
                let reward = matches!(id, EventId::CursedTome | EventId::WheelOfChange)
                    && e.last().kind == DecisionKind::CombatReward;
                if e.last().kind != DecisionKind::Event && !reward {
                    continue;
                }
                let title = format!("{id:?}/A{asc}/{seed}/{path}");
                let labels = &events::ev(&e.game).dialog.options;
                let key = format!("{asc}/{path}/{:?}/{labels:?}", e.last().kind);
                let first = pages.insert(key);
                if first {
                    checked += 1;
                    if let Err(reason) = compare(&e) {
                        println!("FAIL {title}: {reason}");
                        failed.insert(id.java_id());
                    }
                }
                if first && asc == 20 && !path.is_empty() {
                    snapshots.push(Value::obj([
                        ("case", Value::str(&title)), ("seed", Value::Int(seed)),
                        ("state", e.last().state.clone()), ("extras", extras(&e.game)),
                    ]));
                }
                if reward {
                    let mut next = e.clone();
                    next.act("confirm").unwrap();
                    pending.push((next, format!("{path}c")));
                    continue;
                }
                if path.len() >= 6 || id == EventId::KnowingSkull && path.len() >= 3 {
                    continue;
                }
                for action in &e.last().legal {
                    if let Some(button) = action.strip_prefix("opt ") {
                        let mut next = e.clone();
                        next.act(action).unwrap();
                        pending.push((next, format!("{path}{button}")));
                    }
                }
            }
        }
        tested += checked;
        println!("CLASS {id:?} {checked}");
        assert!(checked > 0);
    }
    println!("TOTAL {classes} classes, {tested} pages, {} A20 follow-ups, {} failing classes", snapshots.len(), failed.len());
    if let Some(dest) = std::env::var_os("APO_EVENT_CASES") {
        std::fs::write(dest, Value::Arr(snapshots).to_canonical()).unwrap();
    }
    assert!(failed.is_empty(), "{failed:?}");
}
