package selfsts.canon;

import com.megacrit.cardcrawl.actions.GameActionManager;
import com.megacrit.cardcrawl.cards.SoulGroup;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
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
import java.util.ArrayList;
import java.util.List;

/**
 * Whether the real game stands, now, at a moment whose canonical state the engine's reader can adopt
 * ({@code sts_engine::canonical::load}: its {@code in_scope}, {@code load_ui}, {@code load_am},
 * {@code load_effects}, then the loaded game's own decision test) with nothing in flight: the bridge's
 * mod dumps the state only then (notes/communication-mod-notes.md "Recovering after losing track").
 * Two kinds of moment:
 *
 * <ul>
 *   <li><b>the map between rooms:</b> the map screen up over a complete room, no node's pick
 *       animating, and no other screen waiting behind it ({@code previousScreen} null or
 *       COMBAT_REWARD: the map a player opens over a card reward, a grid, the shop or the boss
 *       relics is not one);
 *   <li><b>a fight's plain turn decision:</b> no screen up, the action manager waiting on the user
 *       with nothing current or queued, the turn not ending, the battle neither starting nor over,
 *       no death or escape pending.
 * </ul>
 *
 * <p>In both: the game in a run, no transition or fade, no logic effect pending in the four effect
 * lists ({@link Canon#LOGIC_EFFECTS}; cosmetic effects do not count), no card soul in flight, every
 * relic's equip done and none flying in the room, no closed grid's selection about to be consumed.
 *
 * <p>Ported from the oracle's proven tests of the same questions: {@code Settle.blocker} (the
 * quiescence test Q, java/oracle/src/sts/oracle/Settle.java:44-104) and {@code Decisions.detect},
 * {@code combatTurn} and {@code map} (Decisions.java:141-185, 220-239, 696-704). Where the oracle
 * relies on its own interventions the real field is tested instead: the oracle holds the five
 * DEFERRED logic effects and releases them at its decision boundary (O12), so here a DEFERRED effect
 * that is not done is pending; souls, relic fly-ins and the combat-start timer the oracle tests as
 * fields already ({@code SoulGroup.isActive}, {@code relicsDoneAnimating}, the room's relics,
 * {@code AbstractRoom.waitTimer}).
 *
 * <p>Reads only the game's classes (reflection for one private timer and the six relics' private
 * guards: {@link #reflectedFields}, checked against the pinned jar by the mod's build); writes nothing
 * of the game's. False on any exception. Shared by the oracle and the bridge's mod (Java 8 source:
 * {@link Canon}); the oracle does not use it.
 */
public final class Dumpable {
  private Dumpable() {}

  /** The map screen's pick marker (J:map/MapRoomNode.java:250-258), a top-level effect while a pick animates. */
  public static final String MAP_CIRCLE_EFFECT = "MapCircleEffect";

  /** True exactly at a dumpable moment (class docs); false otherwise and on any exception. */
  public static boolean now() {
    return blocker() == null;
  }

  /**
   * Null at a dumpable moment, else what blocks it (the first condition that fails, as a short name
   * in the style of the oracle's Q blockers; {@code "exception:..."} when a read threw).
   */
  public static String blocker() {
    try {
      return check();
    } catch (Throwable t) {
      return "exception:" + t;
    }
  }

