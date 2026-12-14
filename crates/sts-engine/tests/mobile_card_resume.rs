//! Rejoin a real event at every screen from the first card choice to Proceed.
use sts_engine::canonical::{Value, load::extras};
use sts_engine::episode::Episode;
use sts_engine::events;
use sts_engine::game::Stop;
use sts_engine::generated::ids::EventId::{self, *};
use sts_engine::generated::ids::{PotionId, RelicId};
use sts_engine::potions;
use sts_engine::relics::Relic;
use sts_engine::rooms::Room;
use sts_engine::settle::DecisionKind;
use std::collections::BTreeSet;

fn event(id: EventId, seed: i64) -> Episode {
    let mut game = Episode::run(seed, 20, None, Stop::Never, Default::default()).unwrap().game;
    game.room = Room::event_room();
    game.player.c.gold = 500;
    events::construct_event(&mut game, id);
    events::on_enter_room(&mut game);
    Episode::start(game).unwrap()
}

fn compare_rejoin(e: &Episode) -> Result<(), String> {
    let other = Episode::adopt(&e.game, &e.last().state, &extras(&e.game))
        .map_err(|err| err.to_string())?;
    if other.last().state != e.last().state || other.last().legal != e.last().legal {
        return Err("state or legal inputs differ after adoption".into());
    }
    for input in &e.last().legal {
        let mut resumed = Episode::adopt(&e.game, &e.last().state, &extras(&e.game)).unwrap();
        let mut original = e.clone();
        let expected = original.act(input).unwrap();
        let actual = resumed.act(input).unwrap();
        if actual.state != expected.state || actual.legal != expected.legal {
            return Err(format!("next state differs for {input}"));
        }
    }
    Ok(())
}

#[test]
fn combat_card_choices() {
    let mut map = Episode::run(100, 20, None, Stop::Never, Default::default()).unwrap();
    for _ in 0..12 {
        if map.last().kind == DecisionKind::Map { break; }
        let first = map.last().legal[0].clone();
        map.act(&first).unwrap();
    }
    assert_eq!(map.last().kind, DecisionKind::Map);
    let room = map.last().legal[0].clone();
    let mut toolbox = map.clone();
    let slot = toolbox.game.player.relics.len();
    sts_engine::relics::instant_obtain_at(&mut toolbox.game, Relic::make_copy(RelicId::Toolbox), slot, true);
    toolbox.act(&room).unwrap();
    assert_eq!(toolbox.last().kind, DecisionKind::CardChoice);
    assert_eq!(toolbox.last().legal.len(), 3);
    compare_rejoin(&toolbox).unwrap();
    let mut snapshots = Vec::new();
    let mut record = |name: &str, e: &Episode| {
        snapshots.push(Value::obj([
            ("case", Value::str(name)), ("seed", Value::Int(100)),
            ("state", e.last().state.clone()), ("extras", extras(&e.game)),
        ]));
    };
    record("Toolbox", &toolbox);
    for input in &toolbox.last().legal {
        let mut resumed = Episode::adopt(&toolbox.game, &toolbox.last().state, &extras(&toolbox.game)).unwrap();
        resumed.act(input).unwrap();
        assert_eq!(resumed.last().kind, DecisionKind::CombatTurn);
        assert_eq!(resumed.game.player.hand.len(), 6);
        assert!(resumed.last().legal.iter().any(|s| s.starts_with("play ")));
    }
    for id in [PotionId::AttackPotion, PotionId::SkillPotion, PotionId::PowerPotion, PotionId::ColorlessPotion] {
        let mut e = map.clone();
        e.game.player.potions[0] = Some(potions::new(id));
        e.act(&room).unwrap();
        e.act("potion 0 tn").unwrap();
        assert_eq!(e.last().kind, DecisionKind::CardChoice);
        compare_rejoin(&e).unwrap_or_else(|err| panic!("{id:?}: {err}"));
        record(id.java_id(), &e);
    }
    if let Some(dest) = std::env::var_os("APO_QA_CASES") {
        std::fs::write(std::path::PathBuf::from(dest).with_file_name("combat-cases.json"),
            Value::Arr(snapshots).to_canonical()).unwrap();
    }
}

