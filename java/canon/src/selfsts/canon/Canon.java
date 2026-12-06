package selfsts.canon;

import com.megacrit.cardcrawl.actions.AbstractGameAction;
import com.megacrit.cardcrawl.actions.GameActionManager;
import com.megacrit.cardcrawl.actions.common.SpawnMonsterAction;
import com.megacrit.cardcrawl.actions.unique.SummonGremlinAction;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.cards.CardQueueItem;
import com.megacrit.cardcrawl.cards.DamageInfo;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.core.AbstractCreature;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.events.AbstractImageEvent;
import com.megacrit.cardcrawl.events.GenericEventDialog;
import com.megacrit.cardcrawl.events.RoomEventDialog;
import com.megacrit.cardcrawl.helpers.EventHelper;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.monsters.EnemyMoveInfo;
import com.megacrit.cardcrawl.monsters.MonsterGroup;
import com.megacrit.cardcrawl.monsters.MonsterQueueItem;
import com.megacrit.cardcrawl.potions.AbstractPotion;
import com.megacrit.cardcrawl.potions.PotionSlot;
import com.megacrit.cardcrawl.powers.AbstractPower;
import com.megacrit.cardcrawl.powers.TheBombPower;
import com.megacrit.cardcrawl.neow.NeowEvent;
import com.megacrit.cardcrawl.neow.NeowReward;
import com.megacrit.cardcrawl.neow.NeowRoom;
import com.megacrit.cardcrawl.orbs.AbstractOrb;
import com.megacrit.cardcrawl.orbs.EmptyOrbSlot;
import com.megacrit.cardcrawl.random.Random;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.rewards.RewardItem;
import com.megacrit.cardcrawl.rewards.chests.AbstractChest;
import com.megacrit.cardcrawl.rewards.chests.BossChest;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.CampfireUI;
import com.megacrit.cardcrawl.rooms.EventRoom;
import com.megacrit.cardcrawl.rooms.RestRoom;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoomBoss;
import com.megacrit.cardcrawl.screens.CardRewardScreen;
import com.megacrit.cardcrawl.screens.CombatRewardScreen;
import com.megacrit.cardcrawl.screens.select.BossRelicSelectScreen;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.screens.select.HandCardSelectScreen;
import com.megacrit.cardcrawl.shop.ShopScreen;
import com.megacrit.cardcrawl.shop.StorePotion;
import com.megacrit.cardcrawl.shop.StoreRelic;
import com.megacrit.cardcrawl.stances.AbstractStance;
import com.megacrit.cardcrawl.stances.NeutralStance;
import com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton;
import com.megacrit.cardcrawl.ui.campfire.AbstractCampfireOption;
import com.megacrit.cardcrawl.ui.panels.EnergyPanel;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import java.lang.reflect.Field;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.UUID;

/**
 * The canonical state (docs/contracts/canonical_state.md), built from Java state. The fixed
 * sections are written here field by field; every per-class private field ({@code f}) comes from
 * the configured {@link Fields} (O15: "driven by the canonical_fields.json Rust exports").
 *
 * <p><b>Format 2</b> (M3: the run block, the room's rewards, event, chest, shop and campfire, the
 * reward, boss relic, map and shop screens, {@code neowRng}) is written since {@link #FORMAT}
 * became 2, in one commit with Rust's {@code canonical::dump::FORMAT} and a re-record of every
 * fixture (canonical_state.md "The flip"); the format-1 branches stay behind the constant.
 *
 * <p>Card objects are numbered in first-seen order of the normative traversal (§5.1): the
 * sections are built in exactly that order, and {@link Builder#card} hands out the next ordinal to
 * each object not seen before.
 *
 * <p>The per-call audit dumps four times per frame, so the dump is written for speed (2026-10-01;
 * notes/design.md "Oracle performance"): records are {@link Json.Rec}s, the reflective reads of the
 * fixed records keep their {@link Field}s, and nothing hashes an object by identity (the JVM runs
 * with {@code -XX:hashCode=2}, run.sh, under which every identity hash code is the same and an
 * {@code IdentityHashMap} is a list). The game thread is the only caller.
 *
 * <p><b>One writer, two builds</b> (2026-12-05): this tree ({@code java/canon/src}: {@code Canon},
 * {@link Fields}, {@link Json}, {@link R}, {@link CanonError}) is compiled into the oracle
 * ({@code java/oracle/build.sh}, which also checks that it compiles as Java 8) and into the bridge's
 * mod ({@code java/bridge-mod/build.sh}), so lockstep verifies the very writer the mod ships. It is
 * therefore <b>Java 8 source</b> (the game runs JRE 1.8): no records, arrow switches, pattern
 * {@code instanceof}, {@code List.of}/{@code Set.of}/{@code Map.of} or other post-8 API, and it
 * names no {@code sts.oracle} class. The oracle-only parts sit in the oracle behind small seams:
 * the per-call audit's cache ({@code AuditState}, over {@link #build} and {@link #write}), the
 * {@code configure} reports ({@code FieldsReport}, a {@link Fields.Check}), O12's held classes, and
 * {@link CanonError} reported as an {@code OracleError}.
 */
public final class Canon {
  private Canon() {}

  /** The 17 logic-bearing effect classes (DESIGN §4.7; game-src-logic ALLOW list) and their timing. */
  public static final Map<String, String> LOGIC_EFFECTS = logicEffects();

  private static Map<String, String> logicEffects() {
    Map<String, String> m = new HashMap<>();
    m.put("PlayerTurnEffect", "CTOR");
    m.put("ShowCardAndAddToHandEffect", "CTOR");
    m.put("NecronomicurseEffect", "CTOR");
    m.put("FastCardObtainEffect", "IMMEDIATE");
    m.put("ObtainPotionEffect", "IMMEDIATE");
    m.put("ExhaustCardEffect", "DEFERRED");
    m.put("ShowCardAndAddToDiscardEffect", "DEFERRED");
    m.put("ShowCardAndAddToDrawPileEffect", "DEFERRED");
    m.put("ShowCardAndObtainEffect", "DEFERRED");
    m.put("BattleStartEffect", "DEFERRED");
    m.put("CampfireSleepEffect", "PROCESS");
    m.put("CampfireSmithEffect", "PROCESS");
    m.put("CampfireTokeEffect", "PROCESS");
    m.put("CampfireDigEffect", "PROCESS");
    m.put("CampfireLiftEffect", "PROCESS");
    m.put("ObtainKeyEffect", "PROCESS");
    m.put("CampfireRecallEffect", "PROCESS");
    return Collections.unmodifiableMap(m);
  }

  /**
   * The canonical format written (canonical_state.md §4 {@code format}): 2 since the format-2 flip
   * (M3; 1 before). Must equal Rust's {@code sts_engine::canonical::dump::FORMAT}.
   */
  public static final int FORMAT = 2;

  /** The five encounters whose monster positions come from unseeded MathUtils (DESIGN V28). */
  public static final Set<String> MATHUTILS_ENCOUNTERS =
      Collections.unmodifiableSet(
          new LinkedHashSet<>(
              Arrays.asList("Exordium Thugs", "Exordium Wildlife", "3 Byrds", "4 Byrds", "Chosen and Byrds")));

  /** The orphan registry of one combat (§5.4): each member once, in the order it joined. */
  public static final class Registry {
    Object group;
    final ArrayList<AbstractCard> members = new ArrayList<>();

    void clear() {
      members.clear();
    }
  }

  /** A finished dump: the state value, its canonical bytes and hash, and warnings. */
  public static final class Dump {
    private final Json.Rec state;
    private final String canonical;
    private final String hash;
    private final TreeSet<String> warnings;

    Dump(Json.Rec state, String canonical, String hash, TreeSet<String> warnings) {
      this.state = state;
      this.canonical = canonical;
      this.hash = hash;
      this.warnings = warnings;
    }

    public Json.Rec state() {
      return state;
    }

    public String canonical() {
      return canonical;
    }

    public String hash() {
      return hash;
    }

    public TreeSet<String> warnings() {
      return warnings;
    }
  }

