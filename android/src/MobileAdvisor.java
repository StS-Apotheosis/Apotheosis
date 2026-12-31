package selfsts.bridge;

import basemod.BaseMod;
import basemod.interfaces.PostRenderSubscriber;
import basemod.interfaces.PreUpdateSubscriber;
import com.badlogic.gdx.Gdx;
import com.badlogic.gdx.graphics.Color;
import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.megacrit.cardcrawl.core.Settings;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon.CurrentScreen;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.ui.panels.TopPanel;
import com.megacrit.cardcrawl.helpers.FontHelper;
import com.megacrit.cardcrawl.helpers.ImageMaster;
import com.megacrit.cardcrawl.helpers.input.InputHelper;
import communicationmod.CommunicationMod;
import communicationmod.CommandExecutor;
import communicationmod.LocalAI;

public final class MobileAdvisor implements PostRenderSubscriber, PreUpdateSubscriber {
    public static volatile String message = "准备中";
    private static boolean expanded = true;
    private static boolean pressed;
    private static int lastButton = -1;
    private static long feedbackUntil;
    private static final float[] EDGES = {0f, .079f, .223f, .324f, .426f, .497f, .568f, .647f, .768f};
    private static CurrentScreen lastScreen;
    private static boolean showDetails = true;
    private static boolean screenLog, screenDeck;
    private static boolean mapPreview;
    private static boolean balanced = true;
    private static volatile boolean searching;

    // Proceed and the top bar both open a dismissible map above COMBAT_REWARD.
    // Only the latter is a preview. Keep the reward decision pending until Back.
    @SpirePatch(clz = TopPanel.class, method = "updateMapButtonLogic")
    public static class MapView {
        private static boolean wasOpen;

        public static void Prefix() {
            wasOpen = AbstractDungeon.screen == CurrentScreen.MAP;
        }

        public static void Postfix() {
            if (!wasOpen && AbstractDungeon.screen == CurrentScreen.MAP) mapPreview = true;
        }
    }

    public static void install() {
        BaseMod.subscribe(new HudOverlay());
        Advisor.initialize();
        Advisor.controlsShown = false;
        Advisor.delay = Advisor.macroDelay = 0.5f;
        BaseMod.subscribe(new Advisor());
        BaseMod.subscribe(new MobileAdvisor());
        System.out.println("[Apotheosis] Android 0.7.1 installed");
    }

    public static void accept(String json) {
        if (json.startsWith("{\"searching\":")) {
            JsonObject status = new JsonParser().parse(json).getAsJsonObject();
            searching = status.get("searching").getAsBoolean()
                    && LocalAI.currentSearchRevision(status.get("revision").getAsString());
            return;
        }
        if (HudOverlay.accept(json) && json.contains("\"adv\"") &&
                ("同步中".equals(message) || "重新同步".equals(message))) message=null;
    }

    public static void resetSession() {
        balanced = true;
        searching = false;
        HudOverlay.resetSession();
        Advisor.resetSession();
    }

    public static boolean browsing() {
        if (!CommandExecutor.isInDungeon() || !AbstractDungeon.isScreenUp) return false;
        switch (AbstractDungeon.screen) {
            case MASTER_DECK_VIEW:
            case GAME_DECK_VIEW:
            case DISCARD_VIEW:
            case EXHAUST_VIEW:
            case SETTINGS:
            case INPUT_SETTINGS:
                return true;
            case MAP:
                return mapPreview || AbstractDungeon.getCurrRoom().phase != AbstractRoom.RoomPhase.COMPLETE
                        || (AbstractDungeon.previousScreen != null &&
                            AbstractDungeon.previousScreen != CurrentScreen.COMBAT_REWARD);
            default:
                return false;
        }
    }

    // Per-screen switches let a player inspect the details, then automatically
    // free the next shop, map, reward or grid without losing combat preferences.
    private static boolean compact() {
        CurrentScreen screen = AbstractDungeon.isScreenUp ? AbstractDungeon.screen : CurrentScreen.NONE;
        if (screen != lastScreen) {
            lastScreen = screen;
            screenLog = screenDeck = false;
            showDetails = screen == CurrentScreen.NONE;
        }
        return screen != CurrentScreen.NONE;
    }

    static boolean marksVisible() { return expanded && !browsing(); }
    static boolean detailsVisible() { return showDetails; }
    static boolean logVisible() { return compact() ? screenLog : Advisor.logShown; }
    static boolean deckVisible() { return compact() ? screenDeck : Advisor.deckShown; }

    public static boolean syncSearchControl() {
        return LocalAI.setSearchMode(balanced ? "balanced" : "greedy", !Advisor.autoplay || browsing());
    }

    private static boolean hasLastButton() {
        return CommunicationMod.canChooseCharacter() || CommunicationMod.hasMobileSearch();
    }

