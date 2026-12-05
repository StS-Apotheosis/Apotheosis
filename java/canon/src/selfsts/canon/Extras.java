package selfsts.canon;

import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.relics.CentennialPuzzle;
import com.megacrit.cardcrawl.relics.EmotionChip;
import com.megacrit.cardcrawl.relics.OrangePellets;
import com.megacrit.cardcrawl.relics.SlaversCollar;
import com.megacrit.cardcrawl.screens.CardRewardScreen;
import com.megacrit.cardcrawl.screens.CombatRewardScreen;
import com.megacrit.cardcrawl.screens.select.BossRelicSelectScreen;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.screens.select.HandCardSelectScreen;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The side values the engine's reader takes beside a canonical state ({@code
 * sts_engine::canonical::load::extras}, whose doc comment is their spec): values both engines keep
 * and lockstep does not compare. Read from the game's own fields at the moment of the dump, for the
 * bridge's mod (notes/communication-mod-notes.md "Recovering after losing track"):
 *
 * <ul>
 *   <li>{@code last_combat_metric_key}: {@code AbstractDungeon.lastCombatMetricKey}, or null;
 *   <li>{@code map_rooms}: {@code AbstractDungeon.map} as rows of each node's room class, named as the
 *       writer names {@code room.class} ({@link Fields#name}: {@code "rooms.MonsterRoom"}), null for
 *       a node without a room;
 *   <li>{@code colorless_pool}: the card ids of {@code AbstractDungeon.colorlessCardPool.group} in its
 *       order (always written; the engine writes null while its pool is in the built order, and the
 *       reader takes either);
 *   <li>{@code relic_statics}: the four private statics {@code CentennialPuzzle.usedThisCombat},
 *       {@code OrangePellets.ATTACK}, {@code POWER}, {@code SKILL};
 *   <li>{@code relic_pulse}: the indices in {@code player.relics} of the relics whose protected
 *       {@code pulse} is set, among the two whose logic reads it (Emotion Chip, Slaver's Collar:
 *       J:relics/EmotionChip.java:22, 33, SlaversCollar.java:50; the engine's {@code
 *       load::reads_pulse}). Any other relic's {@code pulse} is its glow (Pocketwatch from the
 *       turn's start, Art of War until an attack), which the engine does not keep;
 *   <li>{@code screens}: the five static screen objects' logic fields whatever the current screen
 *       ({@code grid}, {@code hand_select}, {@code card_reward}, {@code combat_reward}, {@code
 *       boss_relic}), read by the writer's own screen functions ({@code Canon.Builder}'s {@code grid},
 *       {@code handSelect}, {@code cardReward}, {@code combatReward}, {@code bossRelic}) on a throwaway
 *       builder, so their meanings and encodings are the state's (a float as {@code "0x%08x"} of its
 *       bits, {@code label_override} as "the label is set"); only the reader's keys are kept (the card
 *       and item lists, and {@code card_reward}'s {@code r_item}, are dropped).
 * </ul>
 *
 * <p>The value is plain ({@code Map}, {@code List}, {@code String}, {@code Integer}, {@code Boolean},
 * null) for a JSON writer such as Gson. Reads only (reflection: {@link #reflectedFields}, checked
 * against the pinned jar by the mod's build); throws on anything unexpected. Shared by the oracle and
 * the bridge's mod (Java 8 source: {@link Canon}); the oracle does not use it.
 */
public final class Extras {
  private Extras() {}

  /** Each screen's keys, as the reader's {@code load_extras} reads them. */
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

  /** The side values now (class docs). Game thread only. */
  public static Map<String, Object> build() throws IllegalAccessException {
    Map<String, Object> x = new LinkedHashMap<>();
    x.put("last_combat_metric_key", AbstractDungeon.lastCombatMetricKey);
    x.put("map_rooms", mapRooms());
    x.put("colorless_pool", colorlessPool());
    x.put("relic_statics", relicStatics());
    x.put("relic_pulse", relicPulse());
    x.put("screens", screens());
    return x;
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

  static Map<String, Object> screens() {
    // The writer's own screen records; the builder's card table is thrown away with it.
    Canon.Builder b = new Canon.Builder(null, new Canon.Registry(), null);
    Map<String, Object> m = new LinkedHashMap<>();
    m.put("grid", pick("grid", b.grid(), GRID_KEYS));
    m.put("hand_select", pick("hand_select", b.handSelect(), HAND_SELECT_KEYS));
    m.put("card_reward", pick("card_reward", b.cardReward(), CARD_REWARD_KEYS));
    m.put("combat_reward", pick("combat_reward", b.combatReward(), COMBAT_REWARD_KEYS));
    m.put("boss_relic", pick("boss_relic", b.bossRelic(), BOSS_RELIC_KEYS));
    return m;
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
   * Reflected}), then those the writer's five screen functions read by name for {@link #screens}
   * (Canon.java's {@code grid}, {@code handSelect}, {@code cardReward}, {@code combatReward}, {@code
   * bossRelic}), each looked up from the declared class up through its superclasses.
   */
  public static String[][] reflectedFields() {
    String grid = GridCardSelectScreen.class.getName();
    String hand = HandCardSelectScreen.class.getName();
    String reward = CardRewardScreen.class.getName();
    String combat = CombatRewardScreen.class.getName();
    String boss = BossRelicSelectScreen.class.getName();
    return new String[][] {
      {CentennialPuzzle.class.getName(), "usedThisCombat", "boolean"},
      {OrangePellets.class.getName(), "ATTACK", "boolean"},
      {OrangePellets.class.getName(), "POWER", "boolean"},
      {OrangePellets.class.getName(), "SKILL", "boolean"},
      {AbstractRelic.class.getName(), "pulse", "boolean"},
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
    };
  }

  /** This class's own reflected fields ({@link #reflectedFields}' first five), resolved on first use. */
  private static final class Reflected {
    static final Field CENTENNIAL_USED = R.field(CentennialPuzzle.class, "usedThisCombat");
    static final Field PELLETS_ATTACK = R.field(OrangePellets.class, "ATTACK");
    static final Field PELLETS_POWER = R.field(OrangePellets.class, "POWER");
    static final Field PELLETS_SKILL = R.field(OrangePellets.class, "SKILL");
    static final Field RELIC_PULSE = R.field(AbstractRelic.class, "pulse");
  }
}