  // The private fields of the fixed records.
  private static final Field CARD_IS_MULTI_DAMAGE = R.field(AbstractCard.class, "isMultiDamage");
  private static final Field CARD_DAMAGE_TYPE = R.field(AbstractCard.class, "damageType");
  private static final Field POWER_IS_TURN_BASED = R.field(AbstractPower.class, "isTurnBased");
  private static final Field MONSTER_MOVE = R.field(AbstractMonster.class, "move");
  private static final Field MONSTER_INTENT_DMG = R.field(AbstractMonster.class, "intentDmg");
  private static final Field MONSTER_INTENT_BASE_DMG = R.field(AbstractMonster.class, "intentBaseDmg");
  private static final Field MONSTER_INTENT_MULTI_AMT = R.field(AbstractMonster.class, "intentMultiAmt");
  private static final Field MONSTER_IS_MULTI_DMG = R.field(AbstractMonster.class, "isMultiDmg");
  private static final Field ACTION_DURATION = R.field(AbstractGameAction.class, "duration");
  private static final Field ACTION_START_DURATION = R.field(AbstractGameAction.class, "startDuration");
  private static final Field ORB_BASE_EVOKE_AMOUNT = R.field(AbstractOrb.class, "baseEvokeAmount");
  private static final Field ORB_BASE_PASSIVE_AMOUNT = R.field(AbstractOrb.class, "basePassiveAmount");
  private static final Field RELIC_PULSE = R.field(AbstractRelic.class, "pulse");
  /** EmotionChip.ID (J:relics/EmotionChip.java): the one relic whose record writes {@code pulse}. */
  private static final String EMOTION_CHIP_ID = "Emotion Chip";
  // Format 2.
  private static final Field EVENT_SCREEN_NUM = R.field(AbstractEvent.class, "screenNum");
  private static final Field ROOM_EVENT_SHOW = R.field(RoomEventDialog.class, "show");
  private static final Field GENERIC_EVENT_SHOW = R.field(GenericEventDialog.class, "show");
  private static final Field CHEST_HB = R.field(AbstractChest.class, "hb");
  private static final Field CAMPFIRE_BUTTONS = R.field(CampfireUI.class, "buttons");
  private static final Field BOSS_RELIC_IS_DONE = R.field(BossRelicSelectScreen.class, "isDone");
  private static final Field BOSS_RELIC_CANCEL = R.field(BossRelicSelectScreen.class, "cancelButton");
  private static final Field SHOP_RELICS = R.field(ShopScreen.class, "relics");
  private static final Field SHOP_POTIONS = R.field(ShopScreen.class, "potions");
  private static final Field COMBAT_REWARD_LABEL = R.field(CombatRewardScreen.class, "labelOverride");
  private static final Field COMBAT_REWARD_MUG = R.field(CombatRewardScreen.class, "mug");
  private static final Field COMBAT_REWARD_SMOKE = R.field(CombatRewardScreen.class, "smoke");
  private static final Field PROCEED_CALLING_BELL_CHECK =
      R.field(com.megacrit.cardcrawl.ui.buttons.ProceedButton.class, "callingBellCheck");
  private static final Field GRID_RITUAL_ANIM_TIMER = R.field(GridCardSelectScreen.class, "ritualAnimTimer");

  /** The writer's buffer, kept between dumps (a state is up to some hundreds of kilobytes). */
  private static final StringBuilder BUFFER = new StringBuilder(1 << 16);

  /** {@code "m0"}, {@code "m1"}, … and {@code "s0"}, …: the creature references (protocol.md §8). */
  private static final String[] MONSTER_REF = refs("m");
  private static final String[] SPAWN_REF = refs("s");

  private static String[] refs(String prefix) {
    String[] out = new String[16];
    for (int k = 0; k < out.length; k++) {
      out[k] = prefix + k;
    }
    return out;
  }

  /**
   * Dumps the current state. At a protocol dump point ({@code dumpPoint}) the registry is updated
   * after the dump (§5.4); otherwise (the per-call audit) it is only read. {@code auditRunning}, if
   * non-null, is the running action whose {@code duration} and {@code is_done} the audit state
   * leaves out (DESIGN §9.6 item 7).
   */
  public static Dump dump(Fields fields, Registry reg, boolean dumpPoint, AbstractGameAction auditRunning) {
    Builder b = new Builder(fields, reg, auditRunning);
    Json.Rec state = b.build();
    if (dumpPoint) {
      b.updateRegistry();
    }
    String canonical = Json.write(state, BUFFER);
    return new Dump(state, canonical, Json.hex64(Json.fnv1a64(canonical)), b.warnings);
  }

  /**
   * The state value away from a dump point, unwritten: what {@link #dump} builds, without the
   * registry's update (the registry is only read), the bytes, the hash or the warnings. For the
   * oracle's per-call audit, which reuses the last state's bytes when the new state is the same
   * value ({@code AuditState}); the build puts nothing into a state that changes afterwards (a
   * card's {@code multiDamage} is copied).
   */
  public static Json.Rec build(Fields fields, Registry reg, AbstractGameAction auditRunning) {
    return new Builder(fields, reg, auditRunning).build();
  }

  /** The canonical bytes of a state from {@link #build}, written through the writer's kept buffer. */
  public static String write(Json.Rec state) {
    return Json.write(state, BUFFER);
  }

  static final class Builder {
    final Fields fields;
    final Registry reg;
    final AbstractGameAction auditRunning;
    final TreeSet<String> warnings = new TreeSet<>();
    /** The card table: a card's ordinal is its index. */
    final ArrayList<AbstractCard> cards = new ArrayList<>();
    /**
     * The ordinals by card object: an open-addressing table of {@code ordinal + 1} (0 = empty),
     * probed from the card's uuid; the object's identity decides a match. Cards that share a uuid
     * (a combat copy and its master-deck card) sit in neighbouring slots.
     */
    private int[] slots = new int[256];
    /** By ordinal: the card was met from traversal step 2 on (§5.4: it is not an orphan). */
    private boolean[] reached = new boolean[128];
    /** By ordinal: the card is in the registry (filled by step 11, read by {@link #updateRegistry}). */
    private boolean[] member = new boolean[128];
    boolean countReached;
    List<AbstractMonster> monsters = Collections.emptyList();
    final AbstractPlayer p = AbstractDungeon.player;
    AbstractRoom room;

    Builder(Fields fields, Registry reg, AbstractGameAction auditRunning) {
      this.fields = fields;
      this.reg = reg;
      this.auditRunning = auditRunning;
    }

    Json.Rec build() {
      room = AbstractDungeon.currMapNode == null ? null : AbstractDungeon.getCurrRoom();
      MonsterGroup g = room == null ? null : room.monsters;
      if (g != reg.group) {
        reg.clear();
        reg.group = g;
      }
      monsters = g == null ? Collections.<AbstractMonster>emptyList() : g.monsters;
      GameActionManager am = AbstractDungeon.actionManager;

      Json.Rec s = Json.rec(16);
      s.put("format", FORMAT);
      s.put("run", run());
      Json.Rec roomRec = room();
      s.put("room", roomRec);
      Json.Rec uiRec = ui();
      s.put("ui", uiRec);
      s.put("rng", rng());

      // The traversal (§5.1), in order.
      Json.Rec player = Json.rec(32);
      player.put("master_deck", pile(p.masterDeck));                                   // 1
      countReached = true;
      player.put("hand", pile(p.hand));                                                // 2
      player.put("draw", pile(p.drawPile));
      player.put("discard", pile(p.discardPile));
      player.put("exhaust", pile(p.exhaustPile));
      player.put("limbo", pile(p.limbo));
      player.put("card_in_use", cardOrNull(p.cardInUse));                              // 3
      Json.Rec amRec = Json.rec(32);
      amRec.put("current", am.currentAction == null ? null : action(am.currentAction)); // 4
      amRec.put("actions", actions(am.actions));
      amRec.put("pre_turn_actions", actions(am.preTurnActions));
      List<Object> cq = Json.arr();                                                    // 5
      for (CardQueueItem i : am.cardQueue) {
        cq.add(cardQueueItem(i));
      }
      amRec.put("card_queue", cq);
      amRec.put("cards_played_this_turn", cardList(am.cardsPlayedThisTurn));           // 6
      amRec.put("cards_played_this_combat", cardList(am.cardsPlayedThisCombat));
      amRec.put("last_card", cardOrNull(am.lastCard));
      player.put("powers", powers(p.powers));                                          // 7
      List<Object> mons = Json.arr();
      for (AbstractMonster m : monsters) {
        mons.add(monster(m));
      }
      player.put("relics", relics(p.relics));                                          // 8
      screenHolders(uiRec);                                                            // 9
      if (FORMAT >= 2) {
        roomHolders(roomRec);                                                          // 9b
      }
      s.put("effects", effects());                                                     // 10
      countReached = false;
      List<Object> orphans = Json.arr();                                               // 11
      for (AbstractCard c : reg.members) {
        int o = ordinal(c);
        if (o < 0 || !reached[o]) {
          o = card(c);
          orphans.add(o);
        }
        member[o] = true;
      }

      playerScalars(player);
      s.put("player", player);
      s.put("monsters", mons);
      amScalars(am, amRec);
      s.put("am", amRec);
      s.put("orphans", orphans);
      s.put("cards", cardRecords());
      return s;
    }

