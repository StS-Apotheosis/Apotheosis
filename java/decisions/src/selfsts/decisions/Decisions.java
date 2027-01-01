package selfsts.decisions;

import com.megacrit.cardcrawl.actions.GameActionManager;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.cards.CardQueueItem;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.events.AbstractImageEvent;
import com.megacrit.cardcrawl.events.GenericEventDialog;
import com.megacrit.cardcrawl.events.RoomEventDialog;
import com.megacrit.cardcrawl.helpers.Hitbox;
import com.megacrit.cardcrawl.helpers.input.InputActionSet;
import com.megacrit.cardcrawl.map.DungeonMap;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.potions.AbstractPotion;
import com.megacrit.cardcrawl.potions.PotionSlot;
import com.megacrit.cardcrawl.relics.AbstractRelic;
import com.megacrit.cardcrawl.rewards.RewardItem;
import com.megacrit.cardcrawl.rewards.chests.AbstractChest;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.MonsterRoomBoss;
import com.megacrit.cardcrawl.rooms.RestRoom;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoomBoss;
import com.megacrit.cardcrawl.screens.CardRewardScreen;
import com.megacrit.cardcrawl.screens.DungeonMapScreen;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.screens.select.HandCardSelectScreen;
import com.megacrit.cardcrawl.shop.ShopScreen;
import com.megacrit.cardcrawl.shop.StorePotion;
import com.megacrit.cardcrawl.shop.StoreRelic;
import com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton;
import com.megacrit.cardcrawl.ui.campfire.AbstractCampfireOption;
import com.megacrit.cardcrawl.ui.panels.PotionPopUp;
import com.megacrit.cardcrawl.vfx.AbstractGameEffect;
import com.megacrit.cardcrawl.vfx.MapCircleEffect;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;
import java.util.function.BooleanSupplier;
import selfsts.canon.R;

/**
 * Decision detection (D; Q is {@link Quiet#blocker}), legal inputs and their injection through the
 * game's own UI paths (docs/contracts/protocol.md §6-§7, docs/DESIGN.md §4.11 and §9.1 "Legal",
 * "Inject"). Grown from T4's {@code experiments/2026-09-27-java-spikes/src/Drv.java}.
 *
 * <p><b>Shared</b> (2026-12-30): the oracle compiles this tree with itself, so every lockstep
 * campaign runs it against the real jar, and the bridge's mod is to ship it. So it is Java 8 source
 * (the game's JRE; {@code java/oracle/build.sh} checks it), names no {@code sts.oracle} class, and
 * touches the mouse and the keys only through its {@link Hands}. It pumps no frame: the caller runs
 * an input's steps, a frame after each ({@link Step}), and then its check. Its own errors are
 * {@code IllegalStateException}s, as {@code selfsts.canon.R}'s.
 *
 * <p><b>Combat</b> (protocol.md §7.2) is normative: {@code play h t<k>|tn}, {@code potion s t<k>|tn},
 * {@code discard_potion s}, {@code end}, and at the in-combat select screens {@code pick hand|grid|
 * choice i}, {@code confirm}, {@code skip}, {@code discard_potion s}.
 *
 * <p><b>Out of combat</b> the inputs are provisional until protocol v2 (§7.3):
 * <ul>
 *   <li>NEOW, EVENT: {@code opt i}, the i-th dialog button (enabled ones only); Wheel of Change:
 *       {@code opt 0} spins. MATCH_GAME: {@code opt i} flips face-down card i of the board;
 *   <li>MAP: {@code opt i}, the i-th selectable node in the order of {@code AbstractDungeon.map}
 *       (rows bottom-up, then x); the boss node is {@code opt 0}. A room whose only way on is the
 *       Proceed button (an event or treasure room that is done) is MAP with {@code confirm};
 *   <li>COMBAT_REWARD: {@code opt i} claims reward item i; {@code confirm} presses Proceed (through
 *       Calling Bell's skip tip); {@code skip} presses the overlay cancel button (labelled screens);
 *       when neither Proceed nor the cancel button shows, {@code confirm} is the top panel's map
 *       button and {@code skip} its deck button, the deck view then closed with its Return;
 *   <li>CARD_REWARD: {@code pick choice i}, {@code skip}, and {@code opt 0} for Singing Bowl;
 *   <li>GRID_SELECT: {@code pick grid i}, {@code confirm}, {@code skip} (cancel);
 *       HAND_SELECT: {@code pick hand i}, {@code confirm};
 *   <li>BOSS_RELIC: {@code opt i} takes relic i, {@code skip};
 *   <li>SHOP: in the shop room before the merchant opens, {@code opt 0} opens it and
 *       {@code confirm} is Proceed; on the shop screen {@code opt i} buys item i of the list
 *       colored cards, colorless cards, relics, potions, then the purge (i counts every slot, sold
 *       out or not; Prismatic Shard's slot is never offered, {@link #NEVER_BOUGHT}), and
 *       {@code skip} leaves;
 *   <li>CAMPFIRE: {@code opt i}, the i-th usable button; CHEST: {@code opt 0} opens it;
 *   <li>everywhere but COMBAT_TURN: {@code potion s tn} for a usable untargeted potion (not during
 *       an in-combat select) and {@code discard_potion s}.
 * </ul>
 */
public final class Decisions {
  private final Hands hands;
  /**
   * For the live game, played at full speed: what only draws is not waited for (the oracle never asks it). A player has to:
   * the shop's rug slides in for 1.5 s, a finished room's Proceed pops out after 1 s, an event's text box opens for half a
   * second. CommunicationMod waits for none of them (it shows the Proceed itself as it clicks it), and the decision behind
   * each stands all the while. With it goes {@link Quiet#live}.
   */
  private final boolean live;

  /** {@code hands}: what the inputs' steps move the mouse and press the keys with. */
  public Decisions(Hands hands) {
    this(hands, false);
  }

  public Decisions(Hands hands, boolean live) {
    this.hands = hands;
    this.live = live;
  }

  /**
   * One step of an input: an optional wait (the caller lets frames pass until it holds), then an
   * action, after which the caller lets one frame pass.
   */
  public static final class Step {
    private final String label;
    private final BooleanSupplier waitUntil;
    private final Runnable run;

    Step(String label, BooleanSupplier waitUntil, Runnable run) {
      this.label = label;
      this.waitUntil = waitUntil;
      this.run = run;
    }

    public String label() {
      return label;
    }

    /** Null: no wait. Asked once a frame: a wait may move the view (a scroll) and count its frames. */
    public BooleanSupplier waitUntil() {
      return waitUntil;
    }

    public Runnable run() {
      return run;
    }
  }

  /** One legal input: its steps, then a post-check that the game consumed it. */
  public static final class Act {
    public final List<Step> steps = new ArrayList<>();
    /** Null: nothing to check. */
    public BooleanSupplier verify;
    public String verifyWhat;
    /**
     * Null, or whether the game has taken the click by now: a player at full speed waits for that before the next move (some
     * buttons look at it an update later, an event's only once its text box has opened). The oracle has no use for it: its
     * next settle waits long enough.
     */
    public BooleanSupplier taken;
    /** Null, or how to take back what the steps left set where the game did not take it: nothing may happen later by it. */
    public Runnable undo;

