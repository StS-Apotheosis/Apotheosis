package communicationmod;

import basemod.BaseMod;
import selfsts.bridge.MobileAdvisor;
import basemod.interfaces.PostDungeonUpdateSubscriber;
import com.megacrit.cardcrawl.core.CardCrawlGame;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.saveAndContinue.SaveAndContinue;
import com.megacrit.cardcrawl.characters.AbstractPlayer;
import com.megacrit.cardcrawl.screens.mainMenu.MenuButton;
import java.io.File;
import basemod.interfaces.PostUpdateSubscriber;
import basemod.interfaces.PreUpdateSubscriber;
import com.evacipated.cardcrawl.modthespire.lib.SpireInitializer;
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
    private static boolean requested;
    private static boolean started;
    private static boolean startSilent;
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

    public static boolean canChooseCharacter() {
        return offline && !requested && !CardCrawlGame.isInARun()
                && CardCrawlGame.mainMenuScreen != null;
    }

    public static boolean hasMobileSearch() {
        return offline && connected && CommandExecutor.isInDungeon();
    }

    public static String characterLabel() {
        return startSilent ? "角色：猎人" : "角色：战士";
    }

    public static void changeCharacter() {
        if (canChooseCharacter()) startSilent = !startSilent;
    }

    public static void requestPlay() {
        if (!offline) return;
        if (loading && (link == null || link.isClosed() || "重新同步".equals(MobileAdvisor.message))) {
            if (link != null) link.close();
            cancelSelection();
            loading = connected = requested = started = false;
            browsing = false;
            link = null;
            readQueue.clear();
            MobileAdvisor.resetSession();
            MobileAdvisor.message="重新加载";
            return;
        }
        if (link == null || !connected || started) return;
        if (CardCrawlGame.isInARun() && !CommandExecutor.isInDungeon()) return;
        if (CommandExecutor.isInDungeon() && !supports(AbstractDungeon.player.chosenClass)) return;
        if (!CommandExecutor.isInDungeon() && hasSave()) {
            MobileAdvisor.message="请先续局";
            return;
        }
        System.out.println("[Apotheosis] Requested AI, in dungeon="+CommandExecutor.isInDungeon());
        requested=true;
        syncStarted=System.nanoTime();
        if (CommandExecutor.isInDungeon() && !GameStateListener.isWaitingForCommand()) {
            GameStateListener.setTimeout(2);
        }
        MobileAdvisor.message="同步中";
        mustSendGameState=true;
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

    private static boolean loading;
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
        if (!offline || !requested) return false;
        boolean open = MobileAdvisor.browsing();
        if (open != browsing) {
            browsing = open;
            System.out.println("[Apotheosis] " + (open ? "Pause for " : "Resume after view, screen=")
                    + AbstractDungeon.screen);
            if (!open) {
                syncStarted = System.nanoTime();
                if (!started || !selfsts.bridge.Advisor.autoplay) mustSendGameState = true;
            }
        }
        return open;
    }

    public void receivePreUpdate() {
        if (offline && !loading) {
            if (CardCrawlGame.mainMenuScreen == null && !CommandExecutor.isInDungeon()) return;
            loading=true;
            MobileAdvisor.message="加载中";
            try {
                link=LocalAI.start(MobileAdvisor::accept);
            } catch (java.io.IOException e) {
                System.err.println("[Apotheosis] "+e);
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
        if (offline && requested && "同步中".equals(MobileAdvisor.message)
                && System.nanoTime() - syncStarted > 180_000_000_000L) {
            MobileAdvisor.message = "重新同步";
        }
        if (!connected && link.ready) {
            MobileAdvisor.message = offline ? "开始托管" : null;
            connected = true;
            if (GameStateListener.isWaitingForCommand()) mustSendGameState = true;
        }
        if (offline && connected && !started) {
            if (!requested) {
                if (CommandExecutor.isInDungeon()) {
                    MobileAdvisor.message = supports(AbstractDungeon.player.chosenClass)
                            ? "接管本局" : "仅支持战士和猎人";
                } else if (CardCrawlGame.mainMenuScreen == null) {
                    MobileAdvisor.message = "已就绪";
                } else if (!"请先续局".equals(MobileAdvisor.message)) {
                    MobileAdvisor.message = "开始托管";
                }
                return;
            }
            if (GameStateListener.isWaitingForCommand()) mustSendGameState=true;
        }
        String command = readQueue.poll();
        if (command == null) command = link.poll();
        if (command != null) {
            if (offline && command.startsWith("@move ")) {
                int split = command.indexOf(' ', 6);
                if (split < 0 || !selfsts.bridge.Advisor.autoplay
                        || !LocalAI.currentSearchRevision(command.substring(6, split))) {
                    sendCommandError("apotheosis control changed");
                    return;
                }
                command = command.substring(split + 1);
            }
            if (command.startsWith("start ")) {
                if (CardCrawlGame.isInARun() || hasSave()) {
                    MobileAdvisor.message = "已有存档";
                    System.err.println("[Apotheosis] "+MobileAdvisor.message);
                    link.close();
                    return;
                }
                Settings.setFinalActAvailability();
                if (!offline && !Settings.isFinalActAvailable) {
                    MobileAdvisor.message = "未解锁";
                    System.err.println("[Apotheosis] "+MobileAdvisor.message);
                    link.close();
                    return;
                }
            }
            try {
                if (offline && !"state".equals(command)) System.out.println("[Apotheosis] Command "+command);
                boolean stateChanged = advanceTutorial(command) || CommandExecutor.executeCommand(command);
                if (offline && stateChanged && command.startsWith("choose ") && selfsts.bridge.Advisor.autoplay) {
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
        if (pauseForView()) return;
        if (pending != null) {
            if (!selfsts.bridge.Advisor.autoplay || link == null || !link.ready) cancelSelection();
            else if (pending.finished()) pending = null;
            else if (pending.waitingForCard()) return;
        }
        if(!mustSendGameState && GameStateListener.checkForMenuStateChange()) {
            mustSendGameState = true;
        }
        if(mustSendGameState) {
            publishOnGameStateChange();
            mustSendGameState = false;
        }
    }

    public void receivePostDungeonUpdate() {
        if (pauseForView()) return;
        if (pending != null && pending.waitingForCard() && selfsts.bridge.Advisor.autoplay) return;
        if (GameStateListener.checkForDungeonStateChange()) {
            mustSendGameState = true;
        }
        if(AbstractDungeon.getCurrRoom().isBattleOver) {
            GameStateListener.signalTurnEnd();
        }
    }

    private static void sendGameState() {
        if (link == null || !link.ready) return;
        if (offline && started && MobileAdvisor.browsing()) return;
        if (offline && !started) {
            if (!requested || !GameStateListener.isWaitingForCommand()) return;
            if (CommandExecutor.isInDungeon()) {
                if (!supports(AbstractDungeon.player.chosenClass)) {
                    requested=false;
                    MobileAdvisor.message="仅支持战士和猎人";
                    return;
                }
                selfsts.bridge.Advisor.autoplay=false;
            } else {
                selfsts.bridge.Advisor.autoplay=true;
            }
            if (!MobileAdvisor.syncSearchControl()) return;
            System.out.println("[Apotheosis] Starting session");
            started=true;
            syncStarted=System.nanoTime();
            MobileAdvisor.message="同步中";
        }
        String state = GameStateConverter.getCommunicationState();
        if (offline && !CommandExecutor.isInDungeon()) {
            JsonObject frame = new JsonParser().parse(state).getAsJsonObject();
            frame.addProperty("apotheosis_character", startSilent ? "silent" : "ironclad");
            state = frame.toString();
        } else if (offline && AbstractDungeon.getCurrRoom() != null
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