    /**
     * After {@link #build}: every card of the five piles joins the registry unless it is a member.
     * The traversal gave each of them an ordinal, and step 11 marked the members' ordinals.
     */
    void updateRegistry() {
      for (CardGroup g : new CardGroup[] {p.hand, p.drawPile, p.discardPile, p.exhaustPile, p.limbo}) {
        for (AbstractCard c : g.group) {
          int o = card(c);
          if (!member[o]) {
            member[o] = true;
            reg.members.add(c);
          }
        }
      }
    }

    // ---------------------------------------------------------------- cards

    private static int slotOf(AbstractCard c) {
      UUID u = c.uuid;
      int h = u == null ? 0 : u.hashCode();
      return h ^ (h >>> 16);
    }

    /** The card's ordinal, or -1 if the traversal has not met it. */
    private int ordinal(AbstractCard c) {
      int mask = slots.length - 1;
      for (int i = slotOf(c) & mask; ; i = (i + 1) & mask) {
        int s = slots[i];
        if (s == 0) {
          return -1;
        }
        if (cards.get(s - 1) == c) {
          return s - 1;
        }
      }
    }

    private void insert(AbstractCard c, int ordinal) {
      int mask = slots.length - 1;
      int i = slotOf(c) & mask;
      while (slots[i] != 0) {
        i = (i + 1) & mask;
      }
      slots[i] = ordinal + 1;
    }

    int card(AbstractCard c) {
      int o = ordinal(c);
      if (o < 0) {
        o = cards.size();
        cards.add(c);
        if (2 * cards.size() > slots.length) {
          slots = new int[2 * slots.length];
          for (int k = 0; k < o; k++) {
            insert(cards.get(k), k);
          }
        }
        insert(c, o);
        if (o == reached.length) {
          reached = java.util.Arrays.copyOf(reached, 2 * o);
          member = java.util.Arrays.copyOf(member, 2 * o);
        }
      }
      if (countReached) {
        reached[o] = true;
      }
      return o;
    }

    Object cardOrNull(AbstractCard c) {
      return c == null ? null : card(c);
    }

    int[] pile(CardGroup g) {
      return cardList(g.group);
    }

    int[] cardList(Collection<AbstractCard> l) {
      int[] out = new int[l.size()];
      int n = 0;
      for (AbstractCard c : l) {
        out[n++] = card(c);
      }
      return out;
    }

    // Called a second time by Extras.sideCards, after build(), over the table the side lists continued: each
    // call builds new records for every card of the table and leaves pendingUuids empty, and must go on doing so.
    List<Object> cardRecords() {
      List<Object> out = Json.arr();
      Map<UUID, Integer> uuids = new HashMap<>();
      // A card class's own f could reach further cards; they are appended as they are met.
      for (int i = 0; i < cards.size(); i++) {
        AbstractCard c = cards.get(i);
        Integer u = uuids.get(c.uuid);
        if (u == null) {
          u = uuids.size();
          uuids.put(c.uuid, u);
        }
        out.add(cardRecord(c, u));
      }
      // The `uuid` fields (§13), now that every uuid class is numbered: the class of the cards
      // holding the field's UUID, -1 when no card of the table holds it, null for null.
      for (PendingUuid p : pendingUuids) {
        p.rec.put(p.name, p.uuid == null ? null : uuids.getOrDefault(p.uuid, -1));
      }
      pendingUuids.clear();
      return out;
    }

    /** A {@code uuid} field met by {@link #f}; {@link #cardRecords} puts its value. */
    private static final class PendingUuid {
      final Json.Rec rec;
      final String name;
      final UUID uuid;

      PendingUuid(Json.Rec rec, String name, UUID uuid) {
        this.rec = rec;
        this.name = name;
        this.uuid = uuid;
      }
    }

    /** The {@code uuid} fields met so far, in traversal order. */
    private final ArrayList<PendingUuid> pendingUuids = new ArrayList<>();

    Json.Rec cardRecord(AbstractCard c, int uuid) {
      Json.Rec m = Json.rec(48);
      m.put("id", c.cardID);
      m.put("uuid", uuid);
      m.put("upgraded", c.upgraded);
      m.put("times_upgraded", c.timesUpgraded);
      m.put("misc", c.misc);
      m.put("cost", c.cost);
      m.put("cost_for_turn", c.costForTurn);
      m.put("is_cost_modified", c.isCostModified);
      m.put("is_cost_modified_for_turn", c.isCostModifiedForTurn);
      m.put("free_to_play_once", c.freeToPlayOnce);
      m.put("energy_on_use", c.energyOnUse);
      m.put("ignore_energy_on_use", c.ignoreEnergyOnUse);
      m.put("base_damage", c.baseDamage);
      m.put("damage", c.damage);
      m.put("is_damage_modified", c.isDamageModified);
      m.put("base_block", c.baseBlock);
      m.put("block", c.block);
      m.put("is_block_modified", c.isBlockModified);
      m.put("base_magic", c.baseMagicNumber);
      m.put("magic", c.magicNumber);
      m.put("is_magic_modified", c.isMagicNumberModified);
      m.put("base_heal", c.baseHeal);
      m.put("heal", c.heal);
      m.put("base_draw", c.baseDraw);
      m.put("draw", c.draw);
      m.put("base_discard", c.baseDiscard);
      m.put("discard", c.discard);
      m.put("multi_damage", c.multiDamage == null ? null : c.multiDamage.clone()); // the game writes to its array
      m.put("is_multi_damage", (Boolean) R.get(CARD_IS_MULTI_DAMAGE, c));
      m.put("damage_type", R.get(CARD_DAMAGE_TYPE, c));
      m.put("damage_type_for_turn", c.damageTypeForTurn);
      m.put("target", c.target);
      m.put("exhaust", c.exhaust);
      m.put("exhaust_on_use_once", c.exhaustOnUseOnce);
      m.put("exhaust_on_fire", c.exhaustOnFire);
      m.put("is_ethereal", c.isEthereal);
      m.put("retain", c.retain);
      m.put("self_retain", c.selfRetain);
      m.put("is_innate", c.isInnate);
      m.put("purge_on_use", c.purgeOnUse);
      m.put("dont_trigger_on_use", c.dontTriggerOnUseCard);
      m.put("is_in_autoplay", c.isInAutoplay);
      m.put("return_to_hand", c.returnToHand);
      m.put("shuffle_back", c.shuffleBackIntoDrawPile);
      m.put("in_bottle_flame", c.inBottleFlame);
      m.put("in_bottle_lightning", c.inBottleLightning);
      m.put("in_bottle_tornado", c.inBottleTornado);
      m.put("f", f(c));
      return m;
    }

    // ---------------------------------------------------------------- creatures

    Object creature(AbstractCreature c) {
      if (c == null) {
        return null;
      }
      if (c == p) {
        return "p";
      }
      for (int k = 0; k < monsters.size(); k++) {
        if (monsters.get(k) == c) {
          return k < MONSTER_REF.length ? MONSTER_REF[k] : "m" + k;
        }
      }
      if (c instanceof AbstractPlayer) {
        throw CanonError.internal("dump: a player object that is not AbstractDungeon.player");
      }
      int k = pendingSpawn(c);
      if (k >= 0) {
        return k < SPAWN_REF.length ? SPAWN_REF[k] : "s" + k;
      }
      throw CanonError.internal(
          "dump: a reference to monster " + c.id + " that is not in the current room's list (canonical_state.md §13)");
    }

    /**
     * A monster a queued {@code SpawnMonsterAction} or {@code SummonGremlinAction} holds before
     * its first {@code update()} adds it to the list (canonical_state.md §13): its index among the
     * queued actions of those two classes (the current action, then {@code actions} in order), or
     * -1.
     */
    static int pendingSpawn(AbstractCreature c) {
      GameActionManager am = AbstractDungeon.actionManager;
      List<AbstractGameAction> held = new ArrayList<>();
      if (am.currentAction != null) {
        held.add(am.currentAction);
      }
      held.addAll(am.actions);
      int k = 0;
      for (AbstractGameAction a : held) {
        Object m;
        if (a instanceof SpawnMonsterAction) {
          m = R.get(a, SpawnMonsterAction.class, "m");
        } else if (a instanceof SummonGremlinAction) {
          m = R.get(a, SummonGremlinAction.class, "m");
        } else {
          continue;
        }
        if (m == c) {
          return k;
        }
        k++;
      }
      return -1;
    }

