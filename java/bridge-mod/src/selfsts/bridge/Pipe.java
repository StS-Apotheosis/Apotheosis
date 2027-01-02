package selfsts.bridge;

import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePrefixPatch;
import com.google.gson.Gson;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.characters.CharacterManager;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.helpers.SeedHelper;
import com.megacrit.cardcrawl.monsters.AbstractMonster;
import com.megacrit.cardcrawl.potions.AbstractPotion;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import java.io.File;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.TreeSet;
import selfsts.decisions.Decisions;
import selfsts.decisions.Quiet;

/**
 * This mod's own line to the agent (step 4c of a bridge of our own, docs/research/2026-12-30-own-mod/HANDOFF.md), on only where
 * {@code -Dselfsts.agent=FILE} names the agent's command line, a JSON list: the process is started with the game's first update, and lines go both
 * ways over its stdin and stdout, UTF-8 whatever the JVM's default. CommunicationMod, where it is installed, is then mute.
 *
 * <p><b>What the agent sends,</b> a line each, taken as an update begins and answered by one message:
 *
 * <ul>
 *   <li>{@code do N KIND INPUT}: a move ({@link OwnHands}) for the decision told as number N, answered once the game stands at a decision
 *       again; refused at once where that decision no longer stands (a player's click came first);
 *   <li>{@code state}, and {@code ready}, its first word: answered as that update ends; {@code wait N}: after N updates and once the game stands (or shows a
 *       screen), or sooner when something has changed;
 *   <li>{@code start CLASS ASCENSION SEED}: a run from the main menu, answered at its first decision.
 * </ul>
 *
 * <p><b>What it is told:</b> {@code {"in_game", "game_state": {rng, playtime, selfsts}, "own"}} ({@link RngStatePatch}, {@link Say}), {@code
 * {"in_game": false}} at the menu, or {@code {"error"}}; and without being asked, whenever the game stands at a decision that is not the
 * one last told, whoever brought it there ({@link #signature}: a player's click), and once as a run ends.
 *
 * <p><b>Each message says what it answers:</b> {@code re}, how many of the agent's lines had been taken when it was made. One the game sent by
 * itself as a line came in is then not taken for that line's answer, and every line has exactly one.
 *
 * <p><b>While a player holds the run</b> the agent asks ten times a second: a look at the decision last told says {@code "same": true} and no
 * state (writing it takes a millisecond or two of the game's own thread).
 *
 * <p>Nothing here may hurt the game: each entry catches everything and tries again with the next update; after {@link #TRIES} failures in a row
 * the line is closed, which ends the agent. The agent ends with the game ({@link End}).
 */
public final class Pipe {
  private Pipe() {}

  static final String FILE = System.getProperty("selfsts.agent");
  static final boolean ON = FILE != null && !FILE.isEmpty();

  private static final Gson GSON = new Gson();

  private static Child agent;
  private static boolean failed;
  private static int failures;
  static final int TRIES = 300;
  /** A move is being made: its message is the answer, and the next line waits. */
  private static boolean moving;
  /** Updates since the move in hand was sent, and how many its answer may take at most (two minutes). */
  private static int after;
  static final int SCENE = 7200;
  /** An answer is owed as this update ends. */
  private static boolean due;
  /** Updates until an answer is owed, or 0. */
  private static int wait;
  /** Updates a {@code wait} has gone on past its own, because nothing stood. */
  private static int held;
  private static String error;
  private static boolean menuTold;
  private static String told;
  /** The decision the last whole state was written at, or null: at none (a view the player opened). */
  private static String whole;
  /** The number of the decision last told. */
  private static long number;
  /** The moves made when a state was last told: the first message after each says so ({@code at}). */
  private static long movesTold = -1;
  /** The agent's lines taken so far. */
  private static long taken;
  private static Decisions decisions;

  // ------------------------------------------------------------------ the game's thread

  /** As an update begins. */
  static void before() {
    if (failed) {
      return;
    }
    try {
      if (agent == null) {
        launch(); // (with the game's first update: a saved run is loaded without the menu standing for one)
        return;
      }
      while (!moving && !due && wait == 0 && error == null) {
        String line = agent.next();
        if (line == null) {
          break;
        }
        take(line.trim());
      }
    } catch (Throwable t) {
      broken("before an update", t);
    }
  }

