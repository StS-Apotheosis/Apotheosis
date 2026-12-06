package selfsts.canon;

import com.megacrit.cardcrawl.actions.GameActionManager;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.SoulGroup;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.events.AbstractImageEvent;
import com.megacrit.cardcrawl.events.GenericEventDialog;
import com.megacrit.cardcrawl.events.RoomEventDialog;
import com.megacrit.cardcrawl.events.shrines.GremlinMatchGame;
import com.megacrit.cardcrawl.events.shrines.GremlinWheelGame;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.neow.NeowRoom;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.relics.Astrolabe;
import com.megacrit.cardcrawl.relics.BottledFlame;
import com.megacrit.cardcrawl.relics.BottledLightning;
import com.megacrit.cardcrawl.relics.BottledTornado;
import com.megacrit.cardcrawl.relics.DollysMirror;
import com.megacrit.cardcrawl.relics.EmptyCage;
import com.megacrit.cardcrawl.rewards.chests.AbstractChest;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.CampfireUI;
import com.megacrit.cardcrawl.rooms.RestRoom;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoomBoss;
import com.megacrit.cardcrawl.rooms.TrueVictoryRoom;
import com.megacrit.cardcrawl.rooms.VictoryRoom;
import com.megacrit.cardcrawl.screens.mainMenu.MenuCancelButton;
import com.megacrit.cardcrawl.screens.select.BossRelicSelectScreen;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.screens.select.HandCardSelectScreen;
import com.megacrit.cardcrawl.shop.ShopScreen;
import com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton;
import com.megacrit.cardcrawl.ui.buttons.PeekButton;
import com.megacrit.cardcrawl.ui.campfire.AbstractCampfireOption;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.List;

