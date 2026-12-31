package communicationmod;

import basemod.BaseMod;
import selfsts.bridge.Advisor;
import selfsts.bridge.MobileAdvisor;
import basemod.interfaces.PostDungeonUpdateSubscriber;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.saveAndContinue.SaveAndContinue;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.screens.mainMenu.MenuButton;
import com.megacrit.cardcrawl.screens.options.ConfirmPopup;
import java.io.File;
import basemod.interfaces.PostUpdateSubscriber;
import basemod.interfaces.PreUpdateSubscriber;
import com.evacipated.cardcrawl.modthespire.lib.SpireInitializer;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.events.shrines.GremlinMatchGame;
import communicationmod.patches.GremlinMatchGamePatch;
import communicationmod.patches.InputActionPatch;
import com.megacrit.cardcrawl.ui.MultiPageFtue;
import com.megacrit.cardcrawl.ui.FtueTip;
import com.megacrit.cardcrawl.ui.buttons.GotItButton;
import com.megacrit.cardcrawl.helpers.input.InputHelper;
import basemod.ReflectionHacks;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;

@SpireInitializer
public class CommunicationMod implements PostUpdateSubscriber, PostDungeonUpdateSubscriber, PreUpdateSubscriber, OnStateChangeSubscriber {

    private static MobileLink link;
    private static boolean offline;
    private static boolean connected;
    private static boolean started;
    private static boolean inRun;
    private static boolean leaving;
    private static SavedRun savedRun;
    private static TouchConfirmation pending;
    private static boolean browsing;
    private static long syncStarted;

    private static void cancelSelection() {
        if (pending != null) pending.cancel();
        pending = null;
    }

    private static boolean supports(AbstractPlayer.PlayerClass playerClass) {
        return playerClass == AbstractPlayer.PlayerClass.IRONCLAD
                || playerClass == AbstractPlayer.PlayerClass.THE_SILENT;
    }

    private static final class SavedRun {
        final int slot = CardCrawlGame.saveSlot;
        final long seed = Settings.seed;
        final AbstractPlayer.PlayerClass character = AbstractDungeon.player.chosenClass;
        final int ascension = AbstractDungeon.ascensionLevel;
        final int floor = AbstractDungeon.floorNum;
        final boolean autoplay = Advisor.autoplay;
        boolean continuing;

        boolean matches() {
            return continuing && slot == CardCrawlGame.saveSlot && seed == Settings.seed
                    && character == AbstractDungeon.player.chosenClass
                    && ascension == AbstractDungeon.ascensionLevel && floor == AbstractDungeon.floorNum;
        }
    }

    public static boolean showToolbar() {
        return (!offline || inRun) && CommandExecutor.isInDungeon() && CardCrawlGame.isInARun()
                && AbstractDungeon.screen != AbstractDungeon.CurrentScreen.VICTORY;
    }

    public static boolean hasMobileSearch() {
        return offline && connected && link != null && link.canAttach() && showToolbar();
    }

    // Stop consuming commands on the confirmation frame, before Settings closes for the fade.
    @SpirePatch(clz = ConfirmPopup.class, method = "yesButtonEffect")
    public static class SaveAndExit {
        public static void Prefix(ConfirmPopup __instance) {
            if (offline && inRun && __instance.type == ConfirmPopup.ConfirmType.EXIT
                    && CommandExecutor.isInDungeon()) {
                savedRun = new SavedRun();
                leaving = true;
                leaveRun();
            }
        }
    }

    private static void leaveRun() {
        Advisor.autoplay = false;
        if (started && link != null) {
            MobileAdvisor.syncSearchControl();
            link.pauseRun();
        }
        cancelSelection();
        readQueue.clear();
        inRun = started = browsing = mustSendGameState = false;
        GameStateListener.resetStateVariables();
        GameStateListener.setTimeout(0);
        MobileAdvisor.clearPosition();
    }

    private static void enterRun() {
        boolean resume = savedRun != null && savedRun.matches();
        if (resume) {
            Advisor.autoplay = savedRun.autoplay;
        } else {
            MobileAdvisor.newRun();
        }
        savedRun = null;
        inRun = true;
        System.out.println("[Apotheosis] " + (resume ? "Resume" : "Join") + " floor " + AbstractDungeon.floorNum);
        beginSync();
    }

    private static void beginSync() {
        if (link == null || link.isClosed()) {
            connected = false;
            try {
                link = LocalAI.start(MobileAdvisor::accept);
            } catch (java.io.IOException e) {
                System.err.println("[Apotheosis] " + e);
            }
        }
        syncStarted = System.nanoTime();
        MobileAdvisor.message = connected ? "同步中" : "加载中";
    }

    public static void requestPlay() {
        if (!offline || !inRun) return;
        if (link != null && !link.isClosed() && !"重新同步".equals(MobileAdvisor.message)) return;
        if (link != null) link.close();
        cancelSelection();
        readQueue.clear();
        MobileAdvisor.clearPosition();
        started = connected = browsing = mustSendGameState = false;
        // A lost worker may still have been waiting for a command to settle.
        if (!GameStateListener.isWaitingForCommand()) GameStateListener.setTimeout(2);
        beginSync();
    }