    // ---------------------------------------------------------------- sections

    Json.Rec run() {
      Json.Rec m = Json.rec(24);
      m.put("act", AbstractDungeon.actNum);
      m.put("floor", AbstractDungeon.floorNum);
      m.put("ascension", AbstractDungeon.ascensionLevel);
      if (FORMAT >= 2) {
        // canonical_state.md §6 `run` (format 2): the map position and path, the lists and
        // pools, the pity counters, the purge cost, the ?-room chances.
        m.put("first_room_chosen", AbstractDungeon.firstRoomChosen);
        com.megacrit.cardcrawl.map.MapRoomNode n = AbstractDungeon.currMapNode;
        m.put("curr_map_node", n == null ? null : Arrays.asList(n.x, n.y));
        List<Object> path = Json.arr();
        for (int i = 0; i < AbstractDungeon.pathX.size(); i++) {
          path.add(Arrays.asList(AbstractDungeon.pathX.get(i), AbstractDungeon.pathY.get(i)));
        }
        m.put("path", path);
        m.put("monster_list", new ArrayList<Object>(AbstractDungeon.monsterList));
        m.put("elite_monster_list", new ArrayList<Object>(AbstractDungeon.eliteMonsterList));
        m.put("boss_list", new ArrayList<Object>(AbstractDungeon.bossList));
        m.put("boss_key", AbstractDungeon.bossKey);
        m.put("event_list", new ArrayList<Object>(AbstractDungeon.eventList));
        m.put("shrine_list", new ArrayList<Object>(AbstractDungeon.shrineList));
        m.put("special_one_time_event_list", new ArrayList<Object>(AbstractDungeon.specialOneTimeEventList));
        Json.Rec pools = Json.rec(5);
        pools.put("common", new ArrayList<Object>(AbstractDungeon.commonRelicPool));
        pools.put("uncommon", new ArrayList<Object>(AbstractDungeon.uncommonRelicPool));
        pools.put("rare", new ArrayList<Object>(AbstractDungeon.rareRelicPool));
        pools.put("shop", new ArrayList<Object>(AbstractDungeon.shopRelicPool));
        pools.put("boss", new ArrayList<Object>(AbstractDungeon.bossRelicPool));
        m.put("relic_pools", pools);
        m.put("relics_to_remove_on_start", new ArrayList<Object>(AbstractDungeon.relicsToRemoveOnStart));
        m.put("card_blizz_randomizer", AbstractDungeon.cardBlizzRandomizer);
        m.put("blizzard_potion_mod", AbstractRoom.blizzardPotionMod);
        m.put("purge_cost", ShopScreen.purgeCost);
        // EventHelper's running ?-room chances (J:helpers/EventHelper.java:79-82, 213-220:
        // getChances() is [ELITE, MONSTER, SHOP, TREASURE]): rolled and moved by every roll
        // (:90-196), reset per act (:198-204), f32 bits.
        List<Float> ch = EventHelper.getChances();
        Json.Rec chances = Json.rec(4);
        chances.put("elite", Json.f32(ch.get(0)));
        chances.put("monster", Json.f32(ch.get(1)));
        chances.put("shop", Json.f32(ch.get(2)));
        chances.put("treasure", Json.f32(ch.get(3)));
        m.put("event_chances", chances);
        // The final act (canonical_state.md §6 `run.final_act`): only while
        // Settings.isFinalActAvailable (a new_run with final_act), so a run with it off dumps what
        // it always did. The three keys (J:core/Settings.java:48-50) and the current map's nodes
        // whose hasEmeraldKey is set (setEmeraldElite's burning elite,
        // J:dungeons/AbstractDungeon.java:544-561), as [x, y] in row then column order.
        if (com.megacrit.cardcrawl.core.Settings.isFinalActAvailable) {
          Json.Rec fa = Json.rec(4);
          List<Object> nodes = Json.arr();
          if (AbstractDungeon.map != null) {
            for (ArrayList<com.megacrit.cardcrawl.map.MapRoomNode> row : AbstractDungeon.map) {
              for (com.megacrit.cardcrawl.map.MapRoomNode node : row) {
                if (node.hasEmeraldKey) {
                  nodes.add(Arrays.asList(node.x, node.y));
                }
              }
            }
          }
          fa.put("emerald_nodes", nodes);
          fa.put("has_emerald_key", com.megacrit.cardcrawl.core.Settings.hasEmeraldKey);
          fa.put("has_ruby_key", com.megacrit.cardcrawl.core.Settings.hasRubyKey);
          fa.put("has_sapphire_key", com.megacrit.cardcrawl.core.Settings.hasSapphireKey);
          m.put("final_act", fa);
        }
      }
      return m;
    }

    Json.Rec room() {
      Json.Rec m = Json.rec(16);
      m.put("class", room == null ? null : Fields.name(room.getClass()));
      m.put("phase", room == null ? null : room.phase);
      m.put("is_battle_over", room != null && room.isBattleOver);
      m.put("cannot_lose", room != null && room.cannotLose);
      m.put("skip_monster_turn", room != null && room.skipMonsterTurn);
      m.put("smoked", room != null && room.smoked);
      m.put("mugged", room != null && room.mugged);
      m.put(
          "combat_start_pending",
          room != null && room.phase == AbstractRoom.RoomPhase.COMBAT && AbstractRoom.waitTimer > 0.0F);
      if (FORMAT >= 2) {
        // canonical_state.md §6 `room` (format 2): the four flags every room has. The rewards and
        // the room's object (event, chest, shop, campfire) are traversal step 9b (roomHolders).
        m.put("elite_trigger", room != null && room.eliteTrigger);
        m.put("combat_event", room != null && room.combatEvent);
        m.put("reward_allowed", room == null || room.rewardAllowed);
        m.put("reward_time", room != null && room.rewardTime);
      }
      return m;
    }

    /**
     * Traversal step 9b (format 2, canonical_state.md §5.1, §6): the room's rewards (every item,
     * claimed ones too) and, by the room's class, its event, chest, shop or campfire.
     */
    void roomHolders(Json.Rec roomRec) {
      roomRec.put("rewards", room == null ? Json.arr() : rewards(room.rewards));
      if (room instanceof EventRoom || room instanceof NeowRoom) {
        roomRec.put("event", room.event == null ? null : event(room.event));
      }
      if (room instanceof TreasureRoom) {
        TreasureRoom tr = (TreasureRoom) room;
        roomRec.put("chest", tr.chest == null ? null : chest(tr.chest));
      } else if (room instanceof TreasureRoomBoss) {
        TreasureRoomBoss tb = (TreasureRoomBoss) room;
        roomRec.put("chest", tb.chest == null ? null : chest(tb.chest));
        roomRec.put("chose_relic", tb.choseRelic);
      }
      if (room instanceof ShopRoom) {
        ShopRoom sr = (ShopRoom) room;
        Json.Rec shop = Json.rec(2);
        shop.put("merchant", sr.merchant != null);
        shop.put("rarity_bonus", sr.shopRarityBonus);
        roomRec.put("shop", shop);
      }
      if (room instanceof RestRoom) {
        RestRoom rr = (RestRoom) room;
        roomRec.put("campfire", rr.campfireUI == null ? null : campfire(rr.campfireUI));
      }
    }

    /** The reward item records of a list (canonical_state.md §6), with `relic_link` as an index. */
    List<Object> rewards(List<RewardItem> items) {
      List<Object> out = Json.arr();
      for (RewardItem it : items) {
        Json.Rec m = Json.rec(9);
        m.put("type", it.type);
        m.put("gold", it.goldAmt);
        m.put("bonus_gold", it.bonusGold);
        m.put("relic", it.relic == null ? null : it.relic.relicId);
        m.put("potion", it.potion == null ? null : it.potion.ID);
        m.put("cards", it.cards == null ? null : cardList(it.cards));
        m.put("ignore_reward", it.ignoreReward);
        m.put("is_done", it.isDone);
        Integer link = null;
        if (it.relicLink != null) {
          for (int k = 0; k < items.size(); k++) {
            if (items.get(k) == it.relicLink) {
              link = k;
            }
          }
        }
        m.put("relic_link", link);
        out.add(m);
      }
      return out;
    }