    public Act then(Runnable r) {
      steps.add(new Step("", null, r));
      return this;
    }

    public Act waitThen(String label, BooleanSupplier w, Runnable r) {
      steps.add(new Step(label, w, r));
      return this;
    }

    /** {@link #taken} and {@link #undo} of a click set on a hitbox. */
    Act onHitbox(java.util.function.Supplier<Hitbox> hb) {
      taken = () -> !hb.get().clicked;
      undo = () -> hb.get().clicked = false;
      return this;
    }

    Act undo(Runnable r) {
      undo = r;
      return this;
    }

    public Act verify(String what, BooleanSupplier ok) {
      verify = ok;
      verifyWhat = what;
      return this;
    }
  }

  /** A decision: the kind and the legal inputs, sorted by byte order (TreeMap of ASCII keys). */
  public static final class Decision {
    public final String kind;
    public final String outcome;
    public final TreeMap<String, Act> legal = new TreeMap<>();

    Decision(String kind) {
      this(kind, null);
    }

    Decision(String kind, String outcome) {
      this.kind = kind;
      this.outcome = outcome;
    }

    public void add(String input, Act a) {
      if (legal.put(input, a) != null) {
        throw new IllegalStateException("duplicate legal input " + input);
      }
    }
  }

  public static Decision terminal(String outcome) {
    return new Decision("TERMINAL", outcome);
  }

  // ------------------------------------------------------------------ detection

  /** D (with the cosmetic readiness of the next click), assuming Q holds; null if not a decision. */
  public Decision detect() {
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    boolean combat = r.phase == AbstractRoom.RoomPhase.COMBAT;
    Decision d = null;
    if (AbstractDungeon.isScreenUp) {
      switch (AbstractDungeon.screen) {
        case HAND_SELECT:
          d = handSelect();
          break;
        case GRID:
          d = grid();
          break;
        case CARD_REWARD:
          d = cardReward(combat);
          break;
        case COMBAT_REWARD:
          d = combatReward();
          break;
        case MAP:
          d = map();
          break;
        case BOSS_REWARD:
          d = bossReward();
          break;
        case SHOP:
          d = shop();
          break;
        default:
          d = null;
      }
    } else if (AbstractDungeon.screen == AbstractDungeon.CurrentScreen.NONE) {
      if (combat) {
        return combatTurn();
      }
      if (r.event != null && (r.phase == AbstractRoom.RoomPhase.EVENT || r.event.hasFocus)) {
        d = specialEvent(r.event);
        if (d == null) {
          d = event();
        }
      }
      if (d == null) {
        if (r instanceof RestRoom && r.phase == AbstractRoom.RoomPhase.INCOMPLETE) {
          d = campfire();
        } else if (r instanceof TreasureRoom && closed(((TreasureRoom) r).chest)) {
          d = chest(((TreasureRoom) r).chest);
        } else if (r instanceof TreasureRoomBoss && closed(((TreasureRoomBoss) r).chest)) {
          d = chest(((TreasureRoomBoss) r).chest);
        } else if (r instanceof ShopRoom) {
          d = shopRoom();
        } else if (r.phase == AbstractRoom.RoomPhase.COMPLETE && leaving()) {
          d = new Decision("MAP");
          d.add("confirm", proceed());
        }
      }
    }
    if (d != null) {
      addPotionVerbs(d, combat);
    }
    return d;
  }

  private static boolean closed(AbstractChest c) {
    return c != null && !c.isOpen;
  }

  /**
   * USE_POTION and DISCARD_POTION at every decision but COMBAT_TURN (which enumerates its own,
   * with targets): the top panel's PotionPopUp is updated on every dungeon frame
   * (J:dungeons/AbstractDungeon.java:2145; J:ui/panels/TopPanel.java:233-241). No potion use during
   * an in-combat select (DESIGN §7.2).
   */
  private static void addPotionVerbs(Decision d, boolean combat) {
    AbstractPlayer p = AbstractDungeon.player;
    for (int s = 0; s < p.potions.size(); s++) {
      AbstractPotion pot = p.potions.get(s);
      if (pot instanceof PotionSlot) {
        continue;
      }
      if (!combat && !pot.targetRequired && pot.canUse()) {
        d.add("potion " + s + " tn", potionUntargeted(s, pot));
      }
      if (pot.canDiscard()) {
        d.add("discard_potion " + s, potionDiscard(s, pot));
      }
    }
  }

  // ------------------------------------------------------------------ combat turn

  private static boolean cardTargetable(AbstractMonster m) {
    return !m.isDying && !m.isEscaping && m.currentHealth > 0; // J:characters/AbstractPlayer.java:847, 996
  }

  private static boolean potionTargetable(AbstractMonster m) {
    return !m.isDying && !m.escaped; // J:ui/panels/PotionPopUp.java:216
  }

  /** D (combat turn), DESIGN §4.11, and the legal inputs of protocol.md §7.2. */
  private Decision combatTurn() {
    GameActionManager am = AbstractDungeon.actionManager;
    AbstractPlayer p = AbstractDungeon.player;
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    if (am.phase != GameActionManager.Phase.WAITING_ON_USER
        || am.currentAction != null
        || !am.actions.isEmpty()
        || !am.preTurnActions.isEmpty()
        || !am.cardQueue.isEmpty()
        || !am.monsterQueue.isEmpty()) {
      return null;
    }
    if (am.turnHasEnded
        || p.endTurnQueued
        || p.isEndingTurn
        || !AbstractDungeon.overlayMenu.endTurnButton.enabled
        || r.isBattleOver
        || p.isDead
        || (live && r.monsters.areMonstersBasicallyDead())) { // (the fight's last monster dying: nothing is asked any more)
      return null;
    }
    Decision d = new Decision("COMBAT_TURN");
    List<AbstractMonster> mons = r.monsters.monsters;
    for (int h = 0; h < p.hand.group.size(); h++) {
      AbstractCard c = p.hand.group.get(h);
      boolean targeted = c.target == AbstractCard.CardTarget.ENEMY || c.target == AbstractCard.CardTarget.SELF_AND_ENEMY;
      if (targeted) {
        for (int k = 0; k < mons.size(); k++) {
          AbstractMonster m = mons.get(k);
          if (cardTargetable(m) && c.canUse(p, m)) {
            d.add("play " + h + " t" + k, play(c, m));
          }
        }
      } else if (c.canUse(p, null)) {
        d.add("play " + h + " tn", play(c, null));
      }
    }
    for (int s = 0; s < p.potions.size(); s++) {
      AbstractPotion pot = p.potions.get(s);
      if (pot instanceof PotionSlot) {
        continue;
      }
      if (pot.canUse()) {
        if (pot.targetRequired) {
          for (int k = 0; k < mons.size(); k++) {
            AbstractMonster m = mons.get(k);
            if (potionTargetable(m)) {
              d.add("potion " + s + " t" + k, potionTargeted(s, pot, m));
            }
          }
        } else {
          d.add("potion " + s + " tn", potionUntargeted(s, pot));
        }
      }
      if (pot.canDiscard()) {
        d.add("discard_potion " + s, potionDiscard(s, pot));
      }
    }
    d.add("end", new Act().then(() -> AbstractDungeon.overlayMenu.endTurnButton.disable(true))
        .verify("end turn queued", () -> AbstractDungeon.player.endTurnQueued || AbstractDungeon.player.isEndingTurn
            || AbstractDungeon.actionManager.turnHasEnded || AbstractDungeon.getCurrRoom().isBattleOver));
    return d;
  }

