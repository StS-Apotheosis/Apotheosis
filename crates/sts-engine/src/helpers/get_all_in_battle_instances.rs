//! Java: com/megacrit/cardcrawl/helpers/GetAllInBattleInstances.java

use crate::cards::CardRef;
use crate::game::Game;

/// `GetAllInBattleInstances.get(uuid)` (:9-46) into `out` (cleared first): `cardInUse` if its
/// uuid matches, then the draw, discard, exhaust, limbo and hand piles' cards with that uuid.
/// Java collects them in a `HashSet` (object identity: one entry per object); its iteration
/// order is not kept, which is sound only for callers whose per-card work does not depend on the
/// order (ModifyDamageAction, RitualDaggerAction: each card's own fields only). Java dereferences
/// `cardInUse` (an NPE when it is null): both callers run while their card is in use.
pub fn get(g: &Game, uuid: u32, out: &mut Vec<CardRef>) {
    out.clear();
    let mut add = |c: CardRef| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    let in_use = g
        .player
        .card_in_use
        .expect("GetAllInBattleInstances dereferences cardInUse");
    if g.cards[in_use].uuid == uuid {
        add(in_use);
    }
    let p = &g.player;
    for pile in [&p.draw, &p.discard, &p.exhaust, &p.limbo, &p.hand] {
        for &c in pile {
            if g.cards[c].uuid == uuid {
                add(c);
            }
        }
    }
}
