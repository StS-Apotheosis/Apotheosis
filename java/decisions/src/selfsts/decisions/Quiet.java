package selfsts.decisions;

import com.megacrit.cardcrawl.cards.SoulGroup;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.relics.Astrolabe;
import com.megacrit.cardcrawl.relics.BottledFlame;
import com.megacrit.cardcrawl.relics.BottledLightning;
import com.megacrit.cardcrawl.relics.BottledTornado;
import com.megacrit.cardcrawl.relics.DollysMirror;
import com.megacrit.cardcrawl.relics.EmptyCage;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import java.lang.reflect.Field;
import java.util.List;
import selfsts.canon.Canon;
import selfsts.canon.R;

/**
 * Q (docs/DESIGN.md §4.11; protocol.md §6.2): whether the game stands still, so that a decision
 * {@link Decisions#detect} finds is the player's to make now. Reads only. Shared as
 * {@link Decisions} is.
 */
public final class Quiet {
  private Quiet() {}

  private static final Field ANIM_WAIT_TIMER = R.field(MapRoomNode.class, "animWaitTimer");

  /**
   * Q (DESIGN §4.11) on Java state; null if quiescent, else the first blocker's name.
   * {@code deferredHeld}: whether someone holds the DEFERRED effects back and completes them at the
   * decision, as the oracle's O12 does; they are then not a clause. Without it (the live game; the
   * O12 check's CANON−O12 and NATURAL arms, M1 plan Decision 7) Q waits for them to complete
   * naturally, as it waits for IMMEDIATE ones, except one created done (an Omamori-negated
   * ShowCardAndObtainEffect, J:vfx/cardManip/ShowCardAndObtainEffect.java:24-29): it has nothing
   * left to complete and stays in its list until that list's next visit, in every arm alike
   * (DESIGN §4.7).
   */
  public static String blocker(boolean deferredHeld) {
    return blocker(deferredHeld, false);
  }

  /**
   * What still blocks a player at full speed (`Decisions`' {@code live}; the oracle never asks it): Q without what only
   * draws: cards on their way (souls, the DEFERRED effects), and a monster that dies or flees while the fight goes on.
   */
  public static String live() {
    return blocker(true, true);
  }

  private static String blocker(boolean deferredHeld, boolean live) {
    if (CardCrawlGame.mode != CardCrawlGame.GameMode.GAMEPLAY) return "mode";
    if (CardCrawlGame.dungeonTransitionScreen != null || CardCrawlGame.dungeon == null) return "transition";
    // isFadingOut, never waitingOnFadeOut: that one is cleared only in dungeon constructors (T4).
    if (AbstractDungeon.isFadingOut) return "fadeOut";
    // The live game looks at every update, this one's middle included: with FAST_MODE the fade of an act's end is over in one,
    // and the beaten act's last room stands there once more before the next act is made (bridge_1798792842).
    if (live && AbstractDungeon.isDungeonBeaten) return "actEnd";
    // Oracle readiness: a room-entry fade-in still running. fadeOut() starts only once fadeTimer is
    // 0 (J:dungeons/AbstractDungeon.java:2668-2681), so a map pick made during the fade-in is lost:
    // its node's animWaitTimer expires, nextRoomTransitionStart() calls fadeOut(), which does nothing.
    // The fade-in lasts 0.001 s with FAST_MODE on and 0.8 s with it off (:2655-2666).
    if (AbstractDungeon.isFadingIn) return "fadeIn";
    if (AbstractDungeon.currMapNode == null) return "noRoom";
    // R-GATE: a picked map node's 0.25 s animWaitTimer (J:map/MapRoomNode.java:178-203, 262) runs
    // before the transition starts; no decision in between.
    if (AbstractDungeon.map != null) {
      for (List<MapRoomNode> row : AbstractDungeon.map) {
        for (MapRoomNode n : row) {
          if (R.getFloat(ANIM_WAIT_TIMER, n) != 0.0F) {
            return "mapNodeWait";
          }
        }
      }
    }
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    if (r == null) return "noRoom";
    for (List<AbstractGameEffect> l : effectLists()) {
      for (AbstractGameEffect e : l) {
        Effect info = EFFECTS.get(e.getClass());
        String timing = info.timing;
        if (timing == null || timing.equals("CTOR") || (timing.equals("DEFERRED") && (deferredHeld || e.isDone))) {
          continue;
        }
        String n = info.name;
        // A PROCESS effect waiting for its own grid belongs to the GRID decision (Q item 2).
        if ((n.equals("CampfireSmithEffect") || n.equals("CampfireTokeEffect"))
            && AbstractDungeon.screen == AbstractDungeon.CurrentScreen.GRID) {
          continue;
        }
        return "effect:" + n;
      }
    }
    if (!AbstractDungeon.player.relicsDoneAnimating()) return "relicAnim";
    if (!r.relics.isEmpty()) return "roomRelics";
    if (!live && SoulGroup.isActive()) return "souls";
    if (AbstractDungeon.screen != AbstractDungeon.CurrentScreen.GRID
        && !AbstractDungeon.gridSelectScreen.selectedCards.isEmpty()
        && gridSelectionConsumerRuns()) {
      return "gridSelectionPending";
    }
    if (r.phase == AbstractRoom.RoomPhase.COMBAT) {
      if (AbstractRoom.waitTimer > 0.0F) return "combatStart";
      if (roomUpdateRuns() && r.monsters != null) {
        for (AbstractMonster m : live ? java.util.Collections.<AbstractMonster>emptyList() : r.monsters.monsters) {
          if (m.isDying && !m.isDead) return "dying";
          if (m.isEscaping && !m.escaped) return "escaping";
        }
        if (AbstractDungeon.player.isEscaping) return "playerEscaping";
      }
      if (r.isBattleOver) return "endBattle";
    }
    return null;
  }