  /**
   * {@code AbstractPlayer.playCard}'s queue item (J:characters/AbstractPlayer.java:1466-1486): at a
   * targeted card ({@code m} non-null: ENEMY or SELF_AND_ENEMY) a Surrounded player first turns to
   * face the monster (:1474-1476; Act 4's Shield and Spear). Rust's {@code input::apply_input}.
   */
  private static Act play(AbstractCard c, AbstractMonster m) {
    CardQueueItem[] item = new CardQueueItem[1];
    Act a = new Act().then(() -> {
      AbstractPlayer p = AbstractDungeon.player;
      if (m != null && p.hasPower("Surrounded")) {
        p.flipHorizontal = m.drawX < p.drawX;
      }
      item[0] = new CardQueueItem(c, m);
      AbstractDungeon.actionManager.cardQueue.add(item[0]);
    });
    // At a COMBAT_TURN decision the manager is idle, so the next frame's getNextAction takes it.
    a.verify("card queue item fetched", () -> !AbstractDungeon.actionManager.cardQueue.contains(item[0]));
    a.undo(() -> AbstractDungeon.actionManager.cardQueue.remove(item[0]));
    return a;
  }

  /**
   * PotionPopUp's targeted path (J:ui/panels/PotionPopUp.java:201-260), hovering one frame early.
   * The click uses the first hovered, non-dying monster in list order (:213-220), so overlapping
   * hitboxes could pick another one: the monster it used is read back from {@code hoveredMonster},
   * which stays set once the use ends target mode (:231, 241; {@code update()} :97-100).
   */
  private Act potionTargeted(int slot, AbstractPotion pot, AbstractMonster m) {
    AbstractMonster[] used = new AbstractMonster[1];
    return new Act()
        .waitThen(SCREEN_FADE, () -> pressReaches() && !(live && covered(m)), () -> { // the press: one frame later
          PotionPopUp ui = AbstractDungeon.topPanel.potionUi;
          ui.open(slot, pot);
          ((Hitbox) R.get(ui, "hbTop")).clicked = true;
          hands.moveTo(m.hb.cX, m.hb.cY); // monster hitboxes update after the top panel
        })
        .then(() -> {
          hands.moveTo(m.hb.cX, m.hb.cY);
          hands.press();
        })
        .then(() -> {
          hands.release();
          used[0] = (AbstractMonster) R.get(AbstractDungeon.topPanel.potionUi, "hoveredMonster");
        })
        .verify(
            "potion target click on the intended monster",
            () -> AbstractDungeon.player.potions.get(slot) != pot && used[0] == m)
        .undo(Decisions::closePotionUi);
  }

  /** PotionPopUp's untargeted use (J:ui/panels/PotionPopUp.java:259-279): open, click "use". */
  private static Act potionUntargeted(int slot, AbstractPotion pot) {
    return new Act().then(() -> {
      PotionPopUp ui = AbstractDungeon.topPanel.potionUi;
      ui.open(slot, pot);
      ((Hitbox) R.get(ui, "hbTop")).clicked = true;
    }).verify("potion use click", () -> AbstractDungeon.player.potions.get(slot) != pot).undo(Decisions::closePotionUi);
  }

  /** PotionPopUp's discard (J:ui/panels/PotionPopUp.java:290-298): open, click "discard". */
  private static Act potionDiscard(int slot, AbstractPotion pot) {
    return new Act().then(() -> {
      PotionPopUp ui = AbstractDungeon.topPanel.potionUi;
      ui.open(slot, pot);
      ((Hitbox) R.get(ui, "hbBot")).clicked = true;
    }).verify("potion discard click", () -> AbstractDungeon.player.potions.get(slot) != pot).undo(Decisions::closePotionUi);
  }

  /** A potion's menu that took no click: closed, out of target mode, its two buttons at rest. */
  private static void closePotionUi() {
    PotionPopUp ui = AbstractDungeon.topPanel.potionUi;
    ((Hitbox) R.get(ui, "hbTop")).clicked = false;
    ((Hitbox) R.get(ui, "hbBot")).clicked = false;
    if (ui.targetMode) {
      ui.targetMode = false;
      com.megacrit.cardcrawl.core.GameCursor.hidden = false;
    }
    ui.close();
  }

  /**
   * Live: a monster on the run stands over the target: the potion's click would take it, the first under the mouse in the
   * list's order that is not dying (J:ui/panels/PotionPopUp.java:213-220); it is gone in a second. The click comes two updates
   * later: with what it runs by then.
   */
  private static boolean covered(AbstractMonster m) {
    for (AbstractMonster o : AbstractDungeon.getMonsters().monsters) {
      if (o != m && o.isEscaping && !o.isDying && !o.escaped && o.hb != null
          && m.hb.cX > o.hb.x - 30.0F * Settings.scale && m.hb.cX < o.hb.x + o.hb.width + 30.0F * Settings.scale && m.hb.cY > o.hb.y && m.hb.cY < o.hb.y + o.hb.height) {
        return true;
      }
    }
    return false;
  }

  // ------------------------------------------------------------------ select screens

  private Decision handSelect() {
    HandCardSelectScreen s = AbstractDungeon.handCardSelectScreen;
    AbstractPlayer p = AbstractDungeon.player;
    Decision d = new Decision("HAND_SELECT");
    if (s.numCardsToSelect > s.selectedCards.size()) {
      for (int i = 0; i < p.hand.group.size() && i < 10; i++) {
        int key = InputActionSet.selectCardActions[i].getKey();
        // Hotkey path: hotkeyCheck -> selectHoveredCard (J:screens/select/HandCardSelectScreen.java:387-428).
        AbstractCard c = p.hand.group.get(i);
        d.add("pick hand " + i, new Act().then(() -> hands.key(key))
            .verify("hand pick", () -> !AbstractDungeon.player.hand.group.contains(c)));
      }
    }
    boolean hidden = (Boolean) R.get(s.button, "isHidden");
    if (!s.button.isDisabled && !hidden) {
      d.add("confirm", click(() -> s.button.hb));
    }
    return d.legal.isEmpty() ? null : d;
  }