  private static String check() throws IllegalAccessException {
    // In a run (Settle.java:45-46, 54, 67).
    if (CardCrawlGame.mode != CardCrawlGame.GameMode.GAMEPLAY) return "mode";
    if (CardCrawlGame.dungeonTransitionScreen != null || CardCrawlGame.dungeon == null) return "transition";
    AbstractPlayer p = AbstractDungeon.player;
    if (p == null) return "noPlayer";
    if (AbstractDungeon.actionManager == null || AbstractDungeon.overlayMenu == null) return "noDungeon";
    // isFadingOut, never waitingOnFadeOut: that one is cleared only in the dungeon constructors (Settle.java:47-53).
    if (AbstractDungeon.isFadingOut) return "fadeOut";
    if (AbstractDungeon.isFadingIn) return "fadeIn";
    if (AbstractDungeon.currMapNode == null) return "noRoom";
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    if (r == null) return "noRoom";
    // A picked map node's 0.25 s animWaitTimer runs before the transition starts (Settle.java:55-65;
    // J:map/MapRoomNode.java:178-203, 262).
    if (AbstractDungeon.map != null) {
      for (ArrayList<MapRoomNode> row : AbstractDungeon.map) {
        for (MapRoomNode n : row) {
          if (Reflected.ANIM_WAIT_TIMER.getFloat(n) != 0.0F) return "mapNodeWait";
        }
      }
    }
    // The run is over (Settle.terminal: Settle.java:193; Decisions.java:237).
    if (p.isDead) return "dead";
    String fx = effectBlocker();
    if (fx != null) return fx;
    // Settle.java:84-86: every relic equipped, none flying in the room, no soul in flight.
    if (!p.relicsDoneAnimating()) return "relicAnim";
    if (!r.relics.isEmpty()) return "roomRelics";
    if (SoulGroup.isActive()) return "souls";
    boolean combat = r.phase == AbstractRoom.RoomPhase.COMBAT;
    if (combat) {
      if (AbstractDungeon.isScreenUp || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.NONE) {
        return "screen:" + AbstractDungeon.screen;
      }
      // Settle.java:87-91 with room.update() running (screen NONE): any closed grid's selection is consumed soon.
      if (!AbstractDungeon.gridSelectScreen.selectedCards.isEmpty()) return "gridSelectionPending";
      return combatBlocker(p, r);
    }
    // The map between rooms: Decisions.detect's MAP (Decisions.java:145, 151) and Decisions.map (:696-704).
    if (!AbstractDungeon.isScreenUp || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.MAP) {
      return "screen:" + AbstractDungeon.screen + (AbstractDungeon.isScreenUp ? "" : "(down)");
    }
    if (r.phase != AbstractRoom.RoomPhase.COMPLETE) return "phase:" + r.phase;
    // The map opened over a screen that still waits on the player (the map key or the top panel's button over a card
    // reward, a grid, a hand select, the shop, the boss relics: J:ui/panels/TopPanel.java:838-884 sets previousScreen
    // to it): the writer writes such a screen's contents only while it is the current one, so this state is not whole,
    // and the player comes back to that screen. Proceed's own value is the map after a fight
    // (J:ui/buttons/ProceedButton.java:128-130, 173-175: COMBAT_REWARD; the top panel's button over the rewards does
    // the same): the only one the oracle's MAP decisions show beside null.
    AbstractDungeon.CurrentScreen prev = AbstractDungeon.previousScreen;
    if (prev != null && prev != AbstractDungeon.CurrentScreen.COMBAT_REWARD) return "previousScreen:" + prev;
    if (hasMapCircle(AbstractDungeon.topLevelEffects) || hasMapCircle(AbstractDungeon.topLevelEffectsQueue)) {
      return "mapCircle";
    }
    // Settle.java:87-91 at MAP: room.update() does not run there, only the relics' polls may take the selection.
    if (!AbstractDungeon.gridSelectScreen.selectedCards.isEmpty() && relicPollArmed(p)) return "gridSelectionPending";
    return null;
  }

  /** A fight's plain turn decision: Decisions.combatTurn (Decisions.java:224-239) and Settle.java:92-102. */
  private static String combatBlocker(AbstractPlayer p, AbstractRoom r) {
    GameActionManager am = AbstractDungeon.actionManager;
    if (am.phase != GameActionManager.Phase.WAITING_ON_USER) return "amPhase";
    if (am.currentAction != null) return "amCurrent";
    if (!am.actions.isEmpty()) return "amActions";
    if (!am.preTurnActions.isEmpty()) return "amPreTurn";
    if (!am.cardQueue.isEmpty()) return "cardQueue";
    if (!am.monsterQueue.isEmpty()) return "monsterQueue";
    if (am.turnHasEnded) return "turnHasEnded";
    if (p.endTurnQueued) return "endTurnQueued";
    if (p.isEndingTurn) return "isEndingTurn";
    if (!AbstractDungeon.overlayMenu.endTurnButton.enabled) return "endTurnDisabled";
    if (r.isBattleOver) return "endBattle";
    if (AbstractRoom.waitTimer > 0.0F) return "combatStart";
    if (r.monsters == null) return "noMonsters";
    for (AbstractMonster m : r.monsters.monsters) {
      if (m.isDying && !m.isDead) return "dying";
      if (m.isEscaping && !m.escaped) return "escaping";
    }
    if (p.isEscaping) return "playerEscaping";
    return null;
  }

  /**
   * A logic effect still to act in one of the four lists (Settle.java:68-83, the real game's case:
   * no O12, so a DEFERRED effect is pending until it is done). Cosmetic effects (no
   * {@link Canon#LOGIC_EFFECTS} entry) and the CTOR ones (their logic ran in the constructor) never
   * block; neither does a DEFERRED effect already done (it leaves at its list's next visit, and the
   * writer skips it: canonical_state.md §11).
   */
  private static String effectBlocker() {
    List<List<AbstractGameEffect>> lists = new ArrayList<>(4);
    lists.add(AbstractDungeon.topLevelEffects);
    lists.add(AbstractDungeon.topLevelEffectsQueue);
    lists.add(AbstractDungeon.effectList);
    lists.add(AbstractDungeon.effectsQueue);
    for (List<AbstractGameEffect> l : lists) {
      for (AbstractGameEffect e : l) {
        String name = simpleName(e.getClass());
        String timing = Canon.LOGIC_EFFECTS.get(name);
        if (timing == null || timing.equals("CTOR") || (timing.equals("DEFERRED") && e.isDone)) {
          continue;
        }
        return "effect:" + name;
      }
    }
    return null;
  }