/**
 * Whether the real game stands, now, at a settled decision of the player's: a moment the game waits at
 * for an input, with nothing in flight that would change its canonical state by itself. The bridge's
 * mod dumps the state only then (notes/communication-mod-notes.md "Recovering after losing track");
 * the engine's reader ({@code sts_engine::canonical::load}) then takes the state or refuses it as
 * {@code unsupported}, so a settled moment the reader does not take yet costs one dump on the game's
 * thread (the reply's {@code ms}) and one more request, while a moment still in flight would be adopted
 * wrong. False by default: a moment that matches no kind below is not dumpable.
 *
 * <p><b>The kinds</b> ({@link #kind}; the oracle's decision kinds, java/oracle/src/sts/oracle/Decisions.java
 * {@code detect}, :141-185, each test ported from the function named):
 *
 * <ul>
 *   <li>{@code COMBAT_TURN} ({@code combatTurn}, :220-239): a fight, no screen, the action manager waiting
 *       on the user with nothing current or queued, the turn not ending;
 *   <li>{@code HAND_SELECT} ({@code handSelect}, :376-394), {@code GRID_SELECT} ({@code grid}, :396-422),
 *       {@code CARD_CHOICE} (a fight's card choice: Discovery, Nilry's Codex, the potions) and {@code
 *       CARD_REWARD} ({@code cardReward}, :487-508): the screen up and an input open on it. In a fight the
 *       action that opened it is the manager's current one, parked with the queue behind it while a screen
 *       is up (J:rooms/AbstractRoom.java:230-235);
 *   <li>{@code COMBAT_REWARD} ({@code combatReward}, :583-614), {@code BOSS_RELIC} ({@code bossReward},
 *       :745-763), {@code SHOP} on the shop screen ({@code shop}, :849-908): the screen up; no boss relic
 *       taken yet; the shop's rug at rest;
 *   <li>{@code MAP} ({@code map}, :696-741): the map screen over a complete room, no pick animating, and no
 *       other screen waiting behind it (below); or a complete room whose Proceed button shows (:175-178);
 *   <li>with no screen, out of a fight: {@code NEOW}, {@code EVENT} and {@code MATCH_GAME} ({@code event},
 *       {@code specialEvent}, :930-999: the dialog shown and waiting for input with an enabled option, the
 *       event's timer at 0; Wheel of Change's spin button; Match and Keep's board), {@code CAMPFIRE} ({@code
 *       campfire}, :911-926), {@code CHEST} ({@code chest}, :765-779) and {@code SHOP} in the merchant's room
 *       ({@code shopRoom}, :826-838), the last two once Proceed shows.
 * </ul>
 *
 * <p><b>At every kind</b> (the oracle's quiescence test Q, {@code Settle.blocker}, Settle.java:44-104, and
 * its run-end test, {@code Settle.terminal}, :169-220): the game in a run, no transition or fade, no map
 * node's pick timer running, the player alive, the run not over, no logic effect pending in the four
 * effect lists ({@link Canon#LOGIC_EFFECTS}; cosmetic effects do not count), every relic's equip done and
 * none flying in the room, no card soul in flight, no closed grid's selection about to be consumed
 * ({@link #selectionConsumerRuns}); in a fight the combat-start timer at 0, the battle not over and, where
 * the room's update runs, no death or escape pending.
 *
 * <p><b>Where the oracle differs from the real game, the real field is tested:</b>
 *
 * <ul>
 *   <li>the oracle holds the five DEFERRED logic effects and completes them at its decision boundary
 *       (O12): here a DEFERRED effect that is not done is pending. One PROCESS effect is part of its
 *       decision, as in Q (Settle.java:76-80): the rest site's Smith or Toke behind its own grid, parked
 *       while that screen is up (J:vfx/campfire/CampfireSmithEffect.java:35-38);
 *   <li>the oracle pins {@code Settings.FAST_HAND_CONF} off: with it on, a hand select of one card closes
 *       itself 0.25 s after the pick (J:screens/select/HandCardSelectScreen.java:59-81), so a hand select
 *       with that timer armed, or about to be, is not settled;
 *   <li>the oracle pumps no frame at a decision, so a transform's confirm step stands still there; in
 *       the real game its preview timer runs while the player looks at it ({@code ritualAnimTimer}, a
 *       field of the state: {@code ui.grid.ritual_anim_timer}), rolling a new preview every 0.1 s
 *       (J:screens/select/GridCardSelectScreen.java:287-293), and a curse's roll draws {@code cardRng}
 *       (J:dungeons/AbstractDungeon.java:1069-1070, J:helpers/CardLibrary.java:1028-1040): the state
 *       moves by itself, so a transform's confirm step is not dumpable (the one kind of oracle decision
 *       that is not; the grid before the pick and the state after the confirm are);
 *   <li>the oracle never peeks: with the peek button down a grid or card choice lets the room's update
 *       run behind it (J:dungeons/AbstractDungeon.java:2192-2203), so a grid, a card choice or a hand
 *       select is not dumpable while {@code PeekButton.isPeeking}. The flag is static and reset only when
 *       a peek button is shown or a screen closes (J:ui/buttons/PeekButton.java:82-88,
 *       J:dungeons/AbstractDungeon.java:2454), so it is read at those three screens alone: a value left
 *       over from a peeked screen that went another way (the map opened over it, a run ended) must not
 *       silence the map or a fight's turn;
 *   <li>the oracle's window is 16:9, where the shop's rug comes to rest at exactly 0 (the oracle's
 *       test); in another shape it rests elsewhere (J:shop/ShopScreen.java:1166-1173), so the rug is
 *       tested against its own target;
 *   <li>out of a fight the oracle's Q does not look at the action manager; here, in a complete room with
 *       no screen, where the manager runs (J:rooms/AbstractRoom.java:382-385), an action current or queued
 *       is in flight.
 * </ul>
 *
 * <p><b>A screen over a waiting screen:</b> the writer writes a screen's contents only while it is the
 * current one. The map a player opens over a card reward, a grid, a hand select, the shop or the boss
 * relics ({@code previousScreen} is that screen, J:ui/panels/TopPanel.java:838-884) is not a state the
 * format holds: silent, as before. The deck view, the settings, the pile views and the tips are no kind
 * at all (silent while up; the screen under them is dumpable again once they close). The screens the
 * game itself opens over another are the oracle's own decisions and dumpable: a card reward opened from
 * the reward screen, a grid over the reward screen or the shop (a bottle taken there, the purge); the shop's
 * stock is not in the state while another screen is current, so whether the reader takes such a state is
 * its own refusal to make (or a side value's to fill).
 *
 * <p>Reads only the game's classes (reflection for the private fields of {@link #reflectedFields}, checked
 * against the pinned jar by the mod's build); writes nothing of the game's. False on any exception.
 * Shared by the oracle and the bridge's mod (Java 8 source: {@link Canon}); the oracle uses it only in
 * its probe (java/oracle/src/sts/oracle/DumpableProbe.java).
 */