  private Decision grid() {
    GridCardSelectScreen g = AbstractDungeon.gridSelectScreen;
    Decision d = new Decision("GRID_SELECT");
    boolean cancelVisible = !AbstractDungeon.overlayMenu.cancelButton.isHidden;
    boolean confirmHidden = (Boolean) R.get(g.confirmButton, "isHidden");
    if (g.confirmScreenUp || g.isJustForConfirming) {
      if (!confirmHidden && !g.confirmButton.isDisabled) {
        d.add("confirm", click(() -> g.confirmButton.hb));
      }
    } else {
      for (int i = 0; i < g.targetGroup.group.size(); i++) {
        AbstractCard c = g.targetGroup.group.get(i);
        if (g.selectedCards.contains(c)) {
          continue;
        }
        d.add("pick grid " + i, new Act().waitThen("grid card on screen and clickable", () -> gridCardReady(g, c), () -> clickCard(c))
            .verify("grid card click", () -> !c.hb.clicked).onHitbox(() -> c.hb));
      }
      if ((g.anyNumber || g.forClarity) && !confirmHidden && !g.confirmButton.isDisabled) {
        d.add("confirm", click(() -> g.confirmButton.hb));
      }
    }
    if (cancelVisible) {
      d.add("skip", back());
    }
    return d.legal.isEmpty() ? null : d;
  }

  /**
   * Scrolls the grid (view-only) so the card's row is on screen, then waits for all cards to settle
   * and for the card's hitbox to take the click ({@link #cardClickLands}); each frame that last wait
   * pumps is counted as {@code readiness.grid_click_frames} (protocol.md §5).
   */
  private boolean gridCardReady(GridCardSelectScreen g, AbstractCard c) {
    if (live) { // (no scroll: a click lands on a row outside the window too, `Hands.moveTo`)
      layoutGrid(g);
      return cardClickLands(c);
    }
    boolean onScreen = c.target_y > 150.0F * Settings.scale && c.target_y < Settings.HEIGHT - 150.0F * Settings.scale;
    if (!onScreen) {
      float diff = (Float) R.get(g, "currentDiffY");
      R.set(g, "currentDiffY", diff + (Settings.HEIGHT / 2.0F - c.target_y));
      return false;
    }
    if (!(c.current_x == c.target_x && c.current_y == c.target_y && allSettled(g.targetGroup.group))) {
      return false;
    }
    if (!cardClickLands(c)) {
      hands.waited("readiness.grid_click_frames"); // one frame passes now
      return false;
    }
    return true;
  }

  /**
   * Whether {@link #clickCard}'s click, made now, is taken on the next frame: the hover test of that
   * frame, computed ahead. The grid's update moves a settled card's hitbox to the card with the
   * hitbox's size from the card's previous update, then resizes it to the card's drawScale as it
   * stands, before the scale moves on (J:cards/AbstractCard.java:985-986, J:helpers/Hitbox.java:86-91,
   * 110-113), and only then tests the mouse against it (J:cards/AbstractCard.java:2574-2576,
   * J:helpers/Hitbox.java:46-62); the screen takes the click only through its {@code hoveredCard}
   * (J:screens/select/GridCardSelectScreen.java:150-156, 440-476). A card whose drawScale was moved
   * while the grid showed it (a draw-pile copy whose ShowCardAndAddToDrawPileEffect completed
   * meanwhile: {@code shrink()}, then the soul's {@code card.update()} toward 0.12 before its arrival
   * sets the target back to 0.75, J:vfx/cardManip/ShowCardAndAddToDrawPileEffect.java:115-122,
   * J:cards/Soul.java:183-219; under O2 all in one frame, the oracle's {@code Hooks.soulSetUp}) can sit at the
   * decision with a scale of 0.2775 and a hitbox sized for 0.75: the moved, shrunk hitbox then lies
   * to the left of and below the card's centre and the click is lost. Waiting the frames until it
   * lands is what a player does who clicks once the card has grown back; nothing else updates a
   * grid card at a decision (Q: no soul active, {@code room.updateObjects()} first,
   * J:dungeons/AbstractDungeon.java:2148, J:rooms/AbstractRoom.java:177; effects after the screen),
   * so wherever a click landed at once before, this holds at once and no frame is added. The card
   * reward screen's {@code pick choice i} uses the same test ({@link #rewardClickReady}). The
   * callers count the frames waited, {@code readiness.grid_click_frames} and
   * {@code readiness.choice_click_frames} in {@code opts.interventions} (protocol.md §5; not an
   * intervention: always on).
   */
  private static boolean cardClickLands(AbstractCard c) {
    int mx = (int) c.target_x; // Hands.moveTo, then InputHelper.mX and mY (J:helpers/input/InputHelper.java:52-59)
    int my = (int) c.target_y;
    float x = c.current_x - c.hb.width / 2.0F;
    float y = c.current_y - c.hb.height / 2.0F;
    float w = R.getFloatStatic(AbstractCard.class, "HB_W") * c.drawScale;
    float h = R.getFloatStatic(AbstractCard.class, "HB_H") * c.drawScale;
    return mx > x && mx < x + w && my > y && my < y + h;
  }

  /**
   * Live: the grid's cards where they fly in to, as its next update computes it
   * (J:screens/select/GridCardSelectScreen.java, updateCardPositionsAndHoverLogic), and there at once. View-only.
   */
  private static void layoutGrid(GridCardSelectScreen g) {
    float x = R.getFloatStatic(GridCardSelectScreen.class, "drawStartX");
    float y = R.getFloatStatic(GridCardSelectScreen.class, "drawStartY") + (Float) R.get(g, "currentDiffY");
    List<AbstractCard> cards = g.targetGroup.group;
    for (int i = 0; i < cards.size(); i++) {
      cards.get(i).target_x = x + i % 5 * R.getFloatStatic(GridCardSelectScreen.class, "padX");
      cards.get(i).target_y = y - i / 5 * R.getFloatStatic(GridCardSelectScreen.class, "padY");
    }
    arrive(cards);
  }

  /** Live: cards on their way to their places on a screen are there (they fly for half a second; the click is on the place). */
  private static void arrive(List<AbstractCard> cards) {
    for (AbstractCard c : cards) {
      c.current_x = c.target_x;
      c.current_y = c.target_y;
    }
  }

  /** Hovers a card's hitbox for one frame with its clicked flag set (release-click semantics). */
  private void clickCard(AbstractCard c) {
    hands.moveTo(c.target_x, c.target_y);
    c.hb.clicked = true;
  }

  private Decision cardReward(boolean combat) {
    CardRewardScreen s = AbstractDungeon.cardRewardScreen;
    Decision d = new Decision(combat ? "CARD_CHOICE" : "CARD_REWARD");
    for (int i = 0; i < s.rewardGroup.size(); i++) {
      AbstractCard c = s.rewardGroup.get(i);
      d.add("pick choice " + i, new Act().waitThen("reward card settled and clickable",
          () -> {
            layoutCardReward(s);
            if (live) {
              arrive(s.rewardGroup);
            }
            return allSettled(s.rewardGroup) && rewardClickReady(c);
          },
          () -> clickCard(c)).verify("reward card click", () -> !c.hb.clicked).onHitbox(() -> c.hb));
    }
    Object skip = R.get(s, "skipButton");
    if (!(Boolean) R.get(skip, "isHidden")) {
      d.add("skip", click(() -> (Hitbox) R.get(skip, "hb")));
    }
    Object bowl = R.get(s, "bowlButton");
    if (!combat && !(Boolean) R.get(bowl, "isHidden")) {
      d.add("opt 0", click(() -> (Hitbox) R.get(bowl, "hb")));
    }
    return d;
  }