    /** The event record (canonical_state.md §6): the base fields, the dialog's flags, the class's f. */
    Json.Rec event(AbstractEvent ev) {
      Json.Rec m = Json.rec(10);
      m.put("class", Fields.name(ev.getClass()));
      m.put("has_focus", ev.hasFocus);
      m.put("has_dialog", ev.hasDialog);
      m.put("combat_time", ev.combatTime);
      m.put("no_cards_in_rewards", ev.noCardsInRewards);
      m.put("screen_num", R.get(EVENT_SCREEN_NUM, ev));
      m.put("options_selected", new ArrayList<Object>(ev.optionsSelected));
      List<LargeDialogOptionButton> opts;
      boolean shown;
      if (ev instanceof AbstractImageEvent) {
        opts = ev.imageEventText.optionList;
        shown = (Boolean) R.get(GENERIC_EVENT_SHOW, (Object) null);
      } else {
        opts = RoomEventDialog.optionList;
        shown = (Boolean) R.get(ROOM_EVENT_SHOW, ev.roomEventText);
      }
      List<Object> flags = Json.arr();
      if (shown) {
        for (LargeDialogOptionButton b : opts) {
          flags.add(b.isDisabled);
        }
      }
      m.put("dialog_options", flags);
      m.put("f", f(ev));
      return m;
    }

    /** The chest record (canonical_state.md §6). */
    Json.Rec chest(AbstractChest c) {
      Json.Rec m = Json.rec(11);
      m.put("class", Fields.name(c.getClass()));
      m.put("is_open", c.isOpen);
      m.put("gold_reward", c.goldReward);
      m.put("cursed", c.cursed);
      m.put("relic_reward", c.relicReward);
      m.put("common_chance", c.COMMON_CHANCE);
      m.put("uncommon_chance", c.UNCOMMON_CHANCE);
      m.put("rare_chance", c.RARE_CHANCE);
      m.put("gold_chance", c.GOLD_CHANCE);
      m.put("gold_amt", c.GOLD_AMT);
      if (c instanceof BossChest) {
        BossChest bc = (BossChest) c;
        List<Object> ids = Json.arr();
        for (AbstractRelic r : bc.relics) {
          ids.add(r.relicId);
        }
        m.put("relics", ids);
      }
      return m;
    }

    /** The campfire record (canonical_state.md §6). */
    @SuppressWarnings("unchecked")
    Json.Rec campfire(CampfireUI ui) {
      Json.Rec m = Json.rec(3);
      m.put("hidden", CampfireUI.hidden);
      m.put("something_selected", ui.somethingSelected);
      List<Object> buttons = Json.arr();
      for (AbstractCampfireOption o : (List<AbstractCampfireOption>) R.get(CAMPFIRE_BUTTONS, ui)) {
        Json.Rec b = Json.rec(2);
        b.put("class", Fields.name(o.getClass()));
        b.put("usable", o.usable);
        buttons.add(b);
      }
      m.put("buttons", buttons);
      return m;
    }

    Json.Rec ui() {
      Json.Rec m = Json.rec(16);
      m.put("screen", AbstractDungeon.screen);
      m.put("is_screen_up", AbstractDungeon.isScreenUp);
      m.put("previous_screen", AbstractDungeon.previousScreen);
      m.put(
          "end_turn_enabled",
          AbstractDungeon.overlayMenu != null && AbstractDungeon.overlayMenu.endTurnButton.enabled);
      if (FORMAT >= 2) {
        // canonical_state.md §6 `ui` (format 2): the Proceed button's once-per-act Calling Bell
        // tip flag (J:ui/buttons/ProceedButton.java:55, set at :65, read and cleared at :153-159
        // and :263-269), logic a later Proceed click reads.
        m.put(
            "calling_bell_check",
            AbstractDungeon.overlayMenu != null
                && (Boolean) R.get(PROCEED_CALLING_BELL_CHECK, AbstractDungeon.overlayMenu.proceedButton));
      }
      return m;
    }

    /**
     * Traversal step 9 (§5.1): the select screen that is current, with its selected cards
     * ({@code ui.hand_select} or {@code ui.grid}, §6) or the card reward screen with its reward
     * group and discovery card ({@code ui.card_reward}). Absent under every other screen.
     */
    void screenHolders(Json.Rec uiRec) {
      if (AbstractDungeon.screen == AbstractDungeon.CurrentScreen.HAND_SELECT) {
        uiRec.put("hand_select", handSelect());
      } else if (AbstractDungeon.screen == AbstractDungeon.CurrentScreen.GRID) {
        uiRec.put("grid", grid());
      } else if (AbstractDungeon.screen == AbstractDungeon.CurrentScreen.CARD_REWARD) {
        uiRec.put("card_reward", cardReward());
      } else if (FORMAT >= 2) {
        // The M3 screens (canonical_state.md §6 `ui`, format 2).
        switch (AbstractDungeon.screen) {
          case COMBAT_REWARD:
            uiRec.put("combat_reward", combatReward());
            break;
          case BOSS_REWARD:
            uiRec.put("boss_relic", bossRelic());
            break;
          case MAP:
            uiRec.put("map", map());
            break;
          case SHOP:
            uiRec.put("shop", shop());
            break;
          default:
            break;
        }
      }
    }

    /** {@code ui.combat_reward} (format 2): the reward screen's items (traversal step 9) and flags. */
    Json.Rec combatReward() {
      CombatRewardScreen s = AbstractDungeon.combatRewardScreen;
      Json.Rec m = Json.rec(5);
      m.put("rewards", rewards(s.rewards));
      m.put("has_taken_all", s.hasTakenAll);
      // labelOverride != null: the string is display (the banner); logic reads only whether it
      // is set (reopen, J:screens/CombatRewardScreen.java:252). canonical_state.md §6.
      m.put("label_override", R.get(COMBAT_REWARD_LABEL, s) != null);
      m.put("mug", R.get(COMBAT_REWARD_MUG, s));
      m.put("smoke", R.get(COMBAT_REWARD_SMOKE, s));
      return m;
    }

    /** {@code ui.boss_relic} (format 2). */
    Json.Rec bossRelic() {
      BossRelicSelectScreen s = AbstractDungeon.bossRelicScreen;
      Json.Rec m = Json.rec(3);
      List<Object> ids = Json.arr();
      for (AbstractRelic r : s.relics) {
        ids.add(r.relicId);
      }
      m.put("relics", ids);
      m.put("is_done", R.get(BOSS_RELIC_IS_DONE, s));
      m.put("cancel_hidden", R.get(R.get(BOSS_RELIC_CANCEL, s), "isHidden"));
      return m;
    }

    /** {@code ui.map} (format 2). */
    Json.Rec map() {
      Json.Rec m = Json.rec(2);
      m.put("dismissable", AbstractDungeon.dungeonMapScreen.dismissable);
      m.put("at_boss", AbstractDungeon.dungeonMapScreen.map.atBoss);
      return m;
    }

    /** {@code ui.shop} (format 2): the stock (its cards are traversal step 9) and prices. */
    @SuppressWarnings("unchecked")
    Json.Rec shop() {
      ShopScreen s = AbstractDungeon.shopScreen;
      Json.Rec m = Json.rec(7);
      m.put("colored_cards", cardList(s.coloredCards));
      m.put("colorless_cards", cardList(s.colorlessCards));
      Json.Rec prices = Json.rec(2);
      List<Object> colored = Json.arr();
      for (AbstractCard c : s.coloredCards) {
        colored.add(c.price);
      }
      List<Object> colorless = Json.arr();
      for (AbstractCard c : s.colorlessCards) {
        colorless.add(c.price);
      }
      prices.put("colored", colored);
      prices.put("colorless", colorless);
      m.put("prices", prices);
      List<Object> relics = Json.arr();
      for (StoreRelic sr : (List<StoreRelic>) R.get(SHOP_RELICS, s)) {
        if (sr.relic == null) {
          relics.add(null);
          continue;
        }
        Json.Rec r = Json.rec(3);
        r.put("id", sr.relic.relicId);
        r.put("price", sr.price);
        r.put("is_purchased", sr.isPurchased);
        relics.add(r);
      }
      m.put("relics", relics);
      List<Object> potions = Json.arr();
      for (StorePotion sp : (List<StorePotion>) R.get(SHOP_POTIONS, s)) {
        if (sp.potion == null) {
          potions.add(null);
          continue;
        }
        Json.Rec r = Json.rec(3);
        r.put("id", sp.potion.ID);
        r.put("price", sp.price);
        r.put("is_purchased", sp.isPurchased);
        potions.add(r);
      }
      m.put("potions", potions);
      m.put("purge_available", s.purgeAvailable);
      m.put("actual_purge_cost", ShopScreen.actualPurgeCost);
      return m;
    }

