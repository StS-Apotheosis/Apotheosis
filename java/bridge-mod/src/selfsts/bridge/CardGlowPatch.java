package selfsts.bridge;

import com.badlogic.gdx.graphics.g2d.SpriteBatch;
import com.evacipated.cardcrawl.modthespire.lib.SpirePatch;
import com.megacrit.cardcrawl.cards.AbstractCard;

/**
 * The advisor's glow behind a recommended card (version 13; {@link Advisor#cardGlow}): drawn where the game draws a
 * card's own glow, before its image (J:cards/AbstractCard.java:1115-1140, {@code renderCard} calls {@code renderGlow}
 * first), so it shows as a rim around the card wherever the card is drawn: the hand, a card reward, a grid, the shop.
 *
 * <p>Render-only: a prefix that draws and restores the batch's colour and blend function; the card is only read.
 */
@SpirePatch(clz = AbstractCard.class, method = "renderGlow")
public class CardGlowPatch {
  public static void Prefix(AbstractCard __instance, SpriteBatch sb) {
    Advisor.cardGlow(__instance, sb);
  }
}