  /**
   * Whether a reward card's hitbox takes the click ({@link #cardClickLands}): the screen's
   * {@code cardSelectUpdate} updates each card, then hover-tests it, in the grid's order, and takes
   * the click only through the card it found hovered (J:screens/CardRewardScreen.java:205-235);
   * nothing updates a reward card before it on a frame (:88-127). No case is known (the screen opens
   * its cards at 0.75, they are fresh copies no effect holds), so the wait is a guard that never
   * pumps a frame where the click lands at once; each frame waited is counted as
   * {@code readiness.choice_click_frames} (protocol.md §5).
   */
  private boolean rewardClickReady(AbstractCard c) {
    if (cardClickLands(c)) {
      return true;
    }
    hands.waited("readiness.choice_click_frames"); // one frame passes now
    return false;
  }

  /**
   * The card reward screen assigns its cards' target positions only in render()
   * (J:screens/CardRewardScreen.java:430-457), which never runs headless (DESIGN V32): this applies
   * the same layout before a click. View-only: positions feed only the hover test.
   */
  private static void layoutCardReward(CardRewardScreen s) {
    float padX = R.getFloatStatic(CardRewardScreen.class, "PAD_X");
    float cardTargetY = R.getFloatStatic(CardRewardScreen.class, "CARD_TARGET_Y");
    List<AbstractCard> g = s.rewardGroup;
    if (g.size() > 5) {
      int maxStart = g.size() - 4;
      float lo = (Float) R.get(s, "scrollLowerBound");
      float hi = (Float) R.get(s, "scrollUpperBound");
      float x = (Float) R.get(s, "scrollX");
      int start = Math.max(Math.min(
          (int) ((maxStart + 1) * com.megacrit.cardcrawl.helpers.MathHelper.percentFromValueBetween(lo, hi, x)), maxStart), 0);
      for (AbstractCard c : g) {
        int i = g.indexOf(c);
        if (i >= start && i < start + 4) {
          c.target_x = Settings.WIDTH / 2.0F + (i - start - 1.5F) * (AbstractCard.IMG_WIDTH + padX);
        } else if (i < start) {
          c.target_x = -Settings.WIDTH * 0.25F;
        } else {
          c.target_x = Settings.WIDTH * 1.25F;
        }
        c.target_y = Settings.HEIGHT / 2.0F;
      }
    } else {
      for (AbstractCard c : g) {
        c.target_x = Settings.WIDTH / 2.0F + (g.indexOf(c) - (g.size() - 1) / 2.0F) * (AbstractCard.IMG_WIDTH + padX);
        c.target_y = cardTargetY;
      }
    }
  }

  // ------------------------------------------------------------------ rewards

  private static boolean proceedVisible() {
    return !(Boolean) R.get(AbstractDungeon.overlayMenu.proceedButton, "isHidden");
  }

  /** Whether a finished room's Proceed can be taken: once it has popped out; live, as soon as nothing is at work. */
  private boolean leaving() {
    if (proceedVisible() || !live) {
      return proceedVisible();
    }
    // (Where the game itself is about to show it, J:rooms/AbstractRoom.java:389-401: an event's room can stand complete for an
    // update with the event not over, J:events/shrines/GremlinWheelGame.java:241-262.)
    AbstractEvent ev = AbstractDungeon.getCurrRoom().event;
    return AbstractDungeon.actionManager.isEmpty() && (ev == null || !(ev instanceof AbstractImageEvent) && !ev.hasFocus);
  }

  private static Act proceed() {
    return click(() -> {
      if (!proceedVisible()) {
        AbstractDungeon.overlayMenu.proceedButton.show(); // (live: the press that comes before the button pops out by itself)
      }
      return (Hitbox) R.get(AbstractDungeon.overlayMenu.proceedButton, "hb");
    });
  }

  /**
   * The screen's cancel button. Live, the screen it was pressed on has to be gone (or the grid's confirm step): the button is one
   * for all screens, and where the player opens their deck in the same update the press closes that one.
   */
  private Act back() {
    Act a = click(() -> AbstractDungeon.overlayMenu.cancelButton.hb);
    if (live) {
      AbstractDungeon.CurrentScreen on = AbstractDungeon.screen;
      boolean confirming = AbstractDungeon.gridSelectScreen.confirmScreenUp;
      a.verify("cancel button click", () -> AbstractDungeon.screen != on || AbstractDungeon.gridSelectScreen.confirmScreenUp != confirming);
    }
    return a;
  }

  /** A button's click, in one step: its hitbox as it is then. */
  private static Act click(java.util.function.Supplier<Hitbox> button) {
    Hitbox[] hb = new Hitbox[1];
    Act a = new Act().then(() -> {
      hb[0] = button.get();
      hb[0].clicked = true;
    });
    return a.onHitbox(() -> hb[0]);
  }

  private static boolean hasEmptyPotionSlot() {
    for (AbstractPotion q : AbstractDungeon.player.potions) {
      if (q instanceof PotionSlot) {
        return true;
      }
    }
    return false;
  }

  private Decision combatReward() {
    Decision d = new Decision("COMBAT_REWARD");
    List<RewardItem> rewards = AbstractDungeon.combatRewardScreen.rewards;
    AbstractPlayer p = AbstractDungeon.player;
    for (int i = 0; i < rewards.size(); i++) {
      RewardItem it = rewards.get(i);
      // claimReward would fail (J:rewards/RewardItem.java:263-280) until a discard frees a slot.
      if (it.type == RewardItem.RewardType.POTION && !p.hasRelic("Sozu") && !hasEmptyPotionSlot()) {
        continue;
      }
      d.add("opt " + i, click(() -> it.hb).verify("reward item click", () -> !it.hb.clicked));
    }
    if (proceedVisible()) {
      d.add("confirm", callingBellTipPending() ? proceedPastCallingBellTip() : proceed());
    } else if (AbstractDungeon.overlayMenu.cancelButton.isHidden) {
      // The dead end: a labelled screen (no Proceed, J:screens/CombatRewardScreen.java:252-263) that
      // a plain grid closed back to, hiding the cancel button off the SHOP screen
      // (J:screens/select/GridCardSelectScreen.java:232-238, 256-262: a Bottled relic or Dolly's
      // Mirror bought in the shop after Cauldron's or Orrery's screen was left with items). The top
      // panel's buttons stay enabled at COMBAT_REWARD: the map button is the direct way on
      // (J:ui/panels/TopPanel.java:807-825, 839-842), and the deck button's round trip
      // (:714-739) reopens the labelled screen with its cancel button, whose skip returns to the
      // shop room (the Fable review of b113, D2-1).
      d.add("confirm", mapButton());
      d.add("skip", deckViewRoundTrip());
    }
    // Labelled reward screens (J:screens/CombatRewardScreen.java:268-283) show the overlay cancel button.
    if (!AbstractDungeon.overlayMenu.cancelButton.isHidden) {
      d.add("skip", back());
    }
    return d.legal.isEmpty() ? null : d;
  }