    /**
     * {@code ui.card_reward} (§6): CardRewardScreen's logic fields. The reward group's cards take
     * their ordinals first, then the discovery card (traversal step 9).
     */
    Map<String, Object> cardReward() {
      CardRewardScreen s = AbstractDungeon.cardRewardScreen;
      Map<String, Object> m = Json.obj();
      m.put("reward_group", s.rewardGroup == null ? Json.arr() : cardList(s.rewardGroup));
      m.put("discovery_card", cardOrNull(s.discoveryCard));
      m.put("choose_one", R.get(s, "chooseOne"));
      m.put("codex", R.get(s, "codex"));
      m.put("discovery", R.get(s, "discovery"));
      m.put("draft", R.get(s, "draft"));
      m.put("r_item", s.rItem != null);
      m.put("skip_hidden", R.get(R.get(s, "skipButton"), "isHidden"));
      m.put("skippable", R.get(s, "skippable"));
      return m;
    }

    /** {@code ui.hand_select} (§6): HandCardSelectScreen's logic fields. */
    Json.Rec handSelect() {
      HandCardSelectScreen s = AbstractDungeon.handCardSelectScreen;
      Json.Rec m = Json.rec(16);
      m.put("any_number", R.get(s, "anyNumber"));
      m.put("can_pick_zero", s.canPickZero);
      m.put("confirm_disabled", s.button.isDisabled);
      m.put("for_transform", R.get(s, "forTransform"));
      m.put("for_upgrade", R.get(s, "forUpgrade"));
      m.put("num_cards_to_select", s.numCardsToSelect);
      m.put("selected", pile(s.selectedCards));
      m.put("up_to", s.upTo);
      m.put("were_cards_retrieved", s.wereCardsRetrieved);
      return m;
    }

    /** {@code ui.grid} (§6): GridCardSelectScreen's logic fields. */
    Json.Rec grid() {
      GridCardSelectScreen g = AbstractDungeon.gridSelectScreen;
      Json.Rec m = Json.rec(16);
      m.put("any_number", g.anyNumber);
      m.put("can_cancel", R.get(g, "canCancel"));
      m.put("card_select_amount", R.get(g, "cardSelectAmount"));
      m.put("confirm_disabled", g.confirmButton.isDisabled);
      m.put("confirm_hidden", R.get(g.confirmButton, "isHidden"));
      m.put("confirm_screen_up", g.confirmScreenUp);
      m.put("for_clarity", g.forClarity);
      m.put("for_purge", g.forPurge);
      m.put("for_transform", g.forTransform);
      m.put("for_upgrade", g.forUpgrade);
      m.put("is_just_for_confirming", g.isJustForConfirming);
      m.put("num_cards", R.get(g, "numCards"));
      m.put("selected", cardList(g.selectedCards));
      m.put("target", gridTarget(g.targetGroup));
      if (FORMAT >= 2) {
        // The transform preview's literal countdown (a CURSE preview's redraw draws cardRng;
        // canonical_state.md §6 `grid`, §12 countdowns).
        m.put("ritual_anim_timer", Json.f32((Float) R.get(GRID_RITUAL_ANIM_TIMER, g)));
      }
      return m;
    }

    /** The grid's {@code targetGroup}: the player's pile it is, or its cards for any other group. */
    Object gridTarget(CardGroup t) {
      if (t == null) {
        return null;
      }
      if (t == p.hand) return "hand";
      if (t == p.drawPile) return "draw";
      if (t == p.discardPile) return "discard";
      if (t == p.exhaustPile) return "exhaust";
      if (t == p.limbo) return "limbo";
      return pile(t);
    }

    Json.Rec rng() {
      Json.Rec m = Json.rec(16);
      m.put("monsterRng", stream(AbstractDungeon.monsterRng));
      m.put("mapRng", stream(AbstractDungeon.mapRng));
      m.put("eventRng", stream(AbstractDungeon.eventRng));
      m.put("merchantRng", stream(AbstractDungeon.merchantRng));
      m.put("cardRng", stream(AbstractDungeon.cardRng));
      m.put("treasureRng", stream(AbstractDungeon.treasureRng));
      m.put("relicRng", stream(AbstractDungeon.relicRng));
      m.put("potionRng", stream(AbstractDungeon.potionRng));
      m.put("monsterHpRng", stream(AbstractDungeon.monsterHpRng));
      m.put("aiRng", stream(AbstractDungeon.aiRng));
      m.put("shuffleRng", stream(AbstractDungeon.shuffleRng));
      m.put("cardRandomRng", stream(AbstractDungeon.cardRandomRng));
      m.put("miscRng", stream(AbstractDungeon.miscRng));
      if (FORMAT >= 2) {
        // Format 2 (canonical_state.md §7): the pity counters moved to `run`; NeowEvent.rng is
        // null until Neow's blessing() builds it (Runs.embark resets the static).
        m.put("neowRng", stream(NeowEvent.rng));
      } else {
        m.put("card_blizz_randomizer", AbstractDungeon.cardBlizzRandomizer);
        m.put("blizzard_potion_mod", AbstractRoom.blizzardPotionMod);
      }
      return m;
    }

    static Object stream(Random r) {
      if (r == null) {
        return null;
      }
      return Arrays.asList(r.random.getState(0), r.random.getState(1), (long) r.counter);
    }

    void playerScalars(Json.Rec m) {
      m.put("hp", p.currentHealth);
      m.put("max_hp", p.maxHealth);
      m.put("block", p.currentBlock);
      m.put("gold", p.gold);
      m.put("energy", EnergyPanel.totalCount);
      m.put("energy_recharge", p.energy.energy);
      m.put("energy_master", p.energy.energyMaster);
      m.put("master_hand_size", p.masterHandSize);
      m.put("game_hand_size", p.gameHandSize);
      m.put("potion_slots", p.potionSlots);
      m.put("is_dead", p.isDead);
      m.put("pending_escape", p.isEscaping);
      m.put("end_turn_queued", p.endTurnQueued);
      m.put("is_ending_turn", p.isEndingTurn);
      m.put("is_bloodied", p.isBloodied);
      m.put("last_damage_taken", p.lastDamageTaken);
      m.put("damaged_this_combat", p.damagedThisCombat);
      m.put("cards_played_this_turn", p.cardsPlayedThisTurn);
      m.put("draw_x", room != null && room.smoked ? null : Json.f32(p.drawX));
      m.put("flip_horizontal", p.flipHorizontal);
      List<Object> pots = Json.arr();
      for (AbstractPotion pot : p.potions) {
        if (pot instanceof PotionSlot) {
          pots.add(null);
        } else {
          Json.Rec pm = Json.rec(1);
          pm.put("id", pot.ID);
          pots.add(pm);
        }
      }
      m.put("potions", pots);
      // The sparse keys (canonical_state.md §8): the state an Ironclad never has. Each is written
      // only when its value is not the default (no slot, 0, 0, the Neutral stance), so a state
      // without it has the bytes it always had; Rust's dump has the same four tests.
      if (!p.orbs.isEmpty()) {
        m.put("orbs", orbs(p.orbs));
      }
      if (p.maxOrbs != 0) {
        m.put("max_orbs", p.maxOrbs);
      }
      if (p.masterMaxOrbs != 0) {
        m.put("master_max_orbs", p.masterMaxOrbs);
      }
      if (!(p.stance instanceof NeutralStance)) {
        m.put("stance", stance(p.stance));
      }
    }

    /**
     * The orb record (canonical_state.md §9.4). The id is the class's: {@code new EmptyOrbSlot()}
     * leaves {@code ID} null where {@code new EmptyOrbSlot(x, y)} sets "Empty"
     * (J:orbs/EmptyOrbSlot.java:16-34), and the one reader of an empty slot's ID treats the two
     * alike (J:actions/defect/CompileDriverAction.java:21). An EmptyOrbSlot's {@code f} is
     * {@code {}} without a class entry: it is the family's base class in the engine's core.
     */
    Json.Rec orb(AbstractOrb o) {
      boolean empty = o instanceof EmptyOrbSlot;
      Json.Rec m = Json.rec(6);
      m.put("id", empty ? EmptyOrbSlot.ORB_ID : o.ID);
      m.put("evoke_amount", o.evokeAmount);
      m.put("passive_amount", o.passiveAmount);
      m.put("base_evoke_amount", R.get(ORB_BASE_EVOKE_AMOUNT, o));
      m.put("base_passive_amount", R.get(ORB_BASE_PASSIVE_AMOUNT, o));
      m.put("f", empty ? Json.rec(1) : f(o));
      return m;
    }