  /** As an update ends, the move's last step among it. */
  static void after() {
    if (failed || agent == null) {
      return;
    }
    if (!agent.alive()) {
      failed = true;
      System.err.println("selfsts pipe: the agent has ended (" + agent.exit() + ")");
      return;
    }
    int waited = wait;
    boolean owed = due;
    try {
      if (moving) {
        // (Until a decision stands or the run is over: the scene after the Heart plays for longer than any other wait.)
        if (OwnHands.holds() || (++after < SCENE && signature() == null)) {
          OwnHands.mapAgain();
          if (after == OwnHands.PATIENCE) {
            System.out.println("selfsts pipe: no decision since a move, for twenty seconds now: " + Quiet.live() + ", screen " + AbstractDungeon.screen);
          }
          return;
        }
        moving = false;
        due = true;
      }
      if (Advisor.autoplay) {
        OwnHands.mapAgain(); // (on the way to a room the player chose, too)
      }
      // (As CommunicationMod's: not in the middle of a turn or a scene, where there is nothing to answer yet. At most ten seconds more.)
      if (wait > 0 && --wait == 0) {
        if (inRun() && !screen() && ++held < OwnHands.PATIENCE && signature() == null) {
          wait = 1;
        } else {
          due = true;
        }
      }
      if (error != null) {
        LinkedHashMap<String, Object> m = new LinkedHashMap<>();
        m.put("re", taken);
        m.put("error", error);
        m.put("ready_for_command", true);
        error = null;
        agent.say(GSON.toJson(m));
        return;
      }
      if (!inRun()) {
        if (atMenu() && (due || !menuTold)) {
          menuTold = true;
          due = false;
          told = null;
          agent.say("{\"re\":" + taken + ",\"in_game\":false,\"ready_for_command\":true}");
        }
        return;
      }
      menuTold = false;
      String now = signature();
      boolean changed = now != null && !now.equals(told);
      if (due || changed) {
        boolean same = now != null && !changed && now.equals(whole) && OwnHands.made() == movesTold && !Advisor.autoplay;
        String line = GSON.toJson(message(now != null, same, changed ? number + 1 : number));
        whole = same ? whole : now;
        due = false;
        wait = 0;
        if (changed) {
          told = now;
          number++;
        }
        movesTold = now == null ? movesTold : OwnHands.made();
        agent.say(line);
      }
      failures = 0;
    } catch (Throwable t) {
      wait = Math.max(wait, waited);
      due |= owed;
      broken("after an update", t);
    }
  }

  private static void take(String line) {
    taken++;
    try {
      if (line.startsWith(OwnHands.VERB)) {
        Watch.Command.Prefix(line);
        String[] w = line.substring(OwnHands.VERB.length()).trim().split(" ", 2);
        if (Long.parseLong(w[0]) != number || told == null || !told.equals(signature())) {
          throw new NoMove("Invalid command: do. " + w[1] + " was for decision " + w[0] + ", and the game is past it");
        }
        OwnHands.begin(w[1]);
        moving = true;
        after = 0;
      } else if (line.equals("state") || line.equals("ready")) {
        due = true;
      } else if (line.startsWith("wait ")) {
        wait = Math.max(1, Integer.parseInt(line.substring(5).trim()));
        held = 0;
      } else if (line.startsWith("start ")) {
        start(line.split("\\s+"));
      } else {
        error = "Invalid command: " + line;
      }
    } catch (Throwable t) {
      error = t.getMessage() == null ? CanonReply.describe(t) : t.getMessage();
    }
  }

  /** {@code stands}: a decision, or the run's end; {@code same}: the one last told, nothing of it changed; {@code n}: its number. */
  private static Map<String, Object> message(boolean stands, boolean same, long n) {
    LinkedHashMap<String, Object> m = new LinkedHashMap<>();
    m.put("re", taken);
    m.put("in_game", true);
    m.put("n", n);
    m.put("touches", OwnHands.touches());
    m.put("ready_for_command", stands || screen() || Say.view() != null);
    if (same) {
      m.put("same", true);
    }
    m.put("game_state", RngStatePatch.Postfix(new HashMap<>()));
    m.put("own", Say.now(OwnHands.hands(), !same));
    return m;
  }

  /** Whether a screen stands that a player can do something on: not the scene after the Heart, a door opening, a fade. */
  private static boolean screen() {
    AbstractDungeon.CurrentScreen s = AbstractDungeon.screen;
    return AbstractDungeon.isScreenUp && !AbstractDungeon.isFadingIn && !AbstractDungeon.isFadingOut && s != AbstractDungeon.CurrentScreen.NO_INTERACT
        && s != AbstractDungeon.CurrentScreen.DOOR_UNLOCK && s != AbstractDungeon.CurrentScreen.NONE;
  }

  static boolean atMenu() {
    return CardCrawlGame.mode == CardCrawlGame.GameMode.CHAR_SELECT && CardCrawlGame.mainMenuScreen != null && !CardCrawlGame.mainMenuScreen.isFadingOut;
  }

  static boolean inRun() {
    return CardCrawlGame.mode == CardCrawlGame.GameMode.GAMEPLAY && AbstractDungeon.isPlayerInDungeon() && AbstractDungeon.currMapNode != null
        && AbstractDungeon.player != null;
  }

