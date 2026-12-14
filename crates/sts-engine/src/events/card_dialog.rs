//! Restore the page beneath a card picker without replaying the button that opened it.
//! Replaying the button would charge gold, roll rewards or apply an effect a second time.
use super::{EventData, PROCEED_LABEL, beyond, city, ev, ev_mut, exordium, shrines};
use crate::game::Game;
use crate::generated::enums::CurrentScreen;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    Upgrade,
    Transform,
    Purge,
    Single,
    Pair,
    Reward,
    Closed,
}

/// A spin or a face-down board hides its dialog. The mobile bridge reports the
/// clickable group positions even when a matched pair has left the board.
pub(super) fn restore_hidden(g: &mut Game) -> Result<bool, &'static str> {
    if g.ui.is_screen_up {
        return Ok(false);
    }
    match &mut ev_mut(g).data {
        EventData::WheelOfChange(f) if f.screen == shrines::gremlin_wheel_game::CurScreen::Intro
            && f.start_spin && !f.button_pressed => {
            // Hiding an image dialog keeps its first button until the spin resolves.
            ev_mut(g).dialog.add_option(0, &[], false);
            Ok(true)
        }
        EventData::MatchAndKeep(f) if f.screen == shrines::gremlin_match_game::CurScreen::Play
            && !f.game_done && f.attempt_count > 0 => {
            if f.cards.is_empty() || f.cards.len() + 2 * f.matched_cards.len() != 12
                || f.cards_matched != f.matched_cards.len() as i32
                || f.card_flipped != f.chosen_card.is_some()
            {
                return Err("inconsistent match board");
            }
            f.flipped = vec![true; f.cards.len()];
            f.revealed = vec![false; f.cards.len()];
            if f.card_flipped {
                let pos = f.cards.iter().position(|c| Some(*c) == f.chosen_card)
                    .ok_or("flipped card missing from the board")?;
                f.flipped[pos] = false;
                f.revealed[pos] = true;
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub(super) fn restore(g: &mut Game) -> Result<bool, &'static str> {
    use Picker::*;
    use exordium::living_wall::Choice;
    use shrines::designer::OptionChosen;

    let e = ev(g);
    let (label, picker) = match &e.data {
        EventData::Falling(f) if f.screen == beyond::falling::CurScreen::Result => (7, Closed),
        EventData::MatchAndKeep(f) => match f.screen {
            shrines::gremlin_match_game::CurScreen::RuleExplanation => {
                let f = shrines::gremlin_match_game::GremlinMatchGame::f_mut(g);
                f.flipped = vec![false; f.cards.len()];
                f.revealed = vec![false; f.cards.len()];
                (2, Closed)
            }
            shrines::gremlin_match_game::CurScreen::Complete => (1, Closed),
            _ => return Ok(false),
        },
        EventData::TheCleric(_) if e.screen_num == 99 => (PROCEED_LABEL, Purge),
        EventData::GoldenWing(f) => match f.screen {
            exordium::golden_wing::CurScreen::Purge => (8, Closed),
            exordium::golden_wing::CurScreen::Map => (7, if f.purge_result { Purge } else { Closed }),
            _ => return Ok(false),
        },
        EventData::LivingWall(f) if f.screen == exordium::living_wall::CurScreen::Result => {
            let selection = match f.choice {
                Some(Choice::Forget) => Purge,
                Some(Choice::Change) => Transform,
                Some(Choice::Grow) => Upgrade,
                None => return Err("Living Wall selection without a choice"),
            };
            (6, if f.pick_card { selection } else { Closed })
        }
        EventData::BackToBasics(f) if f.screen == city::back_to_basics::CurScreen::Complete => (3, Single),
        EventData::Beggar(f) => match f.screen {
            Some(city::beggar::CurScreen::GaveMoney) => (4, Closed),
            Some(city::beggar::CurScreen::Leave) => (5, Purge),
            _ => return Ok(false),
        },
        EventData::DrugDealer(f) if f.screen_num == 1 => (3, if f.cards_selected { Closed } else { Pair }),
        EventData::AccursedBlacksmith(f) if f.screen_num == 2 => (2, if f.pick_card { Upgrade } else { Closed }),
        EventData::BonfireElementals(f) => match f.screen {
            shrines::bonfire::CurScreen::Choose => (2, if f.card_select { Purge } else { Closed }),
            shrines::bonfire::CurScreen::Complete => (1, Closed),
            _ => return Ok(false),
        },
        EventData::Designer(f) if f.cur_screen == shrines::designer::CurrentScreen::Done => {
            let selection = match f.option {
                Some(OptionChosen::Upgrade) => Upgrade,
                Some(OptionChosen::Remove | OptionChosen::RemoveAndUpgrade) => Purge,
                Some(OptionChosen::Transform) => Pair,
                _ => Closed,
            };
            (14, selection)
        }
        EventData::Duplicator(f) if f.screen_num == 2 => (1, Single),
        EventData::NoteForYourself(f) if f.screen == shrines::note_for_yourself::CurScreen::Complete => {
            (4, if f.card_select { Single } else { Closed })
        }
        EventData::Purifier(f) if f.screen == shrines::purification_shrine::CurScreen::Complete => (1, Purge),
        EventData::Transmorgrifier(f) if f.screen == shrines::transmogrifier::CurScreen::Complete => (1, Transform),
        EventData::UpgradeShrine(f) if f.screen == shrines::upgrade_shrine::CurScreen::Complete => (1, Upgrade),
        EventData::CursedTome(f) if f.screen == city::cursed_tome::CurScreen::End
            && g.ui.screen == CurrentScreen::CombatReward => (7, Reward),
        EventData::WheelOfChange(f) if f.screen == shrines::gremlin_wheel_game::CurScreen::Leave => {
            (8, if f.purge_result { Purge } else if f.result == 1 { Reward } else { Closed })
        }
        EventData::SensoryStone(f) if f.screen == beyond::sensory_stone::CurScreen::Leave => (4, Reward),
        EventData::TheWomanInBlue(f) if f.screen == shrines::woman_in_blue::CurScreen::Result => (4, Reward),
        _ => return Ok(false),
    };

    match g.ui.screen {
        CurrentScreen::Grid => {
            let grid = &g.ui.grid;
            if matches!(picker, Closed | Reward)
                || grid.deck_target.is_none()
                || grid.is_just_for_confirming
                || grid.num_cards != if picker == Pair { 2 } else { 1 }
                || grid.for_upgrade != (picker == Upgrade)
                || grid.for_purge != (picker == Purge)
                || grid.for_transform != (picker == Transform)
            {
                return Err("event and deck picker disagree");
            }
        }
        CurrentScreen::CombatReward | CurrentScreen::CardReward if picker == Reward => {}
        CurrentScreen::None => {}
        _ => return Err("unexpected screen above event dialog"),
    }
    ev_mut(g).dialog.add_option(label, &[], false);
    Ok(true)
}
