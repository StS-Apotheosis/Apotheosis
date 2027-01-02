"""The game's own names for the engine's ids (``Venomology`` is the card players know as Alchemize), in the language being
played: read from the player's own ``desktop-1.0.jar`` (``localization/<language>/*.json``), where the game itself takes them
from. Nothing of it is kept or shipped: the texts are Mega Crit's.

The engine, and our mod's report of the game (`sts_bridge.stand`), know ids alone; CommunicationMod's messages carry the
displayed names beside them, and are not needed for a name with this.

Display only: a file or an entry that is missing gives the id itself, never an error.
"""

from __future__ import annotations

import json
import zipfile
import zlib
from functools import cached_property
from pathlib import Path

from .summary import english

# The card whose every upgrade counts in its name (J:cards/red/SearingBlow.java, upgrade): "Searing Blow+3".
COUNTED = "Searing Blow"
# Neow is no event in the game's files but a character (J:neow/NeowEvent.java).
NEOW = "Neow Event"


class Names:
    """``jar``: the game's (None: every name is its id). ``language``: the game's name for it, in lower case (``eng``, ``zhs``)."""

    def __init__(self, jar: Path | str | None, language: str = "eng"):
        self.jar, self.language = jar, language.lower()

    def _file(self, name: str) -> dict:
        if self.jar is None:
            return {}
        try:
            with zipfile.ZipFile(self.jar) as z:
                out = json.loads(z.read(f"localization/{self.language}/{name}.json").decode("utf-8-sig"))
            return out if isinstance(out, dict) else {}
        except (OSError, TypeError, KeyError, ValueError, RuntimeError, zipfile.BadZipFile, zlib.error):
            return {}

    @cached_property
    def _all(self) -> dict[str, dict]:
        return {k: self._file(k) for k in ("cards", "relics", "potions", "monsters", "events", "characters", "ui")}

    def ready(self) -> bool:
        """Whether the game's files were read: without them every name here is an id, and the message's own are better."""
        return all(self._all[k] for k in ("cards", "relics", "potions", "monsters"))

    def _name(self, kind: str, i: str) -> str:
        entry = self._all[kind].get(i)
        name = entry.get("NAME") if isinstance(entry, dict) else None
        return name if isinstance(name, str) and name else str(i)

    def card(self, i: str, upgrades: int = 0) -> str:
        return self._name("cards", i) + ("" if not upgrades else f"+{upgrades}" if i == COUNTED else "+")

    def relic(self, i: str) -> str:
        return self._name("relics", i)

    def potion(self, i: str) -> str:
        return self._name("potions", i)

    def monster(self, i: str) -> str:
        return self._name("monsters", i)

    def event(self, i: str) -> str:
        if i == NEOW:
            names = (self._all["characters"].get(NEOW) or {}).get("NAMES") or []
            return names[0] if names else "Neow"
        return self._name("events", i)

    def ui(self, key: str, n: int, default: str) -> str:
        """Text ``n`` of the game's own interface entry ``key`` ("RunHistoryPathNodes", 2: "Elite"), or ``default``."""
        texts = (self._all["ui"].get(key) or {}).get("TEXT") or []
        text = texts[n].strip() if n < len(texts) and isinstance(texts[n], str) else ""
        return text or default