  /**
   * The decision the game stands at, as far as a player can change it by a click: two that read alike are one to the agent. Null: none
   * stands. The run's end is one of its own.
   */
  private static String signature() {
    AbstractDungeon.CurrentScreen s = AbstractDungeon.screen;
    if (AbstractDungeon.isScreenUp && (s == AbstractDungeon.CurrentScreen.DEATH || s == AbstractDungeon.CurrentScreen.VICTORY)) {
      return "over " + s;
    }
    if (Quiet.live() != null || Stand.unfinished() || Say.view() != null) {
      return null;
    }
    if (decisions == null) {
      decisions = new Decisions(OwnHands.hands(), true);
    }
    Decisions.Decision d = decisions.detect();
    if (d == null) {
      return null;
    }
    AbstractPlayer p = AbstractDungeon.player;
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    StringBuilder b = new StringBuilder(256);
    b.append(d.kind).append('|').append(String.join(",", new TreeSet<>(d.legal.keySet()))).append('|').append(AbstractDungeon.isScreenUp ? s : "-")
        .append('|').append(AbstractDungeon.floorNum).append('|').append(p.currentHealth).append('/').append(p.maxHealth).append('|').append(p.gold)
        .append('|').append(p.currentBlock).append('|').append(com.megacrit.cardcrawl.ui.panels.EnergyPanel.totalCount)
        .append('|').append(p.masterDeck.size()).append('|').append(p.relics.size()).append('|').append(p.drawPile.size()).append(',').append(p.discardPile.size())
        .append(',').append(p.exhaustPile.size()).append('|');
    for (AbstractPotion q : p.potions) {
      b.append(q.ID).append(',');
    }
    b.append('|');
    for (AbstractCard c : p.hand.group) {
      b.append(c.uuid.hashCode()).append(c.timesUpgraded).append(',').append(c.costForTurn).append(',');
    }
    b.append('|');
    for (com.megacrit.cardcrawl.powers.AbstractPower w : p.powers) {
      b.append(w.ID).append(w.amount).append(',');
    }
    b.append('|');
    for (com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton o : Shown.buttons()) {
      b.append(o.msg).append(o.isDisabled).append(',');
    }
    b.append('|').append(AbstractDungeon.gridSelectScreen.selectedCards.size()).append(AbstractDungeon.gridSelectScreen.confirmScreenUp)
        .append('|').append(AbstractDungeon.handCardSelectScreen.selectedCards == null ? 0 : AbstractDungeon.handCardSelectScreen.selectedCards.size()).append('|');
    if (r.phase == AbstractRoom.RoomPhase.COMBAT && r.monsters != null) {
      for (AbstractMonster m : r.monsters.monsters) {
        b.append(m.currentHealth).append(',').append(m.currentBlock).append(',').append(m.intent).append(';');
      }
      b.append(com.megacrit.cardcrawl.actions.GameActionManager.turn).append(',').append(AbstractDungeon.actionManager.cardsPlayedThisTurn.size());
    }
    return b.append('|').append(Advisor.autoplay).toString();
  }

  /**
   * A run from the main menu, as its embark button starts one. (After CommunicationMod's {@code CommandExecutor.executeStartCommand}; MIT,
   * Copyright (c) 2019 ForgottenArbiter.)
   */
  private static void start(String[] words) {
    if (!atMenu()) {
      throw new IllegalStateException("Invalid command: start. The game is not at the main menu");
    }
    AbstractPlayer.PlayerClass c = words[1].equalsIgnoreCase("silent") ? AbstractPlayer.PlayerClass.THE_SILENT : AbstractPlayer.PlayerClass.valueOf(words[1].toUpperCase());
    int ascension = Integer.parseInt(words[2]);
    if (ascension < 0 || ascension > 20) {
      throw new IllegalArgumentException("Invalid command: start. Ascension " + ascension);
    }
    Settings.seed = SeedHelper.getLong(words[3].toUpperCase());
    Settings.seedSet = true;
    AbstractDungeon.generateSeeds();
    AbstractDungeon.ascensionLevel = ascension;
    AbstractDungeon.isAscensionMode = ascension > 0;
    CardCrawlGame.startOver = true;
    CardCrawlGame.mainMenuScreen.isFadingOut = true;
    CardCrawlGame.mainMenuScreen.fadeOutMusic();
    new CharacterManager().setChosenCharacter(c);
    CardCrawlGame.chosenCharacter = c;
  }

  // ------------------------------------------------------------------ the process

  private static void launch() throws Exception {
    agent = new Child(new File(FILE), new File("agent_errors.log"));
    System.out.println("selfsts pipe: the agent is started by this mod");
  }

  private static void broken(String when, Throwable t) {
    if (failures++ == 0) {
      System.err.println("selfsts pipe: an error " + when + ": " + CanonReply.describe(t));
      t.printStackTrace();
    }
    if (failures >= TRIES) {
      failed = true;
      System.err.println("selfsts pipe: closed after " + TRIES + " errors in a row");
      end();
    }
  }

  /** The agent ends ({@link Child#end}). */
  static void end() {
    if (agent != null) {
      agent.end();
    }
  }

  /** The game closes: so does the agent, which may be in the middle of a search. */
  @SpirePatch(clz = CardCrawlGame.class, method = "dispose")
  public static class End {
    @SpirePrefixPatch
    public static void Prefix(CardCrawlGame __instance) {
      if (ON) {
        end();
      }
    }
  }
}