  /** A mouse click on the top panel's map button (J:ui/panels/TopPanel.java:797-900). */
  private Act mapButton() {
    return physicalClick(AbstractDungeon.topPanel.mapHb)
        .verify("map button click", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.MAP);
  }

  /**
   * A mouse click on the top panel's deck button at COMBAT_REWARD (closeCurrentScreen,
   * deckViewScreen.open, previousScreen = COMBAT_REWARD, J:ui/panels/TopPanel.java:735-739), then
   * the deck view's Return (the overlay cancel button its open shows,
   * J:screens/MasterDeckViewScreen.java:201; CancelButton.update's closeCurrentScreen →
   * openPreviousScreen → combatRewardScreen.reopen, which shows the labelled screen's cancel
   * button again, J:screens/CombatRewardScreen.java:245-254). Rust consumes both in one pass
   * (top_panel::update_deck_view_button_logic).
   */
  private Act deckViewRoundTrip() {
    return physicalClick(AbstractDungeon.topPanel.deckHb)
        .waitThen("deck view up", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.MASTER_DECK_VIEW
                && !AbstractDungeon.overlayMenu.cancelButton.isHidden,
            () -> AbstractDungeon.overlayMenu.cancelButton.hb.clicked = true)
        .verify("deck view round trip", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.COMBAT_REWARD
            && !AbstractDungeon.overlayMenu.cancelButton.isHidden
            && !AbstractDungeon.overlayMenu.cancelButton.hb.clicked);
  }

  /** The first Proceed on a 3-relic reward screen opens Calling Bell's skip tip (DESIGN V33). */
  private static boolean callingBellTipPending() {
    if (!(Boolean) R.get(AbstractDungeon.overlayMenu.proceedButton, "callingBellCheck")) {
      return false;
    }
    int relics = 0;
    for (RewardItem i : AbstractDungeon.combatRewardScreen.rewards) {
      if (i.type == RewardItem.RewardType.RELIC) {
        relics++;
      }
    }
    return relics == 3;
  }

  private static Act proceedPastCallingBellTip() {
    Hitbox phb = (Hitbox) R.get(AbstractDungeon.overlayMenu.proceedButton, "hb");
    return new Act()
        .then(() -> phb.clicked = true)
        .waitThen("calling bell tip shown", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.FTUE,
            () -> ((Hitbox) R.get(R.get(AbstractDungeon.ftue, "button"), "hb")).clicked = true)
        .waitThen("reward screen back",
            () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.COMBAT_REWARD && proceedVisible(),
            () -> phb.clicked = true)
        .verify("proceed past the calling bell tip", () -> AbstractDungeon.screen != AbstractDungeon.CurrentScreen.FTUE
            && !phb.clicked && !(Boolean) R.get(AbstractDungeon.overlayMenu.proceedButton, "callingBellCheck"));
  }

  // ------------------------------------------------------------------ map

  private static float nodeCenterX(MapRoomNode n) {
    return n.x * R.getFloatStatic(MapRoomNode.class, "SPACING_X") + MapRoomNode.OFFSET_X + n.offsetX;
  }

  private static float nodeCenterY(MapRoomNode n) {
    return n.y * Settings.MAP_DST_Y + R.getFloatStatic(MapRoomNode.class, "OFFSET_Y") + DungeonMapScreen.offsetY + n.offsetY;
  }

  private static float bossCenterY() {
    return DungeonMapScreen.offsetY + R.getFloatStatic(DungeonMap.class, "mapOffsetY")
        + R.getFloatStatic(DungeonMap.class, "BOSS_OFFSET_Y") + R.getFloatStatic(DungeonMap.class, "BOSS_W") / 2.0F;
  }

  /** Scrolls the map view (view-only) so that y is on screen. */
  private static boolean mapOnScreen(float y) {
    float lo = 120.0F * Settings.scale;
    float hi = Settings.HEIGHT - 120.0F * Settings.scale;
    if (y > lo && y < hi) {
      return true;
    }
    float want = DungeonMapScreen.offsetY + (Settings.HEIGHT / 2.0F - y);
    DungeonMapScreen.offsetY = want;
    R.set(AbstractDungeon.dungeonMapScreen, "targetOffsetY", want);
    return false;
  }

  private Decision map() {
    if (AbstractDungeon.getCurrRoom().phase != AbstractRoom.RoomPhase.COMPLETE) {
      return null;
    }
    for (AbstractGameEffect e : AbstractDungeon.topLevelEffects) {
      if (e instanceof MapCircleEffect) { // (never getSimpleName(): on JRE 8 it can throw for another mod's class)
        return null;
      }
    }
    Decision d = new Decision("MAP");
    MapRoomNode cur = AbstractDungeon.getCurrMapNode();
    if (cur != null && (cur.y == 14 || AbstractDungeon.id.equals("TheEnding") && cur.y == 2)) {
      d.add("opt 0", new Act()
          .waitThen("boss on screen", () -> mapOnScreen(bossCenterY()) && pressReaches(), () -> {
            hands.moveTo(Settings.WIDTH / 2.0F, bossCenterY());
            hands.press();
          })
          .then(() -> hands.release())
          .verify("boss node click", () -> AbstractDungeon.nextRoom != null && AbstractDungeon.nextRoom.room instanceof MonsterRoomBoss));
      return d;
    }
    int i = 0;
    for (ArrayList<MapRoomNode> row : AbstractDungeon.map) {
      for (MapRoomNode n : row) {
        // Only visibleMapNodes, the nodes with edges (J:screens/DungeonMapScreen.java:263-272), are
        // updated and so clickable (:86-90); rows 0, 8 and 14 give edge-less nodes a room too
        // (J:dungeons/AbstractDungeon.java:526-531), and wingedIsConnectedTo accepts any node of
        // the next row (J:map/MapRoomNode.java:99-111). A row-14 node on a path has the boss edge.
        if (!n.hasEdges()) {
          continue;
        }
        boolean ok = !AbstractDungeon.firstRoomChosen ? n.y == 0 : cur.isConnectedTo(n) || cur.wingedIsConnectedTo(n);
        if (!ok || n.room == null) {
          continue;
        }
        MapRoomNode node = n;
        d.add("opt " + i++, new Act()
            .waitThen("node on screen", () -> mapOnScreen(nodeCenterY(node)), () -> {
              hands.moveTo(nodeCenterX(node), nodeCenterY(node));
              AbstractDungeon.dungeonMapScreen.clicked = true;
            })
            .verify("map node click", () -> (Float) R.get(node, "animWaitTimer") > 0.0F || AbstractDungeon.nextRoom == node)
            .undo(() -> AbstractDungeon.dungeonMapScreen.clicked = false));
      }
    }
    return d.legal.isEmpty() ? null : d;
  }