  /**
   * Q item 6's consumers of a closed grid's selection: whether one of them runs in the coming
   * frames on the current screen (the engine's {@code settle::grid_selection_consumer_runs}, which
   * cites the Java). The room's update ({@link #roomUpdateRuns}: combat's resumed action, the
   * events' polls, ShopRoom.updatePurge), the shop screen's update at SHOP
   * (ShopScreen.updatePurge), or a held relic's update() poll that would take the selection as it
   * stands: overlayMenu.update() calls every relic's update() on every screen
   * (J:dungeons/AbstractDungeon.java:2281, J:core/OverlayMenu.java:59-63). Elsewhere (COMBAT_REWARD,
   * CARD_REWARD, MAP) nothing reads the selection until an input changes the screen: Cauldron's
   * reward screen in a shop takes the purge grid's confirm back to COMBAT_REWARD
   * (J:dungeons/AbstractDungeon.java:2512-2516), where only combatRewardScreen.update() runs.
   */
  private static boolean gridSelectionConsumerRuns() {
    if (roomUpdateRuns() || AbstractDungeon.screen == AbstractDungeon.CurrentScreen.SHOP) {
      return true;
    }
    int n = AbstractDungeon.gridSelectScreen.selectedCards.size();
    for (AbstractRelic r : AbstractDungeon.player.relics) {
      if (RelicPolls.armed(r, n)) {
        return true;
      }
    }
    return false;
  }

  /** The guards of the relics' update() polls on gridSelectScreen.selectedCards (loaded lazily). */
  private static final class RelicPolls {
    private static final Field BOTTLED_FLAME = R.field(BottledFlame.class, "cardSelected");
    private static final Field BOTTLED_LIGHTNING = R.field(BottledLightning.class, "cardSelected");
    private static final Field BOTTLED_TORNADO = R.field(BottledTornado.class, "cardSelected");
    private static final Field DOLLYS_MIRROR = R.field(DollysMirror.class, "cardSelected");
    private static final Field ASTROLABE = R.field(Astrolabe.class, "cardsSelected");
    private static final Field EMPTY_CAGE = R.field(EmptyCage.class, "cardsSelected");

    /** Whether r's poll would consume a selection of n cards now. */
    static boolean armed(AbstractRelic r, int n) {
      if (r instanceof BottledFlame) { // J:relics/BottledFlame.java:66
        return n > 0 && !flag(BOTTLED_FLAME, r);
      }
      if (r instanceof BottledLightning) { // J:relics/BottledLightning.java:66
        return n > 0 && !flag(BOTTLED_LIGHTNING, r);
      }
      if (r instanceof BottledTornado) { // J:relics/BottledTornado.java:67
        return n > 0 && !flag(BOTTLED_TORNADO, r);
      }
      if (r instanceof DollysMirror) { // J:relics/DollysMirror.java:38
        return n == 1 && !flag(DOLLYS_MIRROR, r);
      }
      if (r instanceof Astrolabe) { // J:relics/Astrolabe.java:51
        return n == 3 && !flag(ASTROLABE, r);
      }
      if (r instanceof EmptyCage) { // J:relics/EmptyCage.java:54
        return n == 2 && !flag(EMPTY_CAGE, r);
      }
      return false;
    }

    private static boolean flag(Field f, AbstractRelic r) {
      return (Boolean) R.get(f, r);
    }
  }

  /** The screens under which {@code room.update()} runs (J:dungeons/AbstractDungeon.java:2157-2214). */
  public static boolean roomUpdateRuns() {
    switch (AbstractDungeon.screen) {
      case NONE:
      case NO_INTERACT:
      case HAND_SELECT:
      case FTUE:
      case BOSS_REWARD:
        return true;
      default:
        return false;
    }
  }

  /**
   * An effect class's name after its package, and its timing ({@code Canon.LOGIC_EFFECTS}: null, a cosmetic one). Not by
   * {@code getSimpleName()}, which the writer's {@code Fields.info} calls: on JRE 8 it can throw an {@code InternalError}
   * for a class javac did not compile (another mod's effect). The logic effects are top-level classes, for which the two
   * names are one (java/bridge-mod/check/AnchorCheck.java checks them against the jar).
   */
  private static final class Effect {
    final String name;
    final String timing;

    Effect(Class<?> c) {
      name = c.getName().substring(c.getName().lastIndexOf('.') + 1);
      timing = Canon.LOGIC_EFFECTS.get(name);
    }
  }

  private static final ClassValue<Effect> EFFECTS =
      new ClassValue<Effect>() {
        @Override
        protected Effect computeValue(Class<?> c) {
          return new Effect(c);
        }
      };

  /** The dungeon's four effect lists, in the order Q and the oracle's O12 read them. */
  @SuppressWarnings("unchecked")
  public static List<AbstractGameEffect>[] effectLists() {
    return new List[] {
      AbstractDungeon.topLevelEffects, AbstractDungeon.topLevelEffectsQueue, AbstractDungeon.effectList, AbstractDungeon.effectsQueue
    };
  }
}