    public static boolean messageReceived;
    public static boolean mustSendGameState;
    private static final BlockingQueue<String> readQueue = new LinkedBlockingQueue<>();
    private static final ArrayList<OnStateChangeSubscriber> onStateChangeSubscribers = new ArrayList<>();

    public CommunicationMod() {
        // Read the player's toolbar touches before CommunicationMod synthesizes
        // a click at the last pointer coordinates (notably for boss relics).
        MobileAdvisor.install();
        BaseMod.subscribe(this);
        subscribe(this);
        try {
            if (LocalAI.class.getResource("/apo-runtime.zip") != null) {
                offline = true;
                System.setProperty("selfsts.portal","open");
                MobileAdvisor.message = "准备中";
            } else {
                link = new MobileLink(Integer.getInteger("apotheosis.port", 38571), MobileAdvisor::accept);
            }
        } catch (RuntimeException error) {
            System.err.println("[Apotheosis] Unable to start: "+error);
        }
    }

    public static void initialize() {
        new CommunicationMod();
    }

    private static boolean advanceTutorial(String command) {
        if (!offline || AbstractDungeon.screen != AbstractDungeon.CurrentScreen.FTUE ||
                !"click Left 1080 700".equals(command)) return false;
        FtueTip tip = AbstractDungeon.ftue;
        if (tip instanceof MultiPageFtue) {
            // The overlay recalculates hover from the phone's last touch.
            // Deliver this click to the tutorial alone, before that happens.
            boolean previousClick = InputHelper.justClickedLeft;
            boolean previousHover = AbstractDungeon.overlayMenu.proceedButton.isHovered;
            try {
                AbstractDungeon.overlayMenu.proceedButton.isHovered = true;
                InputHelper.justClickedLeft = true;
                tip.update();
            } finally {
                InputHelper.justClickedLeft = previousClick;
                AbstractDungeon.overlayMenu.proceedButton.isHovered = previousHover;
            }
            System.out.println("[Apotheosis] Advance combat tutorial");
        } else if (tip != null && tip.getClass() == FtueTip.class) {
            // Single-page tips use different button positions for relics, potions and cards.
            GotItButton button = ReflectionHacks.getPrivate(tip, FtueTip.class, "button");
            if (button == null) return false;
            button.hb.clicked = true;
            tip.update();
            System.out.println("[Apotheosis] Acknowledge tutorial " + tip.type);
        } else {
            return false;
        }
        GameStateListener.setTimeout(5);
        return true;
    }

    private static boolean pauseForView() {
        if (!offline || !inRun) return false;
        boolean open = MobileAdvisor.browsing();
        if (open != browsing) {
            browsing = open;
            System.out.println("[Apotheosis] " + (open ? "Pause for " : "Resume after view, screen=")
                    + AbstractDungeon.screen);
            if (!open) {
                syncStarted = System.nanoTime();
                if (!started || !Advisor.autoplay) mustSendGameState = true;
            }
        }
        return open;
    }

    public void receivePreUpdate() {
        if (offline) {
            if (CardCrawlGame.mode == CardCrawlGame.GameMode.CHAR_SELECT) {
                if (inRun) leaveRun();
                leaving = false;
                if (savedRun != null && CardCrawlGame.loadingSave) savedRun.continuing = true;
                return;
            }
            if (leaving || !CommandExecutor.isInDungeon() || AbstractDungeon.player == null
                    || Settings.seed == null) return;
            if (!inRun) {
                if (!supports(AbstractDungeon.player.chosenClass) || !CardCrawlGame.isInARun()) return;
                enterRun();
            }
        }
        if (link == null) {
            MobileAdvisor.message=offline ? "重连助手" : "未连接";
            return;
        }
        if (link.isClosed()) {
            cancelSelection();
            MobileAdvisor.message=offline ? "重连助手" : "已停止";
            return;
        }
        if (offline && started) MobileAdvisor.syncSearchControl();
        if (pauseForView()) return;
        if (offline && ("同步中".equals(MobileAdvisor.message) || "加载中".equals(MobileAdvisor.message))
                && System.nanoTime() - syncStarted > 180_000_000_000L) {
            MobileAdvisor.message = "重新同步";
        }
        if (!connected && link.ready) {
            MobileAdvisor.message = offline ? "同步中" : null;
            connected = true;
            if (GameStateListener.isWaitingForCommand()) mustSendGameState = true;
        }
        if (offline && !started) {
            if (link.canAttach() && GameStateListener.isWaitingForCommand()) mustSendGameState = true;
            return;
        }
        String command = readQueue.poll();
        if (command == null) command = link.poll();
        if (command != null) {
            if (offline && command.startsWith("@move ")) {
                int split = command.indexOf(' ', 6);
                if (split < 0 || !Advisor.autoplay
                        || !LocalAI.currentSearchRevision(command.substring(6, split))) {
                    sendCommandError("apotheosis control changed");
                    return;
                }
                command = command.substring(split + 1);
            }
            if (command.startsWith("start ")) {
                if (offline || CardCrawlGame.isInARun() || hasSave()) {
                    MobileAdvisor.message = "已有存档";
                    System.err.println("[Apotheosis] "+MobileAdvisor.message);
                    link.close();
                    return;
                }
                Settings.setFinalActAvailability();
                if (!Settings.isFinalActAvailable) {
                    MobileAdvisor.message = "未解锁";
                    System.err.println("[Apotheosis] "+MobileAdvisor.message);
                    link.close();
                    return;
                }
            }
            try {
                if (offline && !"state".equals(command)) System.out.println("[Apotheosis] Command "+command);
                boolean stateChanged = advanceTutorial(command) || CommandExecutor.executeCommand(command);
                if (offline && stateChanged && command.startsWith("choose ") && Advisor.autoplay) {
                    pending = TouchConfirmation.afterChoice(command);
                }
                if(stateChanged) {
                    GameStateListener.registerCommandExecution();
                }
            } catch (InvalidCommandException e) {
                sendCommandError(e.getMessage());
            }
        }
    }

