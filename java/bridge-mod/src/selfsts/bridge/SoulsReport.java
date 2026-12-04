package selfsts.bridge;

import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.cards.Soul;
import com.megacrit.cardcrawl.cards.SoulGroup;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import com.megacrit.cardcrawl.vfx.cardManip.ExhaustCardEffect;
import com.megacrit.cardcrawl.vfx.cardManip.ShowCardAndAddToDiscardEffect;
import com.megacrit.cardcrawl.vfx.cardManip.ShowCardAndAddToDrawPileEffect;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.LinkedHashSet;
import java.util.List;

/**
 * The combat cards whose soul has not landed yet (version 11: {@code selfsts.souls}, the cards' uuids): each card an
 * unlanded soul of the room carries ({@code Soul.isReadyForReuse} false; J:cards/SoulGroup.java:163-169, 192-199), and
 * each card a {@code ShowCardAndAddToDiscardEffect} or {@code ShowCardAndAddToDrawPileEffect} still holds (not yet
 * done: its soul starts when its 1.5 s are up, J:vfx/cardManip/ShowCardAndAddToDiscardEffect.java:83-89), counted only
 * when that very object lies in one of the player's combat piles (hand, draw, discard, exhaust, limbo: an effect that
 * holds a copy resets the copy alone). Version 12 adds each card an {@code ExhaustCardEffect} still holds: its 1.0 s
 * end runs {@code resetAttributes()} on the card wherever it lies (J:vfx/cardManip/ExhaustCardEffect.java:13-17,
 * 35-42), so Exhume's pick of a skill under Corruption, whose cost it set to 0 for the turn, gets its full cost back in
 * the game if the effect ends after the pick (the agent's {@code PileResets} waits on it before Exhume).
 *
 * <p>Why: a soul whose card has left its pile ends at its next update and resets the card wherever it now lies
 * ({@code clearPowers}: {@code costForTurn = cost}; J:cards/Soul.java:183-260), so Liquid Memories' pick of a card whose
 * soul still flies loses the potion's cost 0 in the game, where the engine (R-SOUL) lands every soul at once. The agent
 * ({@code python/sts_bridge/agent.py} {@code DiscardSouls}) waits before Liquid Memories until no card of the discard
 * pile is listed. Observation only: it reads the room's souls and the effect lists, changes nothing.
 *
 * <p>The souls list and the effects' cards are private: read by reflection (build.sh's AnchorCheck checks the three
 * fields in the game jar). Any failure gives null (Gson drops it: no {@code souls} key), and the agent then waits by
 * the clock as with an older mod.
 */
public final class SoulsReport {
  private SoulsReport() {}

  private static Field soulsField;
  private static Field discardCard;
  private static Field drawPileCard;
  private static Field exhaustCard;
  private static boolean failed;

  private static Field field(Class<?> c, String name) throws NoSuchFieldException {
    Field f = c.getDeclaredField(name);
    f.setAccessible(true);
    return f;
  }

  /** The uuids (class docs), or null when the game cannot be read (logged once). Empty out of a room. */
  public static List<String> pending() {
    if (failed) {
      return null;
    }
    try {
      if (soulsField == null) {
        soulsField = field(SoulGroup.class, "souls");
        discardCard = field(ShowCardAndAddToDiscardEffect.class, "card");
        drawPileCard = field(ShowCardAndAddToDrawPileEffect.class, "card");
        exhaustCard = field(ExhaustCardEffect.class, "c");
      }
      ArrayList<String> out = new ArrayList<>();
      AbstractPlayer p = AbstractDungeon.player;
      if (p == null || AbstractDungeon.currMapNode == null) {
        return out;
      }
      AbstractRoom room = AbstractDungeon.getCurrRoom();
      if (room == null || room.souls == null) {
        return out;
      }
      IdentityHashMap<AbstractCard, Boolean> piles = new IdentityHashMap<>();
      for (CardGroup g : new CardGroup[] {p.hand, p.drawPile, p.discardPile, p.exhaustPile, p.limbo}) {
        if (g != null) {
          for (AbstractCard c : g.group) {
            piles.put(c, Boolean.TRUE);
          }
        }
      }
      LinkedHashSet<String> uuids = new LinkedHashSet<>();
      @SuppressWarnings("unchecked")
      ArrayList<Soul> souls = (ArrayList<Soul>) soulsField.get(room.souls);
      for (Soul s : souls) {
        if (!s.isReadyForReuse && s.card != null && piles.containsKey(s.card)) {
          uuids.add(s.card.uuid.toString());
        }
      }
      for (List<AbstractGameEffect> list : new List[] {AbstractDungeon.topLevelEffects,
          AbstractDungeon.topLevelEffectsQueue, AbstractDungeon.effectList, AbstractDungeon.effectsQueue}) {
        for (AbstractGameEffect e : list) {
          Field f = e instanceof ShowCardAndAddToDiscardEffect ? discardCard
              : e instanceof ShowCardAndAddToDrawPileEffect ? drawPileCard
              : e instanceof ExhaustCardEffect ? exhaustCard : null;
          if (f == null || e.isDone) {
            continue;
          }
          AbstractCard c = (AbstractCard) f.get(e);
          if (c != null && piles.containsKey(c)) {
            uuids.add(c.uuid.toString());
          }
        }
      }
      out.addAll(uuids);
      return out;
    } catch (Throwable t) {
      failed = true;
      System.err.println("selfsts: the souls report is off after " + t);
      return null;
    }
  }
}