#[test]
fn choices_before_pickers() {
    for id in [Designer, SensoryStone, TheWomanInBlue, GoldenWing, BonfireElementals,
               Beggar, NoteForYourself, WheelOfChange, Falling, MatchAndKeep] {
        let mut e = event(id, 100);
        e.act("opt 0").unwrap();
        compare_rejoin(&e).unwrap_or_else(|err| panic!("{id:?}: {err}"));
        if id == MatchAndKeep {
            e.act("opt 0").unwrap();
            assert_eq!(e.last().kind, DecisionKind::MatchGame);
            compare_rejoin(&e).unwrap();
            e.act("opt 0").unwrap();
            compare_rejoin(&e).unwrap();
        }
        if id == Falling {
            let option = e.last().legal[0].clone();
            e.act(&option).unwrap();
            compare_rejoin(&e).unwrap();
        }
    }
}

#[test]
fn event_card_choices() {
    let mut tested = 0;
    let mut failed = 0;
    let mut seen = BTreeSet::new();
    let mut snapshots = Vec::new();
    let cases: &[(EventId, &[usize])] = &[
        (TheCleric, &[1]), (GoldenWing, &[0, 0]), (LivingWall, &[0]), (LivingWall, &[1]),
        (LivingWall, &[2]), (BackToBasics, &[0]), (Beggar, &[0, 0]), (DrugDealer, &[1]),
        (TheLibrary, &[0]), (AccursedBlacksmith, &[0]), (BonfireElementals, &[0, 0]),
        (Designer, &[0, 0]), (Designer, &[0, 1]), (Designer, &[0, 2]), (Duplicator, &[0]),
        (NoteForYourself, &[0, 0]), (Purifier, &[0]), (Transmorgrifier, &[0]), (UpgradeShrine, &[0]),
        (WheelOfChange, &[0, 0, 0]), (SensoryStone, &[0, 0]), (SensoryStone, &[0, 1]),
        (SensoryStone, &[0, 2]),
    ];
    for &(id, path) in cases {
        let mut covered = false;
        for seed in 100..150 {
            let mut e = event(id, seed);
            for &index in path {
                let input = format!("opt {index}");
                if !e.last().legal.contains(&input) { break; }
                e.act(&input).unwrap();
            }
            let first = &e.last().state;
            let ui = first.get("ui").unwrap();
            let screen = ui.get("screen").unwrap().as_str().unwrap();
            if screen != "GRID" && !(id == SensoryStone && screen == "COMBAT_REWARD") {
                if seed == 100 {
                    println!("No grid on first try {id:?} {path:?}: {screen} {:?}", e.last().legal);
                }
                continue;
            }
            let tag = format!("{id:?}-{path:?}");
            let detail = first.get("room").unwrap().get("event").unwrap();
            let variant = format!("{tag}:{}",detail.get("f").unwrap().to_canonical());
            if id == Designer && !seen.insert(variant) {continue;}
            covered = true;
            println!("CASE {tag} {}",detail.to_canonical());
            snapshots.push(Value::obj([
                ("case", Value::str(&tag)), ("seed", Value::Int(seed)),
                ("state", first.clone()), ("extras",extras(&e.game)),
            ]));
            for _ in 0..16 {
                let screen = e.last().state.get("ui").unwrap().get("screen").unwrap().as_str().unwrap();
                if screen == "MAP" {break;}
                tested += 1;
                if let Err(reason) = compare_rejoin(&e) {
                    failed += 1;
                    println!("FAIL {id:?} {screen} {reason}");
                }
                let input = e.last().legal.iter().find(|x| x.starts_with("pick ") || x.starts_with("opt "))
                    .or_else(|| e.last().legal.first()).unwrap().clone();
                e.act(&input).unwrap();
            }
            assert_eq!(e.last().state.get("ui").unwrap().get("screen").unwrap().as_str(),Some("MAP"),"{tag}");
            if id != Designer {break;}
        }
        if !covered {
            failed += 1;
            println!("FAIL no matching card selection for {id:?} {path:?}");
        }
    }
    println!("tested {tested} checkpoints ({} scenarios), failed {failed}", snapshots.len());
    if let Some(dest) = std::env::var_os("APO_QA_CASES") {
        std::fs::write(dest, Value::Arr(snapshots).to_canonical()).unwrap();
    }
    assert_eq!(failed, 0);
}