# The panels' own words (`sts_bridge.summary`, `recent`), which the game has no text for, in the languages `gamedir.LANGUAGES` offers beside
# English: simplified and traditional Chinese, spelled as the game spells a word it has (Elite, Event, Skip, the keys, the acts).
WORDS: dict[str, tuple[str, str]] = {
    " ": ("", ""), ", ": ("、", "、"), ". ": ("。", "。"), ": ": ("：", "："),
    "Combat": ("战斗", "戰鬥"), "Elite": ("精英", "精英"), "Boss": ("Boss", "首領"), "Boss 2": ("Boss 2", "首領 2"), "Neow": ("涅奥", "涅奧"),
    "Event": ("事件", "事件"), "Rewards": ("奖励", "獎勵"), "Chest": ("宝箱", "寶箱"), "Campfire": ("休息处", "休息處"), "Shop": ("商店", "商店"),
    "Boss relic": ("Boss遗物", "首領遺物"), "Map": ("地图", "地圖"), "Victory": ("胜利", "勝利"), "Spire Heart": ("高塔之心", "高塔之心"),
    "Max HP {}": ("最大生命 {}", "最大生命 {}"), "Singing Bowl: Max HP +2": ("颂钵：最大生命 +2", "頌缽：最大生命 +2"),
    "Upgraded:": ("升级：", "升級："), "Added:": ("获得：", "獲得："), "Removed:": ("移除：", "移除："), "Relic:": ("遗物：", "遺物："),
    "Lost relic:": ("失去遗物：", "失去遺物："), "Potion:": ("药水：", "藥水："), "Key:": ("钥匙：", "鑰匙："),
    "Emerald": ("绿宝石", "綠寶石"), "Sapphire": ("蓝宝石", "藍寶石"), "Ruby": ("红宝石", "紅寶石"),
    " (instead of {})": ("（放弃{}）", "（放棄{}）"), "Potions used:": ("使用药水：", "使用藥水："), "Discarded:": ("丢弃：", "丟棄："),
    "Potions consumed:": ("消耗药水：", "消耗藥水："), "Offered:": ("可选：", "可選："), "Skipped:": ("跳过：", "略過："), "Skipped": ("跳过", "略過"),
    "Opened": ("已打开", "已打開"), "Left": ("离开", "離開"), "DIED": ("死亡", "死亡"), "Chest not opened": ("未打开宝箱", "未打開寶箱"),
    "Card reward skipped (cards not recorded)": ("跳过卡牌奖励（未记录）", "略過卡牌獎勵（未記錄）"), "{} cards flipped": ("翻开 {} 张牌", "翻開 {} 張牌"),
    "Spent {} gold": ("花费 {} 金币", "花費 {} 金幣"), "Bought:": ("购买：", "購買："), "Bought nothing": ("未购买", "未購買"),
    "The keys open the door": ("钥匙打开了大门", "鑰匙打開了大門"), "The Heart: the run is won": ("抵达心脏：胜利", "抵達心臟：勝利"),
    "The door stays shut (keys: {})": ("大门紧闭（钥匙：{}）", "大門緊閉（鑰匙：{}）"), "none": ("无", "無"),
    # The hints' and the advisor's (`sts_bridge.labels`, `advisor`).
    "End turn": ("结束回合", "結束回合"), "Discard {}": ("丢弃{}", "丟棄{}"), "Confirm": ("确认", "確認"), "Proceed": ("前进", "前進"), "Cancel": ("取消", "取消"),
    "Leave": ("离开", "離開"), "Skip": ("跳过", "略過"), "Take {}": ("选择{}", "選擇{}"), "Singing Bowl": ("颂钵", "頌缽"), "Flip a card": ("翻一张牌", "翻一張牌"),
    "Open the shop": ("进入商店", "進入商店"), "Open the chest": ("打开宝箱", "打開寶箱"), "Remove a card": ("移除一张牌", "移除一張牌"), "{} gold": ("{} 金币", "{} 金幣"),
    "Card reward": ("卡牌奖励", "卡牌獎勵"), "Emerald key": ("绿宝石钥匙", "綠寶石鑰匙"), "Sapphire key": ("蓝宝石钥匙", "藍寶石鑰匙"),
    "Monster": ("敌人", "敵人"), "Rest": ("休息处", "休息處"), "Unknown": ("问号", "問號"), "Treasure": ("财宝", "財寶"), "{} ({} from left)": ("{}（左起第 {}）", "{}（左起第 {}）"),
    "Lost track of the game": ("与游戏失去同步", "與遊戲失去同步"), "{}-card limit": ("上限 {} 张牌", "上限 {} 張牌"), "{}-card Heart limit": ("心脏战上限 {} 张牌", "心臟戰上限 {} 張牌"),
    "The network plays and suggests no more this run": ("AI 在本局中不再出牌或提示", "AI 在本局中不再出牌或提示"),
    "The bot cannot join this run: play on": ("AI 无法加入本局：请继续游戏", "AI 無法加入本局：請繼續遊戲"),
    "Joining the resumed run": ("正在加入已恢复的游戏", "正在加入已恢復的遊戲"), "The bot cannot read this screen yet ({})": ("AI 还无法识别当前画面（{}）", "AI 還無法識別目前畫面（{}）"),
    "Play it (P gives it to you): the bot takes over at the next decision it can read":
        ("请先手动游玩（按 P 接管）：到下一个可识别的选择时，AI 会接手", "請先手動遊玩（按 P 接管）：到下一個可識別的選擇時，AI 會接手"),
    "Waiting for the game to report its state, to follow it again": ("正在等待游戏报告状态，以便重新同步", "正在等待遊戲回報狀態，以便重新同步"),
    "Network: ": ("AI：", "AI："), "or ": ("或 ", "或 "), "   win {}": ("   胜率 {}", "   勝率 {}"),
    "Heart killed: the run is won": ("击败心脏：胜利", "擊敗心臟：勝利"), "Entered Act {} (heal)": ("进入第 {} 幕（回复生命）", "進入第 {} 幕（回復生命）"),
}


def words(language: str | None):
    """The panels' words in ``language``: a function from the English text (a template where it has ``{}``) to its own; a text it has none for,
    and every text in another language, stays English."""
    column = {"zhs": 0, "zht": 1}.get((language or "eng").lower())
    return english if column is None else lambda text: WORDS[text][column] if text in WORDS else text