  // ------------------------------------------------------------------ boss relic, chests, shop, campfire

  private Decision bossReward() {
    Decision d = new Decision("BOSS_RELIC");
    List<AbstractRelic> rel = AbstractDungeon.bossRelicScreen.relics;
    for (int i = 0; i < rel.size(); i++) {
      AbstractRelic r = rel.get(i);
      if (r.isObtained) {
        return null;
      }
      d.add("opt " + i, new Act().then(() -> {
        hands.moveTo(r.hb.cX, r.hb.cY);
        r.hb.clicked = true;
      }).verify("boss relic click", () -> r.isObtained).undo(() -> r.hb.clicked = false));
    }
    Object cancel = R.get(AbstractDungeon.bossRelicScreen, "cancelButton");
    if (!(Boolean) R.get(cancel, "isHidden")) {
      d.add("skip", click(() -> (Hitbox) R.get(cancel, "hb")));
    }
    return d.legal.isEmpty() ? null : d;
  }

  private Decision chest(AbstractChest c) {
    if (!leaving()) {
      // Ready once the COMPLETE room's Proceed has popped out (J:rooms/AbstractRoom.java:382-403;
      // `rewardPopOutTimer` is readiness, as for shopRoom): the treasure rooms are COMPLETE, so
      // Proceed shows beside the closed chest (after a boss relic skip too) and leaving without
      // opening it is a real choice (notes/archive/m3.review.md item 15). Rust shows Proceed in the
      // first idle pass and detects CHEST only once it is shown.
      return null;
    }
    Hitbox hb = (Hitbox) R.get(c, "hb");
    Decision d = new Decision("CHEST");
    d.add("opt 0", physicalClick(hb).verify("chest click", () -> c.isOpen));
    d.add("confirm", proceed());
    return d;
  }

  /** A real mouse click: move and press on one frame (once {@link #pressReaches}), release on the next. */
  private Act physicalClick(Hitbox hb) {
    return new Act()
        .waitThen(SCREEN_FADE, this::pressReaches, () -> {
          hands.moveTo(hb.cX, hb.cY);
          hands.press();
        })
        .then(() -> hands.release());
  }

  /** The wait label of {@link #pressReaches}. */
  private static final String SCREEN_FADE = "screen fade over";

  /**
   * Whether a mouse press made now reaches the game: every frame of {@code AbstractDungeon.update}
   * first clears {@code InputHelper.justClickedLeft} while {@code CardCrawlGame.screenTimer > 0}
   * (J:dungeons/AbstractDungeon.java:2140-2143), before the top panel, the room, the screens and
   * the overlay read it (a hitbox's {@code clickStarted}, J:helpers/Hitbox.java:71-72; the
   * merchant, J:shop/Merchant.java:109; a chest, J:rewards/chests/AbstractChest.java:105;
   * PotionPopUp's target click, J:ui/panels/PotionPopUp.java:222; the boss node,
   * J:map/DungeonMap.java:59-63; the shop's cards, J:shop/ShopScreen.java:577). The timer is the
   * 1.5 s screen fade that an image event's combat transitions start
   * ({@code enterCombatFromImage}, {@code enterImageFromCombat}, J:events/AbstractImageEvent.java:76,
   * 90: Colosseum and Mind Bloom), counted down to exactly 0 by {@code CardCrawlGame.updateFade}
   * (J:core/CardCrawlGame.java:423-428) on every frame. At the harness tick it is over within
   * about 15 frames; at 1/60f and 1/144f (the canon-completeness gate's configurations) it can
   * outlast the settle to the next decision (M5 exit X3: Colosseum fled, the next room's merchant
   * click lost at 1/60f). So every press waits for it, as a player clicks again once the screen
   * has cleared: cosmetic readiness inside the input, after the decision; the decision and its
   * state are the first boundary's, and the frames waited are idle (Q held at the boundary). A
   * press that reaches at once (every press at the harness tick so far) pumps no extra frame.
   * The inputs that set a hitbox's {@code clicked} or a screen's flag directly, or press a key,
   * do not read {@code justClickedLeft} and need no wait. Each frame a press waits for the fade
   * is counted as {@code readiness.screen_fade_frames} in {@code opts.interventions}
   * (protocol.md §5; not an intervention: always on, never switched off), so a probe can show
   * that it waited.
   */
  private boolean pressReaches() {
    boolean reaches = !(CardCrawlGame.screenTimer > 0.0F);
    if (!reaches) {
      hands.waited("readiness.screen_fade_frames"); // one frame passes now
    }
    return reaches;
  }

  private Decision shopRoom() {
    ShopRoom r = (ShopRoom) AbstractDungeon.getCurrRoom();
    if (!leaving()) {
      return null; // ready once the room's proceed button has popped out (J:rooms/AbstractRoom.java:382-403)
    }
    Decision d = new Decision("SHOP");
    if (r.merchant != null) {
      d.add("opt 0", physicalClick(r.merchant.hb)
          .verify("merchant click", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.SHOP));
    }
    d.add("confirm", proceed());
    return d;
  }

  /**
   * R-SHARD (the user, 2026-10-07; docs/DEVIATIONS.md §8): the shop relic whose purchase is never
   * in the legal list. It stays in the shop pool and the shop's third slot draws it as in the
   * unmodified game, its slot keeps its {@code opt i} index, but nothing buys it (its any-colour
   * card rewards are out of scope). The Rust twin is {@code shop_screen::never_bought}.
   */
  public static final String NEVER_BOUGHT = "PrismaticShard";

