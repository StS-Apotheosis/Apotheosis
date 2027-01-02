package selfsts.bridge;

import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoomBoss;
import com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import selfsts.decisions.Decisions;
import selfsts.decisions.Hands;
import selfsts.decisions.Quiet;

/**
 * What the game shows, said by this mod alone (step 4b of a bridge of our own, docs/research/2026-12-30-own-mod/HANDOFF.md): the
 * canonical state ({@link CanonReply}) and the few things it does not hold, from which the agent makes the message that
 * CommunicationMod sent it ({@code python/sts_bridge/say.py}). On only under {@code -Dselfsts.say=beside}: {@code selfsts.own} in
 * each of CommunicationMod's messages, for the agent to hold the two against each other. Reads only.
 *
 * <p>Ids and raw texts alone; names, labels and the message's shape are the agent's.
 */
final class Say {
  private Say() {}

  static final boolean BESIDE = "beside".equalsIgnoreCase(System.getProperty("selfsts.say"));

  private static Decisions decisions;
  private static long said;

  /**
   * What the player has open over the game that is no screen of its own, or null: a relic or a card seen large (the game then takes the mouse
   * off everything else, J:core/CardCrawlGame.java:620-625), and the eye of a choice of cards held down (nothing of the choice is updated
   * then, J:screens/select/HandCardSelectScreen.java:56). No click of anybody's reaches the game under it: as under a deck view, one waits.
   */
  static String view() {
    if (CardCrawlGame.isPopupOpen) {
      return CardCrawlGame.relicPopup != null && CardCrawlGame.relicPopup.isOpen ? "RELIC_VIEW" : "CARD_VIEW";
    }
    AbstractDungeon.CurrentScreen s = AbstractDungeon.screen;
    return com.megacrit.cardcrawl.ui.buttons.PeekButton.isPeeking && AbstractDungeon.isScreenUp && (s == AbstractDungeon.CurrentScreen.HAND_SELECT
        || s == AbstractDungeon.CurrentScreen.GRID || s == AbstractDungeon.CurrentScreen.CARD_REWARD) ? "PEEK" : null;
  }

  /** The game now, with its state where {@code whole}; the game thread, in a run. What fails is left out and told ({@code errors}). */
  static Map<String, Object> now(Hands hands, boolean whole) {
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    List<String> errors = new ArrayList<>();
    String view = view();
    part(m, errors, "screen", () -> view != null ? view : AbstractDungeon.screen.name());
    part(m, errors, "up", () -> view != null || AbstractDungeon.isScreenUp);
    part(m, errors, "type", () -> view != null ? "NONE" : Shown.kind().name());
    part(m, errors, "seed", () -> Settings.seed);
    part(m, errors, "ascension", () -> AbstractDungeon.ascensionLevel);
    part(m, errors, "class", () -> AbstractDungeon.player.chosenClass.name());
    part(m, errors, "phase", () -> AbstractDungeon.actionManager.phase.name());
    part(m, errors, "decision", () -> view != null ? null : decision(hands));
    part(m, errors, "event", Say::event);
    part(m, errors, "map", Say::map);
    part(m, errors, "uuids", Say::uuids);
    part(m, errors, "chest", Say::chest);
    part(m, errors, "cancel", () -> !AbstractDungeon.overlayMenu.cancelButton.isHidden);
    if (whole) {
      part(m, errors, "quiet", () -> Quiet.blocker(false) == null);
      part(m, errors, "flying", Stand::flying);
      part(m, errors, "canon", () -> CanonReply.unasked(++said));
    }
    if (!errors.isEmpty()) {
      m.put("errors", errors);
    }
    return m;
  }

  private interface Read {
    Object get() throws Throwable;
  }

  private static void part(Map<String, Object> m, List<String> errors, String name, Read r) {
    try {
      Object v = r.get();
      if (v != null) {
        m.put(name, v);
      }
    } catch (Throwable t) {
      errors.add(name + ": " + CanonReply.describe(t));
    }
  }

  /** {@code [kind, legal inputs]} where a decision stands ({@link Stand}'s test), else null. */
  private static Object decision(Hands hands) {
    if (decisions == null) {
      decisions = new Decisions(hands, true);
    }
    if (Quiet.live() != null || Stand.unfinished()) {
      return null;
    }
    Decisions.Decision d = decisions.detect();
    return d == null ? null : Arrays.asList(d.kind, String.join(",", new TreeSet<>(d.legal.keySet())));
  }

  /** An event's buttons as written, {@code [text, disabled]}, while its dialog shows; null: no event. */
  private static Object event() {
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    AbstractEvent e = r.event;
    if (e == null) {
      return null;
    }
    List<Object> out = new ArrayList<>();
    for (LargeDialogOptionButton b : Shown.buttons()) {
      out.add(Arrays.asList(b.msg, b.isDisabled));
    }
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    m.put("class", e.getClass().getSimpleName());
    m.put("options", out);
    return m;
  }

  /** At the map: where the player is, the rooms that can be entered next in the map's order, and whether the boss is next. */
  private static Object map() {
    if (!AbstractDungeon.isScreenUp || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.MAP) {
      return null;
    }
    MapRoomNode at = AbstractDungeon.getCurrMapNode();
    List<Object> next = new ArrayList<>();
    for (MapRoomNode n : Shown.nextRooms()) {
      next.add(node(n));
    }
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    if (at != null) {
      m.put("at", node(at));
      m.put("boss", Shown.bossNext());
    }
    m.put("next", next);
    m.put("chosen", AbstractDungeon.firstRoomChosen);
    return m;
  }

  private static Object node(MapRoomNode n) {
    return Arrays.asList(n.x, n.y, n.getRoomSymbol(true));
  }

  /** The fight's cards by the game's own {@code uuid}, pile by pile: the overlay's marks ({@link Advisor}) and the cards on their way
   * ({@link SoulsReport}) go by it. */
  private static Object uuids() {
    if (AbstractDungeon.getCurrRoom().phase != AbstractRoom.RoomPhase.COMBAT) {
      return null;
    }
    AbstractPlayer p = AbstractDungeon.player;
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    CardGroup[] piles = {p.hand, p.drawPile, p.discardPile, p.exhaustPile, p.limbo};
    String[] names = {"hand", "draw", "discard", "exhaust", "limbo"};
    for (int k = 0; k < piles.length; k++) {
      List<String> out = new ArrayList<>();
      for (AbstractCard c : piles[k].group) {
        out.add(c.uuid.toString());
      }
      m.put(names[k], out);
    }
    return m;
  }

  private static Object chest() {
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    return r instanceof TreasureRoom ? (Object) ((TreasureRoom) r).chest.isOpen : r instanceof TreasureRoomBoss ? ((TreasureRoomBoss) r).chest.isOpen : null;
  }
}