public final class Dumpable {
  private Dumpable() {}

  /** The map screen's pick marker (J:map/MapRoomNode.java:250-258), a top-level effect while a pick animates. */
  public static final String MAP_CIRCLE_EFFECT = "MapCircleEffect";

  /** True exactly at a dumpable moment (class docs); false otherwise and on any exception. */
  public static boolean now() {
    return look()[1] == null;
  }

  /**
   * Null at a dumpable moment, else what blocks it (the first condition that fails, as a short name
   * in the style of the oracle's Q blockers; {@code "exception:..."} when a read threw).
   */
  public static String blocker() {
    return look()[1];
  }

  /** The kind of decision the game stands at (class docs: the oracle's names), null when not dumpable. */
  public static String kind() {
    return look()[0];
  }

  /** {@code {kind, blocker}} of one look at the game: exactly one of the two is null. */
  public static String[] look() {
    try {
      String[] kind = new String[1];
      String b = check(kind);
      if (b == null && kind[0] == null) {
        b = "noKind";
      }
      return b == null ? new String[] {kind[0], null} : new String[] {null, b};
    } catch (Throwable t) {
      return new String[] {null, "exception:" + t};
    }
  }

  private static String check(String[] kind) throws IllegalAccessException {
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
    // The run is over (Settle.terminal, Settle.java:184-195, 216: the heart's room without the door to Act 4,
    // whose clicks change nothing; the true victory room; a dead player; the death screen is no kind).
    if (p.isDead) return "dead";
    if (r instanceof TrueVictoryRoom || (r instanceof VictoryRoom && !finalActDoorOpens())) return "victory";
    AbstractDungeon.CurrentScreen screen = AbstractDungeon.screen;
    boolean up = AbstractDungeon.isScreenUp;
    String fx = effectBlocker(up && screen == AbstractDungeon.CurrentScreen.GRID);
    if (fx != null) return fx;
    // Settle.java:84-86: every relic equipped, none flying in the room, no soul in flight.
    if (!p.relicsDoneAnimating()) return "relicAnim";
    if (!r.relics.isEmpty()) return "roomRelics";
    if (SoulGroup.isActive()) return "souls";
    // Settle.java:87-91: a closed grid's selection that something is about to consume.
    if (screen != AbstractDungeon.CurrentScreen.GRID
        && !AbstractDungeon.gridSelectScreen.selectedCards.isEmpty()
        && selectionConsumerRuns(p, screen)) {
      return "gridSelectionPending";
    }
    boolean combat = r.phase == AbstractRoom.RoomPhase.COMBAT;
    if (combat) {
      // Settle.java:92-102.
      if (AbstractRoom.waitTimer > 0.0F) return "combatStart";
      if (roomUpdateRuns(screen) && r.monsters != null) {
        for (AbstractMonster m : r.monsters.monsters) {
          if (m.isDying && !m.isDead) return "dying";
          if (m.isEscaping && !m.escaped) return "escaping";
        }
        if (p.isEscaping) return "playerEscaping";
      }
      if (r.isBattleOver) return "endBattle";
    }
    // Decisions.detect (Decisions.java:141-185).
    if (up) {
      switch (screen) {
        case HAND_SELECT:
          if (PeekButton.isPeeking) return "peeking";
          return decided(kind, "HAND_SELECT", handSelect(p));
        case GRID:
          // The room's update runs behind a peeked grid or card choice (J:dungeons/AbstractDungeon.java:2192-2203).
          if (PeekButton.isPeeking) return "peeking";
          return decided(kind, "GRID_SELECT", grid());
        case CARD_REWARD:
          if (PeekButton.isPeeking) return "peeking";
          // Decisions.cardReward (:487-508) is a decision whatever the screen holds.
          return decided(kind, combat ? "CARD_CHOICE" : "CARD_REWARD", null);
        case COMBAT_REWARD:
          // Decisions.combatReward (:583-614) always has an input: Proceed, the cancel button, or the top
          // panel's buttons where neither shows.
          return decided(kind, "COMBAT_REWARD", null);
        case MAP:
          return decided(kind, "MAP", map(p, r));
        case BOSS_REWARD:
          return decided(kind, "BOSS_RELIC", bossRelic());
        case SHOP:
          return decided(kind, "SHOP", shop());
        default:
          return "screen:" + screen;
      }
    }
    if (screen != AbstractDungeon.CurrentScreen.NONE) return "screen:" + screen + "(down)";
    if (combat) return decided(kind, "COMBAT_TURN", combatTurn(p, r));
    return room(kind, r);
  }