    List<Object> orbs(List<AbstractOrb> l) {
      List<Object> out = Json.arr();
      for (AbstractOrb o : l) {
        out.add(orb(o));
      }
      return out;
    }

    /**
     * The stance record (canonical_state.md §9.5): the id and the class's private fields (no
     * stance class has one). A NeutralStance's {@code f} is {@code {}} without a class entry, as
     * an EmptyOrbSlot's.
     */
    Json.Rec stance(AbstractStance st) {
      Json.Rec m = Json.rec(2);
      m.put("id", st.ID);
      m.put("f", st instanceof NeutralStance ? Json.rec(1) : f(st));
      return m;
    }

    /**
     * {@code orbsChanneledThisCombat} / {@code orbsChanneledThisTurn} (canonical_state.md §10): the
     * list as an object from an orb class's id to the list's orbs of that class. Every reader
     * counts the orbs of one class (J:cards/blue/Blizzard.java:43, ThunderStrike.java:39,
     * J:characters/AbstractPlayer.java:2612), so the counts are the state, and the engine keeps
     * no more.
     */
    static Json.Rec orbCounts(List<AbstractOrb> l) {
      TreeMap<String, Integer> counts = new TreeMap<>();
      for (AbstractOrb o : l) {
        counts.merge(o instanceof EmptyOrbSlot ? EmptyOrbSlot.ORB_ID : o.ID, 1, Integer::sum);
      }
      return counts(counts);
    }

    /** A sorted map of counts as a record (its key sequences are few: the ids of one family). */
    private static Json.Rec counts(TreeMap<String, Integer> counts) {
      Json.Rec m = Json.rec(counts.size());
      for (Map.Entry<String, Integer> e : counts.entrySet()) {
        m.put(e.getKey(), e.getValue());
      }
      return m;
    }

    List<Object> powers(List<AbstractPower> l) {
      List<Object> out = Json.arr();
      for (AbstractPower pw : l) {
        out.add(power(pw));
      }
      return out;
    }

    Json.Rec power(AbstractPower pw) {
      Json.Rec m = Json.rec();
      m.put("id", pw instanceof TheBombPower ? "TheBomb" : pw.ID);
      m.put("amount", pw.amount);
      m.put("priority", pw.priority);
      m.put("type", pw.type);
      m.put("is_turn_based", (Boolean) R.get(POWER_IS_TURN_BASED, pw));
      m.put("is_post_action_power", pw.isPostActionPower);
      m.put("can_go_negative", pw.canGoNegative);
      m.put("f", f(pw));
      return m;
    }

    /**
     * The {@code neow_rewards} type (canonical_state.md §13): per NeowReward its type and drawback
     * (enum names), the private {@code activated}, {@code hp_bonus}, {@code cursed} and whether
     * {@code drawbackDef} is set; {@code optionLabel} is text derived from them.
     */
    List<Object> neowRewards(List<NeowReward> l) {
      List<Object> out = Json.arr();
      for (NeowReward r : l) {
        Json.Rec m = Json.rec(6);
        m.put("activated", R.get(r, "activated"));
        m.put("cursed", R.get(r, "cursed"));
        m.put("drawback", r.drawback == null ? null : r.drawback.name());
        m.put("drawback_def", R.get(r, "drawbackDef") != null);
        m.put("hp_bonus", R.get(r, "hp_bonus"));
        m.put("type", r.type == null ? null : r.type.name());
        out.add(m);
      }
      return out;
    }

    List<Object> relics(List<AbstractRelic> l) {
      List<Object> out = Json.arr();
      for (AbstractRelic r : l) {
        Json.Rec m = Json.rec();
        m.put("id", r.relicId);
        m.put("counter", r.counter);
        m.put("grayscale", r.grayscale);
        m.put("used_up", r.usedUp);
        m.put("equip", r.isDone ? "done" : "pending");
        m.put("f", f(r));
        // The sparse key (canonical_state.md §9.3): pulse is logic for Emotion Chip, "HP was lost
        // since the last turn start" (J:relics/EmotionChip.java:22-26, 30-36, 42), and is written
        // for that class alone, when true, so every other relic record keeps its bytes.
        if (EMOTION_CHIP_ID.equals(r.relicId) && Boolean.TRUE.equals(R.get(RELIC_PULSE, r))) {
          m.put("pulse", true);
        }
        out.add(m);
      }
      return out;
    }

    Json.Rec monster(AbstractMonster mo) {
      Json.Rec m = Json.rec(32);
      Object f = f(mo); // the monster's card-valued f fields come before its powers (§5.1 step 7)
      m.put("f", f);
      m.put("powers", powers(mo.powers));
      boolean masked = mo.isDying || mo.isDead;
      m.put("id", mo.id);
      m.put("type", mo.type);
      m.put("hp", mo.currentHealth);
      m.put("max_hp", mo.maxHealth);
      m.put("block", mo.currentBlock);
      m.put("is_dying", mo.isDying);
      m.put("is_dead", mo.isDead);
      m.put("half_dead", mo.halfDead);
      m.put("is_escaping", mo.isEscaping);
      m.put("escaped", mo.escaped);
      m.put("escape_next", mo.escapeNext);
      m.put("cannot_escape", mo.cannotEscape);
      m.put("pending_death", mo.isDying && !mo.isDead);
      m.put("pending_escape", mo.isEscaping && !mo.escaped);
      m.put("last_damage_taken", mo.lastDamageTaken);
      m.put("next_move", (int) mo.nextMove);
      m.put("move", moveInfo((EnemyMoveInfo) R.get(MONSTER_MOVE, mo)));
      List<Object> hist = Json.arr();
      for (Byte bt : mo.moveHistory) {
        hist.add(bt == null ? null : (int) bt);
      }
      m.put("move_history", hist);
      m.put("intent", masked ? null : mo.intent);
      m.put("intent_dmg", masked ? null : R.get(MONSTER_INTENT_DMG, mo));
      m.put("intent_base_dmg", masked ? null : R.get(MONSTER_INTENT_BASE_DMG, mo));
      m.put("intent_multi_amt", masked ? null : R.get(MONSTER_INTENT_MULTI_AMT, mo));
      m.put("is_multi_dmg", masked ? null : R.get(MONSTER_IS_MULTI_DMG, mo));
      List<Object> dmg = Json.arr();
      for (DamageInfo d : mo.damage) {
        dmg.add(damageInfo(d));
      }
      m.put("damage", dmg);
      boolean excludeX =
          mo.isEscaping || mo.escaped || MATHUTILS_ENCOUNTERS.contains(AbstractDungeon.lastCombatMetricKey);
      m.put("draw_x", excludeX ? null : Json.f32(mo.drawX));
      return m;
    }

    Object damageInfo(DamageInfo d) {
      if (d == null) {
        return null;
      }
      Json.Rec m = Json.rec();
      m.put("base", d.base);
      m.put("is_modified", d.isModified);
      m.put("output", d.output);
      m.put("owner", creature(d.owner));
      m.put("type", d.type);
      return m;
    }

    static Object moveInfo(EnemyMoveInfo mi) {
      if (mi == null) {
        return null;
      }
      Json.Rec m = Json.rec();
      m.put("base_damage", mi.baseDamage);
      m.put("intent", mi.intent);
      m.put("is_multi_damage", mi.isMultiDamage);
      m.put("multiplier", mi.multiplier);
      m.put("next_move", (int) mi.nextMove);
      return m;
    }