  @SuppressWarnings("unchecked")
  private Decision shop() {
    ShopScreen s = AbstractDungeon.shopScreen;
    // Items still sliding in, until the rug rests: at exactly 0 in a 16:9 window (the oracle's), where the game snaps it
    // there; elsewhere within 0.5 of its own target (J:shop/ShopScreen.java:1166-1173).
    float rug = (Float) R.get(s, "rugY");
    if (!live && rug != 0.0F && Math.abs(rug - (Settings.HEIGHT / 2.0F - 540.0F * Settings.yScale)) >= 0.5F) {
      return null;
    }
    AbstractPlayer p = AbstractDungeon.player;
    Decision d = new Decision("SHOP");
    int i = 0;
    List<AbstractCard> cards = new ArrayList<>(s.coloredCards);
    cards.addAll(s.colorlessCards);
    for (AbstractCard c : cards) {
      int idx = i++;
      if (p.gold < c.price) {
        continue;
      }
      // The press goes where the card is drawn, (current_x, current_y), not to c.hb's centre: on
      // the press frame updateCards() runs c.update(), which moves the hitbox there
      // (J:cards/AbstractCard.java:985), before updateHoverLogic() tests the mouse against it
      // (J:shop/ShopScreen.java:665-669, J:cards/AbstractCard.java:2575). For a settled card the
      // two points are equal. A card The Courier restocked is new (J:shop/ShopScreen.java:615-649):
      // purchaseCard runs after updateCards() (:546, :589), so at the next decision, with no frame
      // in between, its hitbox is still where the constructor put it, off screen at (-10000,
      // -10000) (J:cards/AbstractCard.java:183, J:helpers/Hitbox.java:22-24), and a press at its
      // centre missed (InputHelper clamps it to (0, 1)). No frame is added.
      d.add("opt " + idx, new Act()
          .waitThen("shop cards settled", () -> allSettled(s.coloredCards) && allSettled(s.colorlessCards) && pressReaches(), () -> {
            hands.moveTo(c.current_x, c.current_y);
            hands.press();
          })
          .then(() -> {
            if (live) { // (the rug still sliding in takes the cards along, up to 90 pixels a frame: the release has to be on it)
              hands.moveTo(c.current_x, c.current_y);
            }
            hands.release();
          })
          .verify("shop card click", () -> !s.coloredCards.contains(c) && !s.colorlessCards.contains(c)));
    }
    for (StoreRelic sr : (List<StoreRelic>) R.get(s, "relics")) {
      int idx = i++;
      // R-SHARD: Prismatic Shard is offered but its purchase is never legal (NEVER_BOUGHT).
      if (sr.relic == null || p.gold < sr.price || sr.isPurchased || NEVER_BOUGHT.equals(sr.relic.relicId)) {
        continue;
      }
      d.add("opt " + idx, click(() -> sr.relic.hb));
    }
    for (StorePotion sp : (List<StorePotion>) R.get(s, "potions")) {
      int idx = i++;
      if (sp.potion == null || p.gold < sp.price || sp.isPurchased || !(hasEmptyPotionSlot() || p.hasRelic("Sozu"))) {
        continue;
      }
      d.add("opt " + idx, click(() -> sp.potion.hb));
    }
    int purge = i;
    if (s.purgeAvailable && p.gold >= ShopScreen.actualPurgeCost && !p.masterDeck.getPurgeableCards().isEmpty()) {
      d.add("opt " + purge, new Act().waitThen(SCREEN_FADE, this::pressReaches, () -> {
        hands.moveTo((Float) R.get(s, "purgeCardX"), (Float) R.get(s, "purgeCardY"));
        hands.press();
      }).then(() -> {
        if (live) { // (the same; `purgeCardY` is a frame old, and the next update puts it here first: updatePurgeCard, :971)
          hands.moveTo((Float) R.get(s, "purgeCardX"), (Float) R.get(s, "rugY") + 337.0F * Settings.yScale);
        }
        hands.release();
      })
          .verify("purge click", () -> AbstractDungeon.screen == AbstractDungeon.CurrentScreen.GRID));
    }
    if (!AbstractDungeon.overlayMenu.cancelButton.isHidden) {
      d.add("skip", back());
    }
    return d;
  }

  @SuppressWarnings("unchecked")
  private static Decision campfire() {
    RestRoom r = (RestRoom) AbstractDungeon.getCurrRoom();
    if (r.campfireUI == null || r.campfireUI.somethingSelected || com.megacrit.cardcrawl.rooms.CampfireUI.hidden) {
      return null;
    }
    List<AbstractCampfireOption> opts = (List<AbstractCampfireOption>) R.get(r.campfireUI, "buttons");
    Decision d = new Decision("CAMPFIRE");
    int i = 0;
    for (AbstractCampfireOption o : opts) {
      if (!o.usable) {
        continue;
      }
      d.add("opt " + i++, click(() -> o.hb));
    }
    return d.legal.isEmpty() ? null : d;
  }

  // ------------------------------------------------------------------ events

  private Decision event() {
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    AbstractEvent ev = r.event;
    if (ev.waitTimer != 0.0F) {
      return null;
    }
    List<LargeDialogOptionButton> opts;
    boolean ready;
    if (ev instanceof AbstractImageEvent) {
      opts = ev.imageEventText.optionList;
      ready = (Boolean) R.getStatic(GenericEventDialog.class, "show")
          && (live || (Float) R.get(ev.imageEventText, "animateTimer") == 0.0F)
          && GenericEventDialog.waitForInput;
    } else {
      opts = RoomEventDialog.optionList;
      ready = (Boolean) R.get(ev.roomEventText, "show") && RoomEventDialog.waitForInput;
    }
    if (!ready || opts.isEmpty()) {
      return null;
    }
    Decision d = new Decision(r instanceof com.megacrit.cardcrawl.neow.NeowRoom ? "NEOW" : "EVENT");
    for (int i = 0; i < opts.size(); i++) {
      LargeDialogOptionButton b = opts.get(i);
      if (b.isDisabled) {
        continue;
      }
      Act a = new Act().then(() -> b.pressed = true);
      a.taken = () -> !b.pressed;
      a.undo = () -> b.pressed = false;
      d.add("opt " + i, a);
    }
    return d.legal.isEmpty() ? null : d;
  }

  /** Wheel of Change's spin button and Match and Keep's cards (virtual mouse clicks). */
  private Decision specialEvent(AbstractEvent ev) {
    String n = ev.getClass().getName(); // (never getSimpleName(): on JRE 8 it can throw for another mod's class)
    n = n.substring(n.lastIndexOf('.') + 1);
    if (n.equals("GremlinWheelGame")) {
      if (!(Boolean) R.get(ev, "startSpin") || (Float) R.get(ev, "bounceTimer") != 0.0F || (Boolean) R.get(ev, "buttonPressed")) {
        return null;
      }
      Hitbox b = (Hitbox) R.get(ev, "buttonHb");
      float targetY = Settings.OPTION_Y - 330.0F * Settings.scale;
      Decision d = new Decision("EVENT");
      d.add("opt 0", new Act().waitThen("spin button in place", () -> b.cY == targetY && pressReaches(), () -> {
        hands.moveTo(b.cX, b.cY);
        hands.press();
      }).then(() -> hands.release()).verify("spin button click", () -> (Boolean) R.get(ev, "buttonPressed")));
      return d;
    }
    if (n.equals("GremlinMatchGame")) {
      if (!R.get(ev, "screen").toString().equals("PLAY")) {
        return null;
      }
      if ((Float) R.get(ev, "waitTimer") != 0.0F || (Boolean) R.get(ev, "gameDone")) {
        return null;
      }
      CardGroup cards = (CardGroup) R.get(ev, "cards");
      Decision d = new Decision("MATCH_GAME");
      for (int i = 0; i < cards.group.size(); i++) {
        AbstractCard c = cards.group.get(i);
        if (!c.isFlipped) {
          continue;
        }
        d.add("opt " + i, new Act().waitThen("cards dealt", () -> allSettled(cards.group) && pressReaches(), () -> {
          hands.moveTo(c.hb.cX, c.hb.cY);
          hands.press();
        }).then(() -> hands.release()).verify("match card click", () -> !c.isFlipped));
      }
      return d.legal.isEmpty() ? null : d;
    }
    return null;
  }

  private static boolean allSettled(List<AbstractCard> g) {
    for (AbstractCard c : g) {
      if (c.current_x != c.target_x || c.current_y != c.target_y) {
        return false;
      }
    }
    return true;
  }
}
