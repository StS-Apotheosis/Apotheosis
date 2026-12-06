package selfsts.canon;

import com.google.gson.JsonParser;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.relics.CentennialPuzzle;
import com.megacrit.cardcrawl.relics.EmotionChip;
import com.megacrit.cardcrawl.relics.OrangePellets;
import com.megacrit.cardcrawl.relics.SlaversCollar;
import com.megacrit.cardcrawl.rewards.RewardItem;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.CampfireUI;
import com.megacrit.cardcrawl.rooms.RestRoom;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.screens.CardRewardScreen;
import com.megacrit.cardcrawl.screens.CombatRewardScreen;
import com.megacrit.cardcrawl.screens.select.BossRelicSelectScreen;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.screens.select.HandCardSelectScreen;
import com.megacrit.cardcrawl.ui.buttons.ProceedButton;
import java.lang.ref.WeakReference;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * The side values the engine's reader takes beside a canonical state ({@code
 * sts_engine::canonical::load::extras}, whose doc comment is their spec): values both engines keep
 * and lockstep does not compare. Read from the game's own fields at the moment of the dump, for the
 * bridge's mod (notes/communication-mod-notes.md "Recovering after losing track"), in the same
 * traversal as the state ({@link #snapshot}): the lists below name cards by the state's own card table.
 *
 * <ul>
 *   <li>{@code last_combat_metric_key}: {@code AbstractDungeon.lastCombatMetricKey}, the last encounter
 *       built, as the engine holds it: null where the game's static is no encounter of this run. The
 *       static outlives a run (nothing resets it), so on floor 0, before the run's first fight, it is
 *       the session's last one: null there. And Mind Bloom's fight sets a metric name that is no
 *       encounter ({@code "Mind Bloom Boss Battle"}, J:events/beyond/MindBloom.java:72; the engine's
 *       {@code mind_bloom.rs} holds no key from there to the next fight, and the reader refuses a name
 *       that is no encounter's): null too;
 *   <li>{@code map_rooms}: {@code AbstractDungeon.map} as rows of each node's room class, named as the
 *       writer names {@code room.class} ({@link Fields#name}: {@code "rooms.MonsterRoom"}), null for
 *       a node without a room;
 *   <li>{@code colorless_pool}: the card ids of {@code AbstractDungeon.colorlessCardPool.group} in its
 *       order (always written);
 *   <li>{@code relic_statics}: the four private statics {@code CentennialPuzzle.usedThisCombat},
 *       {@code OrangePellets.ATTACK}, {@code POWER}, {@code SKILL};
 *   <li>{@code relic_pulse}: the indices in {@code player.relics} of the relics whose protected
 *       {@code pulse} is set, among the two whose logic reads it (Emotion Chip, Slaver's Collar:
 *       J:relics/EmotionChip.java:22, 33, SlaversCollar.java:50; the engine's {@code
 *       load::reads_pulse}). Any other relic's {@code pulse} is its glow (Pocketwatch from the
 *       turn's start, Art of War until an attack), which the engine does not keep;
 *   <li>{@code ui}: the overlay's buttons and the screen swap, which no state holds: {@code
 *       proceed_hidden} ({@code overlayMenu.proceedButton.isHidden}, private:
 *       J:ui/buttons/ProceedButton.java:51), {@code cancel_hidden} ({@code
 *       overlayMenu.cancelButton.isHidden}, J:ui/buttons/CancelButton.java:32) and {@code screen_swap}
 *       ({@code AbstractDungeon.screenSwap}, J:dungeons/AbstractDungeon.java:221);
 *   <li>{@code campfire_hide_timer}: in a rest room with its campfire, {@code
 *       campfireUI.hideStuffTimer} (private, J:rooms/CampfireUI.java:38) as the float's bits ({@code
 *       "0x%08x"}); null elsewhere;
 *   <li>{@code shop_seen}: in a shop room, whether the shop screen has been the current screen since
 *       the room was entered; null elsewhere. No field of the game's says it (the shop screen is one
 *       object for the whole session and {@code open()} leaves no mark a room resets,
 *       J:shop/ShopScreen.java:446-470): it is kept here, as the room whose shop screen was last seen
 *       current ({@link #observe}, which the host calls on the game thread at every frame's end and
 *       at every state message it builds, whether or not a request is pending: the mod's post-update
 *       and its state patch; the oracle's probe at every frame boundary it sees). A shop opens in one
 *       frame's update and cannot close before the next frame's (the merchant's click is the room's,
 *       the close the overlay's or the top panel's of a later frame), so every opening is seen. The
 *       flag is the room object's identity: a room entered later is another object;
 *   <li>{@code screens}: the five static screen objects' logic fields whatever the current screen
 *       ({@code grid}, {@code hand_select}, {@code card_reward}, {@code combat_reward}, {@code
 *       boss_relic}), read by the writer's own screen functions ({@code Canon.Builder}'s {@code grid},
 *       {@code handSelect}, {@code cardReward}, {@code combatReward}, {@code bossRelic}), so their
 *       meanings and encodings are the state's (a float as {@code "0x%08x"} of its bits, {@code
 *       label_override} as "the label is set"); each block's scalar keys. And what a room's decision
 *       reads while its screen is not the current one:
 *       <ul>
 *         <li>{@code screens.shop}: in a shop room with its merchant, the shop screen's record with
 *             the keys of the state's {@code ui.shop}, by the writer's {@code shop()};
 *         <li>{@code screens.combat_reward.rewards}: {@code combatRewardScreen.rewards} as the state's
 *             reward item records, by the writer's {@code combatReward()} ({@code relic_link} an
 *             index of this list, null for an item the room's list does not hold), and {@code
 *             room_slots}: per item, its index in the room's {@code rewards} by identity ({@code
 *             setupItemReward} copies the room's list, J:screens/CombatRewardScreen.java:69: the
 *             objects are shared), or null for an item the screen alone holds;
 *         <li>{@code screens.cards}: in those two lists a card is named by its ordinal in the state's
 *             card table (an int: the same object) or as {@code "x<k>"}: {@code screens.cards[k]}, the
 *             card record (canonical_state.md §5.3) of a card the state's table does not hold, in
 *             the order the lists first name them (the shop's colored then colorless cards, then
 *             the reward items' cards). Such a record's {@code uuid} is the state's class number
 *             when a card of the state's table holds the same UUID, else {@code -(1 + j)}, {@code j}
 *             numbering the UUID classes met only among these cards, in their order;
 *         <li>{@code screens.card_reward.r_item}: while the screen is CARD_REWARD, the index in
 *             {@code combatRewardScreen.rewards} of {@code cardRewardScreen.rItem}
 *             (J:screens/CardRewardScreen.java:51), null when it is null or the list does not hold
 *             it; null on any other screen;
 *         <li>{@code screens.grid.selected_count}: {@code gridSelectScreen.selectedCards.size()};
 *             {@code screens.grid.hovered}: while the grid's confirm step is up, the ordinal in the
 *             state's card table of the private {@code hoveredCard}
 *             (J:screens/select/GridCardSelectScreen.java:42: the card the pick chose), null when the
 *             table does not hold it; null otherwise.
 *       </ul>
 * </ul>
 *
 * <p>The engine's {@code courier_counter} is its own (the game's Courier restock draws no stream of the
 * game's): not written. The value is plain ({@code Map}, {@code List}, {@code String}, {@code Integer} or
 * {@code Long}, {@code Boolean}, null) for any JSON writer; a null inside a record must reach the reader as
 * null (it reads the reward item and card records as it reads the state's), so the mod writes the whole
 * value with the canonical writer, not through a writer that drops null members. Reads only (reflection:
 * {@link #reflectedFields}, checked against the pinned jar by the mod's build); throws on anything
 * unexpected. Shared by the oracle and the bridge's mod (Java 8 source: {@link Canon}); the oracle uses it
 * only in its probe.
 */
public final class Extras {
  private Extras() {}

  /** Each screen's scalar keys, as the reader's {@code load_extras} reads them. */
  static final String[] GRID_KEYS = {
    "any_number", "can_cancel", "card_select_amount", "confirm_disabled", "confirm_hidden", "confirm_screen_up",
    "for_clarity", "for_purge", "for_transform", "for_upgrade", "is_just_for_confirming", "num_cards",
    "ritual_anim_timer"
  };
  static final String[] HAND_SELECT_KEYS = {
    "any_number", "can_pick_zero", "confirm_disabled", "for_transform", "for_upgrade", "num_cards_to_select", "up_to",
    "were_cards_retrieved"
  };
  static final String[] CARD_REWARD_KEYS = {"choose_one", "codex", "discovery", "draft", "skip_hidden", "skippable"};
  static final String[] COMBAT_REWARD_KEYS = {"has_taken_all", "label_override", "mug", "smoke"};
  static final String[] BOSS_RELIC_KEYS = {"cancel_hidden", "is_done"};

  /** The canonical state and its side values, of one traversal of the game. */
  public static final class Snapshot {
    public final Canon.Dump dump;
    public final Map<String, Object> extras;

    Snapshot(Canon.Dump dump, Map<String, Object> extras) {
      this.dump = dump;
      this.extras = extras;
    }
  }

  /**
   * The state as {@link Canon#dump} writes it away from a dump point with a new registry ({@code orphans}
   * {@code []}), and the side values now (class docs), which continue that state's card table. A warning
   * of either is the dump's ({@code dump.warnings()}). Game thread only.
   */
  public static Snapshot snapshot(Fields fields) throws IllegalAccessException {
    Canon.Builder b = new Canon.Builder(fields, new Canon.Registry(), null);
    Json.Rec state = b.build();
    String canonical = Canon.write(state);
    Canon.Dump dump = new Canon.Dump(state, canonical, Json.hex64(Json.fnv1a64(canonical)), b.warnings);
    return new Snapshot(dump, extras(b));
  }

  /** The side values, from the state's builder after its {@code build()}. */
  private static Map<String, Object> extras(Canon.Builder b) throws IllegalAccessException {
    AbstractRoom room = AbstractDungeon.currMapNode == null ? null : AbstractDungeon.getCurrRoom();
    Map<String, Object> x = new LinkedHashMap<>();
    x.put("last_combat_metric_key", lastCombatMetricKey());
    x.put("map_rooms", mapRooms());
    x.put("colorless_pool", colorlessPool());
    x.put("relic_statics", relicStatics());
    x.put("relic_pulse", relicPulse());
    x.put("ui", ui());
    x.put("campfire_hide_timer", campfireHideTimer(room));
    x.put("shop_seen", shopSeen(room));
    x.put("screens", screens(b, room));
    return x;
  }

  /** Mind Bloom's metric name for its boss fight (J:events/beyond/MindBloom.java:72): no encounter's. */
  static final String MIND_BLOOM_METRIC_KEY = "Mind Bloom Boss Battle";

  static String lastCombatMetricKey() {
    String k = AbstractDungeon.lastCombatMetricKey;
    return k == null || AbstractDungeon.floorNum == 0 || MIND_BLOOM_METRIC_KEY.equals(k) ? null : k;
  }

  static List<Object> mapRooms() {
    List<Object> rows = new ArrayList<>();
    if (AbstractDungeon.map == null) {
      return rows;
    }
    for (ArrayList<MapRoomNode> row : AbstractDungeon.map) {
      List<Object> out = new ArrayList<>(row.size());
      for (MapRoomNode n : row) {
        out.add(n.room == null ? null : Fields.name(n.room.getClass()));
      }
      rows.add(out);
    }
    return rows;
  }

  static List<Object> colorlessPool() {
    List<Object> ids = new ArrayList<>();
    for (AbstractCard c : AbstractDungeon.colorlessCardPool.group) {
      ids.add(c.cardID);
    }
    return ids;
  }

  static Map<String, Object> relicStatics() throws IllegalAccessException {
    Map<String, Object> m = new LinkedHashMap<>();
    m.put("CentennialPuzzle.usedThisCombat", Reflected.CENTENNIAL_USED.getBoolean(null));
    m.put("OrangePellets.ATTACK", Reflected.PELLETS_ATTACK.getBoolean(null));
    m.put("OrangePellets.POWER", Reflected.PELLETS_POWER.getBoolean(null));
    m.put("OrangePellets.SKILL", Reflected.PELLETS_SKILL.getBoolean(null));
    return m;
  }

  static List<Object> relicPulse() throws IllegalAccessException {
    List<Object> out = new ArrayList<>();
    AbstractPlayer p = AbstractDungeon.player;
    for (int i = 0; i < p.relics.size(); i++) {
      AbstractRelic r = p.relics.get(i);
      if ((r instanceof EmotionChip || r instanceof SlaversCollar) && Reflected.RELIC_PULSE.getBoolean(r)) {
        out.add(i);
      }
    }
    return out;
  }

  static Map<String, Object> ui() throws IllegalAccessException {
    Map<String, Object> m = new LinkedHashMap<>();
    m.put("cancel_hidden", AbstractDungeon.overlayMenu.cancelButton.isHidden);
    m.put("proceed_hidden", Reflected.PROCEED_HIDDEN.getBoolean(AbstractDungeon.overlayMenu.proceedButton));
    m.put("screen_swap", AbstractDungeon.screenSwap);
    return m;
  }

  static String campfireHideTimer(AbstractRoom room) throws IllegalAccessException {
    if (!(room instanceof RestRoom) || ((RestRoom) room).campfireUI == null) {
      return null;
    }
    return Json.f32(Reflected.CAMPFIRE_HIDE_TIMER.getFloat(((RestRoom) room).campfireUI));
  }

  /** The room whose shop screen {@link #observe} last saw current (weak: a room left is the game's to drop). */
  private static WeakReference<AbstractRoom> shopSeenIn = new WeakReference<>(null);

  /**
   * To be called on the game thread at every frame's end, and wherever else the host looks at the game
   * (the mod: its post-update and every state message built; the oracle's probe: every frame boundary it
   * sees): remembers the shop room whose shop screen is the current screen, for {@code shop_seen} (class
   * docs). Reads only; never throws.
   */
  public static void observe() {
    try {
      if (AbstractDungeon.screen == AbstractDungeon.CurrentScreen.SHOP && AbstractDungeon.currMapNode != null) {
        AbstractRoom r = AbstractDungeon.getCurrRoom();
        if (r instanceof ShopRoom && shopSeenIn.get() != r) {
          shopSeenIn = new WeakReference<>(r);
        }
      }
    } catch (Throwable t) {
      // no observation this frame
    }
  }

  static Boolean shopSeen(AbstractRoom room) {
    if (!(room instanceof ShopRoom)) {
      return null;
    }
    observe(); // the shop screen current right now counts
    return shopSeenIn.get() == room;
  }

  /**
   * {@code screens} (class docs). The shop's and the reward screen's records come from the state's own
   * builder, continued: their cards join its card table after the state's ({@code n} of them), the shop's
   * first. The other screens' scalars come from a builder of their own, whose card table is thrown away
   * (a grid's or a card reward's cards must not join the state's).
   */
  static Map<String, Object> screens(Canon.Builder b, AbstractRoom room) throws IllegalAccessException {
    int n = b.cards.size();
    Object shop = null;
    if (room instanceof ShopRoom && ((ShopRoom) room).merchant != null) {
      shop = b.shop();
    }
    Json.Rec combatReward = b.combatReward();
    List<Object> cards = sideCards(b, n);

    Canon.Builder own = new Canon.Builder(null, new Canon.Registry(), null);
    Map<String, Object> m = new LinkedHashMap<>();
    m.put("cards", cards);
    if (shop != null) {
      Map<String, Object> s = record(shop);
      refs(s, "colored_cards", n);
      refs(s, "colorless_cards", n);
      m.put("shop", s);
    }
    Map<String, Object> grid = pick("grid", own.grid(), GRID_KEYS);
    GridCardSelectScreen g = AbstractDungeon.gridSelectScreen;
    grid.put("hovered", g.confirmScreenUp ? ordinal(b, (AbstractCard) Reflected.GRID_HOVERED.get(g), n) : null);
    grid.put("selected_count", g.selectedCards.size());
    m.put("grid", grid);
    m.put("hand_select", pick("hand_select", own.handSelect(), HAND_SELECT_KEYS));
    Map<String, Object> cardReward = pick("card_reward", own.cardReward(), CARD_REWARD_KEYS);
    cardReward.put("r_item", rItem());
    m.put("card_reward", cardReward);
    m.put("combat_reward", combatReward(combatReward, room, n));
    m.put("boss_relic", pick("boss_relic", own.bossRelic(), BOSS_RELIC_KEYS));
    return m;
  }

  /** {@code screens.combat_reward}: the block's scalars, the items with their card references, the room slots. */
  @SuppressWarnings("unchecked")
  private static Map<String, Object> combatReward(Json.Rec rec, AbstractRoom room, int n) {
    Map<String, Object> m = pick("combat_reward", rec, COMBAT_REWARD_KEYS);
    List<Object> items = (List<Object>) record(rec).get("rewards");
    List<RewardItem> screen = AbstractDungeon.combatRewardScreen.rewards;
    List<Object> slots = new ArrayList<>(screen.size());
    for (int i = 0; i < screen.size(); i++) {
      Integer slot = room == null ? null : identityIndex(room.rewards, screen.get(i));
      slots.add(slot);
      Map<String, Object> item = (Map<String, Object>) items.get(i);
      refs(item, "cards", n);
      if (slot == null) {
        item.put("relic_link", null); // the link is the room's (the engine's side list: no room slot, no link)
      }
    }
    m.put("rewards", items);
    m.put("room_slots", slots);
    return m;
  }

  /** {@code screens.card_reward.r_item} (class docs). */
  private static Integer rItem() {
    if (AbstractDungeon.screen != AbstractDungeon.CurrentScreen.CARD_REWARD) {
      return null;
    }
    RewardItem it = AbstractDungeon.cardRewardScreen.rItem;
    return it == null ? null : identityIndex(AbstractDungeon.combatRewardScreen.rewards, it);
  }

  /** The index of this very object in the list, or null. */
  private static Integer identityIndex(List<?> l, Object o) {
    for (int i = 0; i < l.size(); i++) {
      if (l.get(i) == o) {
        return i;
      }
    }
    return null;
  }

  /** The card's ordinal in the state's card table (the builder's first {@code n} cards), or null. */
  private static Integer ordinal(Canon.Builder b, AbstractCard c, int n) {
    if (c == null) {
      return null;
    }
    for (int i = 0; i < n; i++) {
      if (b.cards.get(i) == c) {
        return i;
      }
    }
    return null;
  }

  /**
   * {@code screens.cards}: the records of the cards the continued builder holds past the state's {@code n},
   * by the writer's own {@code cardRecords()} over the continued table (so a record's own references are
   * numbered as the state's are), each {@code uuid} renumbered as the class docs say.
   */
  @SuppressWarnings("unchecked")
  private static List<Object> sideCards(Canon.Builder b, int n) {
    List<Object> out = new ArrayList<>();
    if (b.cards.size() == n) {
      return out;
    }
    HashSet<UUID> stateUuids = new HashSet<>();
    for (int i = 0; i < n; i++) {
      stateUuids.add(b.cards.get(i).uuid);
    }
    int classes = stateUuids.size();
    List<Object> all = b.cardRecords();
    for (int i = n; i < all.size(); i++) {
      Map<String, Object> rec = record(all.get(i));
      long u = ((Number) rec.get("uuid")).longValue();
      if (u >= classes) {
        rec.put("uuid", -(1 + u - classes));
      }
      out.add(rec);
    }
    return out;
  }

  /** In a record, the card list at {@code key} (if it is one) with every ordinal past the state's as {@code "x<k>"}. */
  @SuppressWarnings("unchecked")
  private static void refs(Map<String, Object> rec, String key, int n) {
    Object v = rec.get(key);
    if (!(v instanceof List)) {
      return;
    }
    List<Object> l = (List<Object>) v;
    for (int i = 0; i < l.size(); i++) {
      long o = ((Number) l.get(i)).longValue();
      if (o >= n) {
        l.set(i, "x" + (o - n));
      }
    }
  }

  /**
   * A writer's record as plain values: its canonical text read back ({@link Json#plain}: maps, lists,
   * strings, booleans, longs, null), so every encoding is the state's own.
   */
  @SuppressWarnings("unchecked")
  private static Map<String, Object> record(Object writerValue) {
    return (Map<String, Object>) Json.plain(new JsonParser().parse(Json.write(writerValue)));
  }

  /**
   * {@code keys} of a writer's record ({@link Json.Rec}: the last put of a key wins, as the writer
   * writes it; or a {@code Map}), each a plain scalar; throws if one is missing or is not.
   */
  static Map<String, Object> pick(String screen, Object record, String[] keys) {
    Map<String, Object> all = new LinkedHashMap<>();
    if (record instanceof Json.Rec) {
      Json.Rec r = (Json.Rec) record;
      for (int i = 0; i < r.size(); i++) {
        all.put(r.key(i), r.value(i));
      }
    } else {
      for (Map.Entry<?, ?> e : ((Map<?, ?>) record).entrySet()) {
        all.put((String) e.getKey(), e.getValue());
      }
    }
    Map<String, Object> out = new LinkedHashMap<>();
    for (String k : keys) {
      if (!all.containsKey(k)) {
        throw new IllegalStateException("screens." + screen + ": the writer's record has no " + k);
      }
      Object v = all.get(k);
      if (!(v instanceof Boolean || v instanceof Integer || v instanceof String)) {
        throw new IllegalStateException(
            "screens." + screen + "." + k + ": not a plain scalar: " + (v == null ? "null" : v.getClass().getName()));
      }
      out.put(k, v);
    }
    return out;
  }

  /**
   * The game's fields read by reflection, as {@code {class, field, type}} (the mod's build checks each
   * against the pinned jar: java/bridge-mod/check/AnchorCheck.java): this class's own ({@link
   * Reflected}), then those the writer's screen functions read by name for {@link #screens}
   * (Canon.java's {@code grid}, {@code handSelect}, {@code cardReward}, {@code combatReward}, {@code
   * bossRelic}, {@code shop}), each looked up from the declared class up through its superclasses.
   */
  public static String[][] reflectedFields() {
    String grid = GridCardSelectScreen.class.getName();
    String hand = HandCardSelectScreen.class.getName();
    String reward = CardRewardScreen.class.getName();
    String combat = CombatRewardScreen.class.getName();
    String boss = BossRelicSelectScreen.class.getName();
    String shop = "com.megacrit.cardcrawl.shop.ShopScreen";
    return new String[][] {
      {CentennialPuzzle.class.getName(), "usedThisCombat", "boolean"},
      {OrangePellets.class.getName(), "ATTACK", "boolean"},
      {OrangePellets.class.getName(), "POWER", "boolean"},
      {OrangePellets.class.getName(), "SKILL", "boolean"},
      {AbstractRelic.class.getName(), "pulse", "boolean"},
      {ProceedButton.class.getName(), "isHidden", "boolean"},
      {CampfireUI.class.getName(), "hideStuffTimer", "float"},
      {grid, "hoveredCard", AbstractCard.class.getName()},
      {grid, "canCancel", "boolean"},
      {grid, "cardSelectAmount", "int"},
      {grid, "numCards", "int"},
      {grid, "ritualAnimTimer", "float"},
      {"com.megacrit.cardcrawl.ui.buttons.GridSelectConfirmButton", "isHidden", "boolean"},
      {hand, "anyNumber", "boolean"},
      {hand, "forTransform", "boolean"},
      {hand, "forUpgrade", "boolean"},
      {reward, "chooseOne", "boolean"},
      {reward, "codex", "boolean"},
      {reward, "discovery", "boolean"},
      {reward, "draft", "boolean"},
      {reward, "skippable", "boolean"},
      {reward, "skipButton", "com.megacrit.cardcrawl.ui.buttons.SkipCardButton"},
      {"com.megacrit.cardcrawl.ui.buttons.SkipCardButton", "isHidden", "boolean"},
      {combat, "labelOverride", "java.lang.String"},
      {combat, "mug", "boolean"},
      {combat, "smoke", "boolean"},
      {boss, "isDone", "boolean"},
      {boss, "cancelButton", "com.megacrit.cardcrawl.screens.mainMenu.MenuCancelButton"},
      {"com.megacrit.cardcrawl.screens.mainMenu.MenuCancelButton", "isHidden", "boolean"},
      {shop, "relics", "java.util.ArrayList"},
      {shop, "potions", "java.util.ArrayList"},
    };
  }

  /** This class's own reflected fields ({@link #reflectedFields}' first eight), resolved on first use. */
  private static final class Reflected {
    static final Field CENTENNIAL_USED = R.field(CentennialPuzzle.class, "usedThisCombat");
    static final Field PELLETS_ATTACK = R.field(OrangePellets.class, "ATTACK");
    static final Field PELLETS_POWER = R.field(OrangePellets.class, "POWER");
    static final Field PELLETS_SKILL = R.field(OrangePellets.class, "SKILL");
    static final Field RELIC_PULSE = R.field(AbstractRelic.class, "pulse");
    static final Field PROCEED_HIDDEN = R.field(ProceedButton.class, "isHidden");
    static final Field CAMPFIRE_HIDE_TIMER = R.field(CampfireUI.class, "hideStuffTimer");
    static final Field GRID_HOVERED = R.field(GridCardSelectScreen.class, "hoveredCard");
  }
}