    private static float left() { return Settings.WIDTH * (expanded ? (hasLastButton() ? .116f : .1765f) : .012f); }
    private static int buttons() { return expanded ? (hasLastButton() ? 8 : 7) : 1; }
    private static float y() { return Settings.HEIGHT * (expanded ? .844f : .745f); }
    private static float height() { return Settings.HEIGHT * .078f; }
    private static float edge(int i) { return left()+EDGES[i]*Settings.WIDTH; }

    static String label(int button) {
        switch (button) {
            case 0: return expanded ? "收起" : "展开";
            case 1: return browsing() ? "浏览暂停" : message != null ? message : (Advisor.autoplay ? "手动接管" : "恢复托管");
            case 2: return "日志";
            case 3: return "牌组";
            case 4: return "减速";
            case 5: return "加速";
            case 7:
                if (CommunicationMod.canChooseCharacter()) return CommunicationMod.characterLabel();
                return balanced ? (searching && Advisor.autoplay && !browsing() ? "均衡计算" : "均衡搜索") : "贪心";
            default: return showDetails ? "隐藏" : "详情";
        }
    }

    static void click(int button) {
        switch (button) {
            case 0: expanded=!expanded; break;
            case 1:
                if (browsing()) return;
                if (message != null) CommunicationMod.requestPlay();
                else {
                    Advisor.autoplay=!Advisor.autoplay;
                    searching = false;
                    if (CommunicationMod.hasMobileSearch()) syncSearchControl();
                    CommunicationMod.mustSendGameState=true;
                }
                break;
            case 2:
                if (compact()) screenLog = !screenLog;
                else Advisor.logShown = !Advisor.logShown;
                break;
            case 3:
                if (compact()) screenDeck = !screenDeck;
                else Advisor.deckShown = !Advisor.deckShown;
                break;
            case 4: Advisor.macroDelay=Advisor.delay=Advisor.slower(Advisor.delay); break;
            case 5: Advisor.macroDelay=Advisor.delay=Advisor.faster(Advisor.delay); break;
            case 6: showDetails = !showDetails; break;
            case 7:
                if (CommunicationMod.canChooseCharacter()) CommunicationMod.changeCharacter();
                else {
                    balanced = !balanced;
                    if (!syncSearchControl()) balanced = !balanced;
                    searching = false;
                }
                break;
            default: return;
        }
        lastButton=button;
        feedbackUntil=System.nanoTime()+1200000000L;
        System.out.println("[Apotheosis] button="+button+" label="+label(button)
                +" log="+logVisible()+" deck="+deckVisible()+" details="+showDetails+" delay="+Advisor.delay);
    }

    public void receivePreUpdate() {
        if (AbstractDungeon.screen != CurrentScreen.MAP) mapPreview = false;
        compact();
        if (Gdx.input==null || Gdx.graphics==null || !(Gdx.input.isTouched() || Gdx.input.justTouched())) {
            pressed=false;
            return;
        }
        if (pressed) return;
        pressed=true;
        float tx=Gdx.input.getX()*(float)Settings.WIDTH/Gdx.graphics.getWidth();
        float ty=Settings.HEIGHT*(1f-Gdx.input.getY()/(float)Gdx.graphics.getHeight());
        if (ty<y() || ty>y()+height()) return;
        for (int i=0;i<buttons();i++) {
            if (tx>=edge(i) && tx<edge(i+1)) {
                InputHelper.justClickedLeft=false;
                click(i);
                return;
            }
        }
    }

    public void receivePostRender(SpriteBatch batch) {
        if (FontHelper.tipHeaderFont==null || ImageMaster.WHITE_SQUARE_IMG==null) return;
        Color previous=batch.getColor().cpy();
        boolean flash=System.nanoTime()<feedbackUntil;
        for (int i=0;i<buttons();i++) {
            boolean on = (i==2 && logVisible()) || (i==3 && deckVisible()) || (i==6 && showDetails)
                    || (i==1 && message==null && !browsing() && Advisor.autoplay)
                    || (i==7 && CommunicationMod.hasMobileSearch() && balanced);
            float w=edge(i+1)-edge(i);
            if (flash && i==lastButton) batch.setColor(.55f,.34f,.08f,.98f);
            else if (on) batch.setColor(.035f,.32f,.29f,.96f);
            else batch.setColor(.05f,.09f,.14f,.94f);
            batch.draw(ImageMaster.WHITE_SQUARE_IMG,edge(i)+1,y(),w-2,height());
            batch.setColor(Color.WHITE);
            FontHelper.renderFontCentered(batch,FontHelper.tipHeaderFont,label(i),edge(i)+w/2,y()+height()/2,
                    i==1 ? Settings.GOLD_COLOR : Color.WHITE);
        }
        if (expanded && flash && (lastButton==4 || lastButton==5)) {
            FontHelper.renderFontCentered(batch,FontHelper.tipHeaderFont,Advisor.delayText(Advisor.delay),
                    edge(5),y()-height()/2,Settings.GOLD_COLOR);
        }
        batch.setColor(previous);
    }
}
