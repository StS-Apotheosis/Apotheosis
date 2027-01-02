package selfsts.bridge;

import basemod.ReflectionHacks;
import com.megacrit.cardcrawl.cards.AbstractCard;
import com.megacrit.cardcrawl.cards.CardGroup;
import com.megacrit.cardcrawl.dungeons.AbstractDungeon;
import com.megacrit.cardcrawl.dungeons.TheEnding;
import com.megacrit.cardcrawl.events.AbstractEvent;
import com.megacrit.cardcrawl.events.AbstractImageEvent;
import com.megacrit.cardcrawl.events.GenericEventDialog;
import com.megacrit.cardcrawl.events.RoomEventDialog;
import com.megacrit.cardcrawl.map.MapRoomNode;
import com.megacrit.cardcrawl.rooms.AbstractRoom;
import com.megacrit.cardcrawl.rooms.RestRoom;
import com.megacrit.cardcrawl.rooms.ShopRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoom;
import com.megacrit.cardcrawl.rooms.TreasureRoomBoss;
import com.megacrit.cardcrawl.screens.select.GridCardSelectScreen;
import com.megacrit.cardcrawl.shop.ShopScreen;
import com.megacrit.cardcrawl.shop.StorePotion;
import com.megacrit.cardcrawl.shop.StoreRelic;
import com.megacrit.cardcrawl.ui.buttons.LargeDialogOptionButton;
import java.util.ArrayList;
import java.util.List;

/**
 * What the game shows, and the things on it in the order the agent counts them: for the overlay's marks ({@link Advisor}) and this
 * mod's own message ({@link Say}). The rules are CommunicationMod's ({@code ChoiceScreenUtils}; MIT, Copyright (c) 2019
 * ForgottenArbiter), whose classes this mod no longer needs for them. Reads only; the game's thread, in a run.
 */
final class Shown {
  private Shown() {}

  enum Kind {
    EVENT, CHEST, SHOP_ROOM, REST, CARD_REWARD, COMBAT_REWARD, MAP, BOSS_REWARD, SHOP_SCREEN, GRID, HAND_SELECT, GAME_OVER, COMPLETE, NONE
  }

  static Kind kind() {
    AbstractRoom r = AbstractDungeon.getCurrRoom();
    if (!AbstractDungeon.isScreenUp) {
      if (r.phase == AbstractRoom.RoomPhase.EVENT || (r.event != null && r.phase == AbstractRoom.RoomPhase.COMPLETE)) {
        return Kind.EVENT;
      }
      if (r instanceof TreasureRoomBoss || r instanceof TreasureRoom) {
        return Kind.CHEST;
      }
      if (r instanceof ShopRoom) {
        return Kind.SHOP_ROOM;
      }
      if (r instanceof RestRoom) {
        return Kind.REST;
      }
      if (r.phase != AbstractRoom.RoomPhase.COMPLETE || !AbstractDungeon.actionManager.isEmpty() || AbstractDungeon.isFadingOut) {
        return Kind.NONE;
      }
      return r.event == null || (!(r.event instanceof AbstractImageEvent) && !r.event.hasFocus) ? Kind.COMPLETE : Kind.NONE;
    }
    switch (AbstractDungeon.screen) {
      case CARD_REWARD:
        return Kind.CARD_REWARD;
      case COMBAT_REWARD:
        return Kind.COMBAT_REWARD;
      case MAP:
        return Kind.MAP;
      case BOSS_REWARD:
        return Kind.BOSS_REWARD;
      case SHOP:
        return Kind.SHOP_SCREEN;
      case GRID:
        return Kind.GRID;
      case HAND_SELECT:
        return Kind.HAND_SELECT;
      case DEATH:
      case VICTORY:
      case UNLOCK:
      case NEOW_UNLOCK:
        return Kind.GAME_OVER;
      default:
        return Kind.NONE;
    }
  }

  /** An event's buttons while its dialog shows, the disabled ones among them. */
  static List<LargeDialogOptionButton> buttons() {
    AbstractEvent e = AbstractDungeon.getCurrRoom().event;
    if (e != null && (Boolean) ReflectionHacks.getPrivateStatic(GenericEventDialog.class, "show")) {
      return e.imageEventText.optionList;
    }
    if (e != null && e.roomEventText != null && (Boolean) ReflectionHacks.getPrivate(e.roomEventText, RoomEventDialog.class, "show")) {
      return RoomEventDialog.optionList;
    }
    return new ArrayList<>();
  }

  /** Those that can be pressed. */
  static ArrayList<LargeDialogOptionButton> activeButtons() {
    ArrayList<LargeDialogOptionButton> out = new ArrayList<>();
    for (LargeDialogOptionButton b : buttons()) {
      if (!b.isDisabled) {
        out.add(b);
      }
    }
    return out;
  }

  static boolean bossNext() {
    MapRoomNode at = AbstractDungeon.getCurrMapNode();
    return at != null && (at.y == 14 || (TheEnding.ID.equals(AbstractDungeon.id) && at.y == 2));
  }

  /** The rooms that can be entered next, in the map's order. */
  static ArrayList<MapRoomNode> nextRooms() {
    MapRoomNode at = AbstractDungeon.getCurrMapNode();
    ArrayList<MapRoomNode> out = new ArrayList<>();
    for (int y = 0; y < AbstractDungeon.map.size() && (AbstractDungeon.firstRoomChosen || y == 0); y++) {
      for (MapRoomNode n : AbstractDungeon.map.get(y)) {
        if (n.hasEdges() && (!AbstractDungeon.firstRoomChosen || (at != null && (at.isConnectedTo(n) || at.wingedIsConnectedTo(n))))) {
          out.add(n);
        }
      }
    }
    return out;
  }

  static ArrayList<AbstractCard> gridCards() {
    return ((CardGroup) ReflectionHacks.getPrivate(AbstractDungeon.gridSelectScreen, GridCardSelectScreen.class, "targetGroup")).group;
  }

  @SuppressWarnings("unchecked")
  private static <T> ArrayList<T> ware(String field) {
    return (ArrayList<T>) ReflectionHacks.getPrivate(AbstractDungeon.shopScreen, ShopScreen.class, field);
  }

  static ArrayList<AbstractCard> shopCards() {
    ArrayList<AbstractCard> out = new ArrayList<>(Shown.<AbstractCard>ware("coloredCards"));
    out.addAll(Shown.<AbstractCard>ware("colorlessCards"));
    return out;
  }

  static ArrayList<StoreRelic> shopRelics() {
    return ware("relics");
  }

  static ArrayList<StorePotion> shopPotions() {
    return ware("potions");
  }
}