    private static void sendCommandError(String message) {
        HashMap<String, Object> error = new HashMap<>();
        error.put("error", message);
        error.put("ready_for_command", GameStateListener.isWaitingForCommand());
        link.send(new Gson().toJson(error));
    }

    public static void subscribe(OnStateChangeSubscriber sub) {
        onStateChangeSubscribers.add(sub);
    }

    public static void publishOnGameStateChange() {
        for(OnStateChangeSubscriber sub : onStateChangeSubscribers) {
            sub.receiveOnStateChange();
        }
    }

    public void receiveOnStateChange() {
        sendGameState();
    }

    public static void queueCommand(String command) {
        readQueue.add(command);
    }

    private static boolean hasSave() {
        if (CardCrawlGame.mainMenuScreen == null) return true;
        for (MenuButton button : CardCrawlGame.mainMenuScreen.buttons) {
            if (button.result == MenuButton.ClickResult.ABANDON_RUN) return true;
        }
        for (AbstractPlayer.PlayerClass character : AbstractPlayer.PlayerClass.values()) {
            if (!supports(character)) continue;
            String path = SaveAndContinue.getPlayerSavePath(character);
            if (new File(path).isFile() || new File(path + ".beta").isFile()) return true;
        }
        return false;
    }

    public void receivePostUpdate() {
        InputActionPatch.doKeypress = false;
        if (offline && (!inRun || !CommandExecutor.isInDungeon())) return;
        if (pauseForView()) return;
        if (pending != null) {
            if (!Advisor.autoplay || link == null || !link.ready) cancelSelection();
            else if (pending.finished()) pending = null;
            else if (pending.waitingForCard()) return;
        }
        if (!offline && !mustSendGameState && GameStateListener.checkForMenuStateChange()) {
            mustSendGameState = true;
        }
        if(mustSendGameState) {
            publishOnGameStateChange();
            mustSendGameState = false;
        }
    }

    public void receivePostDungeonUpdate() {
        if (offline && (leaving || !CommandExecutor.isInDungeon())) return;
        if (pauseForView()) return;
        if (pending != null && pending.waitingForCard() && Advisor.autoplay) return;
        if (GameStateListener.checkForDungeonStateChange()) {
            mustSendGameState = true;
        }
        if(AbstractDungeon.getCurrRoom().isBattleOver) {
            GameStateListener.signalTurnEnd();
        }
    }

    private static void sendGameState() {
        if (link == null || !link.canAttach()) return;
        if (offline && (!inRun || !CommandExecutor.isInDungeon() || MobileAdvisor.browsing())) return;
        if (offline && !started) {
            if (!GameStateListener.isWaitingForCommand() || !MobileAdvisor.syncSearchControl()) return;
            System.out.println("[Apotheosis] Starting session");
            started=true;
            syncStarted=System.nanoTime();
            MobileAdvisor.message="同步中";
        }
        String state = GameStateConverter.getCommunicationState();
        if (offline && AbstractDungeon.getCurrRoom() != null
                && AbstractDungeon.getCurrRoom().event instanceof GremlinMatchGame
                && GremlinMatchGamePatch.cards != null && GremlinMatchGamePatch.cardPositions != null) {
            // The engine uses current group indices. CommunicationMod clicks in screen order.
            // Report only this permutation, including after a matched pair has disappeared.
            JsonArray slots = new JsonArray();
            for (AbstractCard card : GremlinMatchGamePatch.getOrderedCards()) {
                slots.add(new JsonPrimitive(GremlinMatchGamePatch.cards.group.indexOf(card)));
            }
            JsonObject frame = new JsonParser().parse(state).getAsJsonObject();
            frame.getAsJsonObject("game_state").add("match_slots", slots);
            state = frame.toString();
        }
        if (offline) {
            System.out.println("[Apotheosis] State "+state.length()+" screen="+AbstractDungeon.screen);
        }
        link.send(state);
    }

    public static void dispose() {
        if (link != null) link.close();
    }
}
