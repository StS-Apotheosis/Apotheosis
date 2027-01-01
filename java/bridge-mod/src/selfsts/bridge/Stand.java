package selfsts.bridge;

import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.cards.Soul;
import com.megacrit.cardcrawl.cards.SoulGroup;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import com.megacrit.cardcrawl.vfx.FastCardObtainEffect;
import com.megacrit.cardcrawl.vfx.cardManip.ShowCardAndObtainEffect;
import com.megacrit.cardcrawl.vfx.combat.BattleStartEffect;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import selfsts.decisions.Decisions;
import selfsts.decisions.Quiet;

/**
 * Where the game stands after one of this mod's own moves, in one piece (step 4a of a bridge of our own; only under {@link
 * OwnHands}): {@code selfsts.at} in the first message after the move, {@code {n, kind, legal, quiet, flying, canon}}: the
 * moves made so far, the decision, its legal inputs in the engine's words (sorted, joined by commas), and the whole canonical
 * state ({@link CanonReply}'s members), so that the agent has nothing to ask for, to wait for or to translate.
 *
 * <p>At full speed the decision stands while cards still fly. {@code quiet} says whether nothing is under way (the oracle's own
 * test); {@code flying} names the cards whose soul is, as {@code pile:position} in the state's own lists ({@code discard:3}):
 * the soul resets its card's cost of the turn when it lands (J:cards/Soul.java), the one thing of play that is still to
 * come. What else may differ meanwhile the state itself says (a monster's {@code pending_death}, the battle's banner among
 * the effects): {@code python/sts_bridge/stand.py} holds the list, measured in the oracle.
 */
final class Stand {
  private Stand() {}

  private static long told = -1;
  private static Field souls;

  /** Adds {@code at} to {@code selfsts}, once after each move (and once at the start), where a decision stands. */
  static void put(Map<String, Object> mod, Decisions live, long moves) {
    if (moves == told) {
      return;
    }
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    try {
      if (Quiet.live() != null || unfinished()) {
        return;
      }
      Decisions.Decision d = live.detect();
      if (d == null) {
        return;
      }
      m.put("n", moves);
      m.put("kind", d.kind);
      m.put("legal", String.join(",", new TreeSet<>(d.legal.keySet())));
      m.put("quiet", Quiet.blocker(false) == null);
      m.put("flying", flying());
      Map<String, Object> canon = CanonReply.unasked(moves);
      if (canon == null) {
        return;
      }
      m.put("canon", canon);
    } catch (Throwable t) {
      m.put("error", CanonReply.describe(t));
    }
    told = moves;
    mod.put("at", m);
  }

  /**
   * Whether something of play is still to come that a decision must not go before; the report waits for it, as the agent did:
   * a card on its way into the deck (until it is there, neither is what relics give for it), and the monsters' intents at a
   * battle's start, which its banner makes (J:vfx/combat/BattleStartEffect.java): cards read them (Spot Weakness asks
   * {@code getIntentBaseDmg() >= 0}, -1 until then), so a card played before would do something else.
   */
  static boolean unfinished() {
    for (List<AbstractGameEffect> l : Arrays.asList(AbstractDungeon.effectList, AbstractDungeon.effectsQueue,
        AbstractDungeon.topLevelEffects, AbstractDungeon.topLevelEffectsQueue)) {
      for (AbstractGameEffect e : l) {
        if (!e.isDone && (e instanceof ShowCardAndObtainEffect || e instanceof FastCardObtainEffect || e instanceof BattleStartEffect && blank())) {
          return true;
        }
      }
    }
    return false;
  }

  /** Whether a monster that is there has no intent yet. */
  private static boolean blank() {
    if (AbstractDungeon.getMonsters() == null) {
      return false;
    }
    for (AbstractMonster m : AbstractDungeon.getMonsters().monsters) {
      if (m.intent == AbstractMonster.Intent.DEBUG && !m.isDeadOrEscaped()) {
        return true;
      }
    }
    return false;
  }

  /** The cards of the piles whose soul is under way, {@code pile:position}. */
  @SuppressWarnings("unchecked")
  static List<String> flying() throws ReflectiveOperationException {
    List<String> out = new ArrayList<>();
    AbstractPlayer p = AbstractDungeon.player;
    if (p == null || AbstractDungeon.currMapNode == null || AbstractDungeon.getCurrRoom() == null || AbstractDungeon.getCurrRoom().souls == null) {
      return out;
    }
    if (souls == null) {
      souls = SoulGroup.class.getDeclaredField("souls");
      souls.setAccessible(true);
    }
    CardGroup[] piles = {p.hand, p.drawPile, p.discardPile, p.exhaustPile, p.limbo};
    String[] names = {"hand", "draw", "discard", "exhaust", "limbo"};
    for (Soul s : (ArrayList<Soul>) souls.get(AbstractDungeon.getCurrRoom().souls)) {
      if (s.isReadyForReuse || s.card == null) {
        continue;
      }
      for (int k = 0; k < piles.length; k++) {
        List<AbstractCard> g = piles[k].group;
        for (int i = 0; i < g.size(); i++) {
          if (g.get(i) == s.card) {
            out.add(names[k] + ":" + i);
          }
        }
      }
    }
    return out;
  }
}