  private static boolean hasMapCircle(List<AbstractGameEffect> l) {
    for (AbstractGameEffect e : l) {
      if (MAP_CIRCLE_EFFECT.equals(simpleName(e.getClass()))) {
        return true;
      }
    }
    return false;
  }

  /**
   * The binary name after its package: {@code getSimpleName()} for the top-level classes the names
   * above are (the writer's {@code Fields.Info.simpleName}), without calling it ({@code
   * getSimpleName} can throw {@code InternalError: Malformed class name} on JRE 8 for a class javac
   * did not compile, e.g. another mod's; such a class then matches no name here, and the writer's
   * own dump, if it meets one, reports the error).
   */
  static String simpleName(Class<?> c) {
    String n = c.getName();
    return n.substring(n.lastIndexOf('.') + 1);
  }

  /**
   * Whether a relic's {@code update()} poll would consume a closed grid's selection of the current size
   * now (the oracle's {@code Settle.RelicPolls.armed}, Settle.java:131-166; J:relics/BottledFlame.java:66,
   * BottledLightning.java:66, BottledTornado.java:67, DollysMirror.java:38, Astrolabe.java:51,
   * EmptyCage.java:54).
   */
  private static boolean relicPollArmed(AbstractPlayer p) throws IllegalAccessException {
    int n = AbstractDungeon.gridSelectScreen.selectedCards.size();
    for (AbstractRelic r : p.relics) {
      if (r instanceof BottledFlame) {
        if (n > 0 && !Reflected.BOTTLED_FLAME.getBoolean(r)) return true;
      } else if (r instanceof BottledLightning) {
        if (n > 0 && !Reflected.BOTTLED_LIGHTNING.getBoolean(r)) return true;
      } else if (r instanceof BottledTornado) {
        if (n > 0 && !Reflected.BOTTLED_TORNADO.getBoolean(r)) return true;
      } else if (r instanceof DollysMirror) {
        if (n == 1 && !Reflected.DOLLYS_MIRROR.getBoolean(r)) return true;
      } else if (r instanceof Astrolabe) {
        if (n == 3 && !Reflected.ASTROLABE.getBoolean(r)) return true;
      } else if (r instanceof EmptyCage) {
        if (n == 2 && !Reflected.EMPTY_CAGE.getBoolean(r)) return true;
      }
    }
    return false;
  }

  /**
   * The game's fields read by reflection, as {@code {class, field, type}} (the mod's build checks each
   * against the pinned jar: java/bridge-mod/check/AnchorCheck.java). {@link Reflected} resolves exactly
   * these, lazily, so a missing one makes {@link #blocker} report an exception instead of failing the
   * class.
   */
  public static String[][] reflectedFields() {
    return new String[][] {
      {MapRoomNode.class.getName(), "animWaitTimer", "float"},
      {BottledFlame.class.getName(), "cardSelected", "boolean"},
      {BottledLightning.class.getName(), "cardSelected", "boolean"},
      {BottledTornado.class.getName(), "cardSelected", "boolean"},
      {DollysMirror.class.getName(), "cardSelected", "boolean"},
      {Astrolabe.class.getName(), "cardsSelected", "boolean"},
      {EmptyCage.class.getName(), "cardsSelected", "boolean"},
    };
  }

  /** The names this class matches effects by: {@link Canon#LOGIC_EFFECTS}' and {@link #MAP_CIRCLE_EFFECT}. */
  public static List<String> effectNames() {
    List<String> out = new ArrayList<>(new java.util.TreeSet<>(Canon.LOGIC_EFFECTS.keySet()));
    out.add(MAP_CIRCLE_EFFECT);
    return out;
  }

  /** {@link #reflectedFields}, resolved on first use. */
  private static final class Reflected {
    static final Field ANIM_WAIT_TIMER = at(0);
    static final Field BOTTLED_FLAME = at(1);
    static final Field BOTTLED_LIGHTNING = at(2);
    static final Field BOTTLED_TORNADO = at(3);
    static final Field DOLLYS_MIRROR = at(4);
    static final Field ASTROLABE = at(5);
    static final Field EMPTY_CAGE = at(6);

    private static Field at(int i) {
      String[] f = reflectedFields()[i];
      try {
        return R.field(Class.forName(f[0], false, Dumpable.class.getClassLoader()), f[1]);
      } catch (ClassNotFoundException e) {
        throw new IllegalStateException("no class " + f[0], e);
      }
    }
  }
}