  /** Sets the kind when its test passed ({@code blocker} null) and hands the blocker on. */
  private static String decided(String[] kind, String name, String blocker) {
    if (blocker == null) {
      kind[0] = name;
    }
    return blocker;
  }

  /** The screens under which {@code room.update()} runs (J:dungeons/AbstractDungeon.java:2157-2214; Pump.roomUpdateRuns). */
  private static boolean roomUpdateRuns(AbstractDungeon.CurrentScreen screen) {
    switch (screen) {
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

  /** SpireHeart's test for the door to Act 4 (J:events/beyond/SpireHeart.java:158; Settle.finalActDoorOpens). */
  private static boolean finalActDoorOpens() {
    return Settings.isFinalActAvailable && Settings.hasRubyKey && Settings.hasEmeraldKey && Settings.hasSapphireKey;
  }

  /** A fight's plain turn decision: Decisions.combatTurn (Decisions.java:224-239). */
  private static String combatTurn(AbstractPlayer p, AbstractRoom r) {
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
    if (r.monsters == null) return "noMonsters";
    return null;
  }

  /**
   * Decisions.handSelect (Decisions.java:376-394): a card still to pick, or the confirm button usable.
   * Not while the screen's own close timer runs or is about to (class docs: FAST_HAND_CONF).
   */
  private static String handSelect(AbstractPlayer p) throws IllegalAccessException {
    HandCardSelectScreen s = AbstractDungeon.handCardSelectScreen;
    if (Reflected.HAND_WAIT_THEN_CLOSE.getBoolean(s)) return "handAutoClose";
    if (Settings.FAST_HAND_CONF && s.numCardsToSelect == 1 && s.selectedCards.size() == 1 && !s.canPickZero) {
      return "handAutoClose"; // J:screens/select/HandCardSelectScreen.java:76-81: armed at the screen's next update
    }
    boolean pick = s.numCardsToSelect > s.selectedCards.size() && !p.hand.group.isEmpty();
    boolean confirm = !s.button.isDisabled && !Reflected.HAND_CONFIRM_HIDDEN.getBoolean(s.button);
    return pick || confirm ? null : "handNoInput";
  }

  /**
   * Decisions.grid (Decisions.java:396-422): a card to pick, the confirm button usable where the grid has
   * one, or the cancel button. Not at a transform's confirm step (class docs: its preview timer, a field of
   * the state, runs on real time, and a curse's preview draws cardRng).
   */
  private static String grid() throws IllegalAccessException {
    GridCardSelectScreen g = AbstractDungeon.gridSelectScreen;
    if (g.forTransform && g.confirmScreenUp) {
      return "transformPreview"; // J:screens/select/GridCardSelectScreen.java:287-293
    }
    boolean confirm = !Reflected.GRID_CONFIRM_HIDDEN.getBoolean(g.confirmButton) && !g.confirmButton.isDisabled;
    boolean any;
    if (g.confirmScreenUp || g.isJustForConfirming) {
      any = confirm;
    } else {
      any = (g.anyNumber || g.forClarity) && confirm;
      if (!any && g.targetGroup != null) {
        for (AbstractCard c : g.targetGroup.group) {
          if (!g.selectedCards.contains(c)) {
            any = true;
            break;
          }
        }
      }
    }
    return any || !AbstractDungeon.overlayMenu.cancelButton.isHidden ? null : "gridNoInput";
  }

  /** The map between rooms: Decisions.map (Decisions.java:696-741) and the screen-over-a-screen rule (class docs). */
  private static String map(AbstractPlayer p, AbstractRoom r) {
    if (r.phase != AbstractRoom.RoomPhase.COMPLETE) return "phase:" + r.phase;
    // The map opened over a screen that still waits on the player (the map key or the top panel's button over a card
    // reward, a grid, a hand select, the shop, the boss relics: J:ui/panels/TopPanel.java:838-884 sets previousScreen
    // to it): the writer writes such a screen's contents only while it is the current one, so this state is not whole,
    // and the player comes back to that screen. Proceed's own value is the map after a fight
    // (J:ui/buttons/ProceedButton.java:128-130, 173-175: COMBAT_REWARD; the top panel's button over the rewards does
    // the same; the reward screen's items are the room's, which the state holds): the only one the oracle's MAP
    // decisions show beside null.
    AbstractDungeon.CurrentScreen prev = AbstractDungeon.previousScreen;
    if (prev != null && prev != AbstractDungeon.CurrentScreen.COMBAT_REWARD) return "previousScreen:" + prev;
    if (hasMapCircle(AbstractDungeon.topLevelEffects) || hasMapCircle(AbstractDungeon.topLevelEffectsQueue)) {
      return "mapCircle";
    }
    return null;
  }

  /**
   * Decisions.bossReward (Decisions.java:745-763): no relic obtained yet, and a relic to take or the skip
   * button. The screen's {@code isDone} needs no test: the update that sets it (the relic's obtain logic,
   * J:screens/select/BossRelicSelectScreen.java:85-90, 202) consumes it and closes the screen before it
   * returns (:93-100), so it is never set at a frame's end.
   */
  private static String bossRelic() throws IllegalAccessException {
    BossRelicSelectScreen s = AbstractDungeon.bossRelicScreen;
    for (AbstractRelic x : s.relics) {
      if (x.isObtained) return "bossRelicObtained";
    }
    boolean skip = !((MenuCancelButton) Reflected.BOSS_CANCEL.get(s)).isHidden;
    return !s.relics.isEmpty() || skip ? null : "bossRelicNoInput";
  }

  /**
   * Decisions.shop (Decisions.java:849-853): the shop screen with its rug at rest. The oracle tests {@code
   * rugY == 0}, the rest position of a 16:9 window; the rug stops within 0.5 of its own target
   * (J:shop/ShopScreen.java:1166-1173), which is where it rests in a window of another shape.
   */
  private static String shop() throws IllegalAccessException {
    ShopScreen s = AbstractDungeon.shopScreen;
    float rug = Reflected.SHOP_RUG_Y.getFloat(s);
    if (rug != 0.0F && Math.abs(rug - (Settings.HEIGHT / 2.0F - 540.0F * Settings.yScale)) >= 0.5F) return "shopRug";
    return null;
  }

  /**
   * Out of a fight with no screen: Decisions.detect's room kinds (Decisions.java:160-179), in its order: the
   * event's own decision where the event has the room, else the one the room's class names.
   */
  private static String room(String[] kind, AbstractRoom r) throws IllegalAccessException {
    // A complete room runs the action manager while no screen is up (J:rooms/AbstractRoom.java:382-385): an
    // action current or queued there is in flight (the EVENT and INCOMPLETE phases do not run it, :220-222, 404-405).
    if (r.phase == AbstractRoom.RoomPhase.COMPLETE) {
      GameActionManager am = AbstractDungeon.actionManager;
      if (am.currentAction != null || !am.actions.isEmpty() || !am.preTurnActions.isEmpty() || !am.cardQueue.isEmpty()) {
        return "amBusy";
      }
    }
    String first = null;
    if (r.event != null && (r.phase == AbstractRoom.RoomPhase.EVENT || r.event.hasFocus)) {
      String special = specialEvent(kind, r.event);
      if (special == null) return null;
      first = event(kind, r);
      if (first == null) return null;
      if (!special.equals("notSpecial")) {
        first = special;
      }
    }
    String b;
    if (r instanceof RestRoom && r.phase == AbstractRoom.RoomPhase.INCOMPLETE) {
      b = decided(kind, "CAMPFIRE", campfire((RestRoom) r));
    } else if (r instanceof TreasureRoom && closed(((TreasureRoom) r).chest)) {
      b = decided(kind, "CHEST", proceedShows() ? null : "proceedHidden");
    } else if (r instanceof TreasureRoomBoss && closed(((TreasureRoomBoss) r).chest)) {
      b = decided(kind, "CHEST", proceedShows() ? null : "proceedHidden");
    } else if (r instanceof ShopRoom) {
      b = decided(kind, "SHOP", proceedShows() ? null : "proceedHidden");
    } else if (r.phase == AbstractRoom.RoomPhase.COMPLETE && proceedShows()) {
      b = decided(kind, "MAP", null); // the room's only way on is Proceed (Decisions.java:175-178)
    } else {
      b = "noDecision:" + r.phase;
    }
    return b == null ? null : first != null ? first : b;
  }

  private static boolean closed(AbstractChest c) {
    return c != null && !c.isOpen;
  }

  /** The Proceed button has popped out (Decisions.proceedVisible, Decisions.java:566-568; J:rooms/AbstractRoom.java:382-403). */
  private static boolean proceedShows() throws IllegalAccessException {
    return !Reflected.PROCEED_HIDDEN.getBoolean(AbstractDungeon.overlayMenu.proceedButton);
  }

  /** Decisions.campfire (Decisions.java:911-926): the fire's buttons up, none chosen, one usable. */
  private static String campfire(RestRoom r) throws IllegalAccessException {
    if (r.campfireUI == null) return "noCampfire";
    if (r.campfireUI.somethingSelected) return "campfireSelected";
    if (CampfireUI.hidden) return "campfireHidden";
    for (Object o : (List<?>) Reflected.CAMPFIRE_BUTTONS.get(r.campfireUI)) {
      if (((AbstractCampfireOption) o).usable) return null;
    }
    return "campfireNoInput";
  }

  /**
   * Decisions.event (Decisions.java:930-959): the event's timer at 0, its dialog shown and waiting for
   * input, an enabled option. Neow's reward leaves nothing for a later frame: the option's handler runs from
   * {@code AbstractEvent.update()} (J:events/AbstractEvent.java:100-102), which {@code NeowEvent.update()} calls
   * first (J:neow/NeowEvent.java:124), so the reward's flags ({@code activated}, {@code cursed},
   * J:neow/NeowReward.java:199-204) are consumed by the rewards' loop of the same frame (NeowEvent.java:136-138,
   * NeowReward.java:188-195): the curse's {@code cardRng} draw is made and its effect is in the list (a logic
   * effect: pending above) at that frame's end. NeowEvent's own second call of the handler (:145-147) finds the
   * input already taken (J:events/RoomEventDialog.java:76-79). The probe's stability test covers it.
   */
  private static String event(String[] kind, AbstractRoom r) throws IllegalAccessException {
    AbstractEvent ev = r.event;
    if (ev.waitTimer != 0.0F) return "eventWait";
    List<LargeDialogOptionButton> opts;
    boolean ready;
    if (ev instanceof AbstractImageEvent) {
      opts = ev.imageEventText.optionList;
      ready =
          Reflected.IMAGE_DIALOG_SHOW.getBoolean(null)
              && Reflected.IMAGE_DIALOG_ANIMATE_TIMER.getFloat(ev.imageEventText) == 0.0F
              && GenericEventDialog.waitForInput;
    } else {
      opts = RoomEventDialog.optionList;
      ready = Reflected.ROOM_DIALOG_SHOW.getBoolean(ev.roomEventText) && RoomEventDialog.waitForInput;
    }
    if (!ready) return "eventDialog";
    for (LargeDialogOptionButton b : opts) {
      if (!b.isDisabled) {
        kind[0] = r instanceof NeowRoom ? "NEOW" : "EVENT";
        return null;
      }
    }
    return "eventNoInput";
  }

  /**
   * Decisions.specialEvent (Decisions.java:962-999): Wheel of Change's spin button, in place and not pressed,
   * and Match and Keep's board with a face-down card and its timer at 0. {@code "notSpecial"} where the event
   * is neither or its dialog is what waits.
   */
  private static String specialEvent(String[] kind, AbstractEvent ev) throws IllegalAccessException {
    if (ev instanceof GremlinWheelGame) {
      if (!Reflected.WHEEL_START_SPIN.getBoolean(ev)) return "notSpecial";
      if (Reflected.WHEEL_BOUNCE_TIMER.getFloat(ev) != 0.0F) return "wheelBounce";
      if (Reflected.WHEEL_BUTTON_PRESSED.getBoolean(ev)) return "wheelSpinning";
      kind[0] = "EVENT";
      return null;
    }
    if (ev instanceof GremlinMatchGame) {
      if (!"PLAY".equals(String.valueOf(Reflected.MATCH_SCREEN.get(ev)))) return "notSpecial";
      if (Reflected.MATCH_WAIT_TIMER.getFloat(ev) != 0.0F) return "matchWait";
      if (Reflected.MATCH_GAME_DONE.getBoolean(ev)) return "matchDone";
      for (AbstractCard c : ((com.megacrit.cardcrawl.cards.CardGroup) Reflected.MATCH_CARDS.get(ev)).group) {
        if (c.isFlipped) {
          kind[0] = "MATCH_GAME";
          return null;
        }
      }
      return "matchNoInput";
    }
    return "notSpecial";
  }

  /**
   * A logic effect still to act in one of the four lists (Settle.java:68-83, the real game's case:
   * no O12, so a DEFERRED effect is pending until it is done). Cosmetic effects (no
   * {@link Canon#LOGIC_EFFECTS} entry) and the CTOR ones (their logic ran in the constructor) never
   * block; neither does a DEFERRED effect already done (it leaves at its list's next visit, and the
   * writer skips it: canonical_state.md §11), nor the rest site's Smith or Toke effect while its grid is
   * up ({@code gridUp}: it belongs to the GRID decision, Settle.java:76-80, and does nothing while a
   * screen is up, J:vfx/campfire/CampfireSmithEffect.java:35-38, CampfireTokeEffect.java:35-38).
   */
  private static String effectBlocker(boolean gridUp) {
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
        if (gridUp && (name.equals("CampfireSmithEffect") || name.equals("CampfireTokeEffect"))) {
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
   * Whether something consumes a closed grid's selection in the coming frames on this screen (the oracle's
   * {@code Settle.gridSelectionConsumerRuns}, Settle.java:106-129): the room's update (a fight's resumed
   * action, the events' polls, the merchant's room), the shop screen's own poll, or a held relic's.
   * Elsewhere (the reward screens, the map) nothing reads it until an input changes the screen.
   */
  private static boolean selectionConsumerRuns(AbstractPlayer p, AbstractDungeon.CurrentScreen screen)
      throws IllegalAccessException {
    return roomUpdateRuns(screen) || screen == AbstractDungeon.CurrentScreen.SHOP || relicPollArmed(p);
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
    String wheel = GremlinWheelGame.class.getName();
    String match = GremlinMatchGame.class.getName();
    return new String[][] {
      {MapRoomNode.class.getName(), "animWaitTimer", "float"},
      {BottledFlame.class.getName(), "cardSelected", "boolean"},
      {BottledLightning.class.getName(), "cardSelected", "boolean"},
      {BottledTornado.class.getName(), "cardSelected", "boolean"},
      {DollysMirror.class.getName(), "cardSelected", "boolean"},
      {Astrolabe.class.getName(), "cardsSelected", "boolean"},
      {EmptyCage.class.getName(), "cardsSelected", "boolean"},
      {"com.megacrit.cardcrawl.ui.buttons.ProceedButton", "isHidden", "boolean"},
      {HandCardSelectScreen.class.getName(), "waitThenClose", "boolean"},
      {"com.megacrit.cardcrawl.ui.buttons.CardSelectConfirmButton", "isHidden", "boolean"},
      {"com.megacrit.cardcrawl.ui.buttons.GridSelectConfirmButton", "isHidden", "boolean"},
      {BossRelicSelectScreen.class.getName(), "cancelButton", MenuCancelButton.class.getName()},
      {ShopScreen.class.getName(), "rugY", "float"},
      {CampfireUI.class.getName(), "buttons", "java.util.ArrayList"},
      {GenericEventDialog.class.getName(), "show", "boolean"},
      {GenericEventDialog.class.getName(), "animateTimer", "float"},
      {RoomEventDialog.class.getName(), "show", "boolean"},
      {wheel, "startSpin", "boolean"},
      {wheel, "bounceTimer", "float"},
      {wheel, "buttonPressed", "boolean"},
      {match, "screen", match + "$CUR_SCREEN"},
      {match, "waitTimer", "float"},
      {match, "gameDone", "boolean"},
      {match, "cards", "com.megacrit.cardcrawl.cards.CardGroup"},
    };
  }

  /** The names this class matches effects by: {@link Canon#LOGIC_EFFECTS}' and {@link #MAP_CIRCLE_EFFECT}. */
  public static List<String> effectNames() {
    List<String> out = new ArrayList<>(new java.util.TreeSet<>(Canon.LOGIC_EFFECTS.keySet()));
    out.add(MAP_CIRCLE_EFFECT);
    return out;
  }

  /** {@link #reflectedFields}, resolved on first use (each by its row). */
  private static final class Reflected {
    static final Field ANIM_WAIT_TIMER = at(0, "animWaitTimer");
    static final Field BOTTLED_FLAME = at(1, "cardSelected");
    static final Field BOTTLED_LIGHTNING = at(2, "cardSelected");
    static final Field BOTTLED_TORNADO = at(3, "cardSelected");
    static final Field DOLLYS_MIRROR = at(4, "cardSelected");
    static final Field ASTROLABE = at(5, "cardsSelected");
    static final Field EMPTY_CAGE = at(6, "cardsSelected");
    static final Field PROCEED_HIDDEN = at(7, "isHidden");
    static final Field HAND_WAIT_THEN_CLOSE = at(8, "waitThenClose");
    static final Field HAND_CONFIRM_HIDDEN = at(9, "isHidden");
    static final Field GRID_CONFIRM_HIDDEN = at(10, "isHidden");
    static final Field BOSS_CANCEL = at(11, "cancelButton");
    static final Field SHOP_RUG_Y = at(12, "rugY");
    static final Field CAMPFIRE_BUTTONS = at(13, "buttons");
    static final Field IMAGE_DIALOG_SHOW = at(14, "show");
    static final Field IMAGE_DIALOG_ANIMATE_TIMER = at(15, "animateTimer");
    static final Field ROOM_DIALOG_SHOW = at(16, "show");
    static final Field WHEEL_START_SPIN = at(17, "startSpin");
    static final Field WHEEL_BOUNCE_TIMER = at(18, "bounceTimer");
    static final Field WHEEL_BUTTON_PRESSED = at(19, "buttonPressed");
    static final Field MATCH_SCREEN = at(20, "screen");
    static final Field MATCH_WAIT_TIMER = at(21, "waitTimer");
    static final Field MATCH_GAME_DONE = at(22, "gameDone");
    static final Field MATCH_CARDS = at(23, "cards");

    /** Row {@code i}'s field, which must be the one named (a row moved without its constant fails here). */
    private static Field at(int i, String name) {
      String[] f = reflectedFields()[i];
      if (!f[1].equals(name)) {
        throw new IllegalStateException("reflectedFields()[" + i + "] is " + f[1] + ", not " + name);
      }
      try {
        return R.field(Class.forName(f[0], false, Dumpable.class.getClassLoader()), f[1]);
      } catch (ClassNotFoundException e) {
        throw new IllegalStateException("no class " + f[0], e);
      }
    }
  }
}