    void amScalars(GameActionManager am, Json.Rec m) {
      m.put("phase", am.phase);
      m.put("has_control", am.hasControl);
      m.put("turn_has_ended", am.turnHasEnded);
      m.put("using_card", am.usingCard);
      m.put("monster_attacks_queued", am.monsterAttacksQueued);
      m.put("turn", GameActionManager.turn);
      m.put("total_discarded_this_turn", GameActionManager.totalDiscardedThisTurn);
      m.put("damage_received_this_turn", GameActionManager.damageReceivedThisTurn);
      m.put("damage_received_this_combat", GameActionManager.damageReceivedThisCombat);
      m.put("hp_loss_this_combat", GameActionManager.hpLossThisCombat);
      m.put("player_hp_last_turn", GameActionManager.playerHpLastTurn);
      m.put("energy_gained_this_combat", GameActionManager.energyGainedThisCombat);
      m.put("previous", am.previousAction == null ? null : Fields.name(am.previousAction.getClass()));
      List<Object> mq = Json.arr();
      for (MonsterQueueItem i : am.monsterQueue) {
        mq.add(creature(i.monster));
      }
      m.put("monster_queue", mq);
      // The sparse keys (canonical_state.md §10), as the player's: written only when the list or
      // the map is not empty and the counter not 0.
      if (!am.orbsChanneledThisCombat.isEmpty()) {
        m.put("orbs_channeled_this_combat", orbCounts(am.orbsChanneledThisCombat));
      }
      if (!am.orbsChanneledThisTurn.isEmpty()) {
        m.put("orbs_channeled_this_turn", orbCounts(am.orbsChanneledThisTurn));
      }
      if (!am.uniqueStancesThisCombat.isEmpty()) {
        m.put("unique_stances_this_combat", counts(new TreeMap<>(am.uniqueStancesThisCombat)));
      }
      if (am.mantraGained != 0) {
        m.put("mantra_gained", am.mantraGained);
      }
    }

    List<Object> actions(List<AbstractGameAction> l) {
      List<Object> out = Json.arr();
      for (AbstractGameAction a : l) {
        out.add(action(a));
      }
      return out;
    }

    Json.Rec action(AbstractGameAction a) {
      Json.Rec m = Json.rec(16);
      m.put("class", Fields.name(a.getClass()));
      Fields.C c = fields.get(a.getClass());
      if (c != null && c.cosmetic()) {
        return m;
      }
      boolean running = a == auditRunning;
      m.put("is_done", running ? null : a.isDone);
      m.put("amount", a.amount);
      m.put("action_type", a.actionType);
      m.put("damage_type", a.damageType);
      m.put("target", creature(a.target));
      m.put("source", creature(a.source));
      m.put("duration", running ? null : Json.f32(R.getFloat(ACTION_DURATION, a)));
      m.put("start_duration", Json.f32(R.getFloat(ACTION_START_DURATION, a)));
      m.put("f", f(a));
      return m;
    }

    Json.Rec cardQueueItem(CardQueueItem i) {
      Json.Rec m = Json.rec();
      m.put("card", cardOrNull(i.card));
      m.put("monster", creature(i.monster));
      m.put("energy_on_use", i.energyOnUse);
      m.put("ignore_energy_total", i.ignoreEnergyTotal);
      m.put("autoplay", i.autoplayCard);
      m.put("random_target", i.randomTarget);
      m.put("is_end_turn_autoplay", i.isEndTurnAutoPlay);
      return m;
    }

    Json.Rec effects() {
      Json.Rec m = Json.rec(4);
      m.put("top_level", effectList(AbstractDungeon.topLevelEffects));
      m.put("top_level_queue", effectList(AbstractDungeon.topLevelEffectsQueue));
      m.put("list", effectList(AbstractDungeon.effectList));
      m.put("queue", effectList(AbstractDungeon.effectsQueue));
      return m;
    }

    List<Object> effectList(List<AbstractGameEffect> l) {
      List<Object> out = Json.arr();
      for (AbstractGameEffect e : l) {
        String timing = Fields.info(e.getClass()).timing; // LOGIC_EFFECTS of the simple name
        if (timing == null) {
          continue; // cosmetic
        }
        Fields.C c = fields.get(e.getClass());
        if (c != null) {
          timing = c.timing();
        }
        if ("CTOR".equals(timing)) {
          continue;
        }
        if (e.isDone) {
          // Not state (canonical_state.md §11): an effect created done (an Omamori-negated
          // obtain, J:vfx/cardManip/ShowCardAndObtainEffect.java:24-29) has no logic left and
          // leaves at its list's next visit (J:dungeons/AbstractDungeon.java:2241-2279), which
          // frames the pass model does not count can reach first (the boss chest's
          // rewardPopOutTimer, J:rooms/AbstractRoom.java:382-399). Its card is not reached either.
          continue;
        }
        Json.Rec m = Json.rec(2);
        m.put("class", Fields.name(e.getClass()));
        m.put("f", f(e));
        out.add(m);
      }
      return out;
    }

    // ---------------------------------------------------------------- per-class fields

    /** The object's {@code f} (§13), or null with an {@code unported:<class>} warning. */
    Object f(Object o) {
      Fields.C c = fields.get(o.getClass());
      if (c == null) {
        warnings.add("unported:" + Fields.name(o.getClass()));
        return null;
      }
      List<Fields.F> fs = c.fields();
      Json.Rec m = Json.rec(fs.size());
      for (int i = 0; i < fs.size(); i++) {
        Fields.F fd = fs.get(i);
        if ("uuid".equals(fd.type())) {
          // The uuid classes are numbered over the whole card table (§5.2), which is complete
          // only after the traversal: cardRecords() puts the value (§13).
          pendingUuids.add(new PendingUuid(m, fd.name(), (UUID) R.get(fd.field(), o)));
          continue;
        }
        m.put(fd.name(), value(o, fd));
      }
      return m;
    }

    Object value(Object o, Fields.F fd) {
      Field f = fd.field();
      try {
        switch (fd.type()) {
          case "bool":
            return f.getBoolean(o);
          case "int":
            if (f.getType() == char.class) {
              return (int) f.getChar(o);
            }
            return f.getInt(o);
          case "long":
            return f.getLong(o);
          case "float":
            return Json.f32(f.getFloat(o));
          case "double":
            return Json.f64(f.getDouble(o));
          default:
            break;
        }
        Object v = f.get(o);
        if (v == null) {
          return null;
        }
        switch (fd.type()) {
          case "string":
            return v;
          case "enum":
            return ((Enum<?>) v).name();
          case "creature":
            return creature((AbstractCreature) v);
          case "card":
            return card((AbstractCard) v);
          case "cards":
            {
              List<?> l = v instanceof CardGroup ? ((CardGroup) v).group : (List<?>) v;
              List<Object> out = Json.arr();
              for (Object x : l) {
                out.add(x == null ? null : card((AbstractCard) x));
              }
              return out;
            }
          case "int_list":
            {
              List<Object> out = Json.arr();
              if (v instanceof int[]) {
                for (int x : (int[]) v) out.add(x);
              } else if (v instanceof byte[]) {
                for (byte x : (byte[]) v) out.add((int) x);
              } else {
                for (Object x : (List<?>) v) out.add(x == null ? null : ((Number) x).intValue());
              }
              return out;
            }
          case "damage_info":
            return damageInfo((DamageInfo) v);
          case "move_info":
            return moveInfo((EnemyMoveInfo) v);
          case "power":
            return power((AbstractPower) v);
          case "action":
            return action((AbstractGameAction) v);
          // Format 2 (canonical_state.md §13).
          case "string_list":
            return new ArrayList<Object>((List<?>) v);
          case "relic":
            return relics(Collections.singletonList((AbstractRelic) v)).get(0);
          case "relics":
            return relics((List<AbstractRelic>) v);
          case "uuid":
            throw CanonError.internal("a uuid field is put by cardRecords(), not value()");
          case "potion":
            {
              Json.Rec pm = Json.rec(1);
              pm.put("id", ((AbstractPotion) v).ID);
              return pm;
            }
          case "neow_rewards":
            return neowRewards((List<NeowReward>) v);
          case "creatures":
            {
              List<Object> out = Json.arr();
              for (AbstractCreature x : (AbstractCreature[]) v) out.add(creature(x));
              return out;
            }
          // M5 (canonical_state.md §13): a Map<Integer, AbstractCreature> as [key, creature]
          // pairs in ascending key order (TheCollector.enemySlots).
          case "creature_map":
            {
              List<Object> out = Json.arr();
              for (Map.Entry<Integer, AbstractCreature> e :
                  new TreeMap<>((Map<Integer, AbstractCreature>) v).entrySet()) {
                List<Object> pair = Json.arr();
                pair.add(e.getKey());
                pair.add(creature(e.getValue()));
                out.add(pair);
              }
              return out;
            }
          // The multi-character port (canonical_state.md §13): an orb, a list of orbs, a stance.
          case "orb":
            return orb((AbstractOrb) v);
          case "orbs":
            return orbs((List<AbstractOrb>) v);
          case "stance":
            return stance((AbstractStance) v);
          default:
            throw CanonError.internal("unknown canonical type " + fd.type());
        }
      } catch (IllegalAccessException e) {
        throw CanonError.internal("cannot read " + fd.name() + ": " + e);
      }
    }
  }
}
