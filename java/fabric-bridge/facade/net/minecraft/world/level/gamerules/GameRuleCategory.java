// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.gamerules;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.gamerules.GameRuleCategory}.
 */
public record GameRuleCategory(String id) {
    public static final GameRuleCategory PLAYER = new GameRuleCategory("player");
    public static final GameRuleCategory MOBS = new GameRuleCategory("mobs");
    public static final GameRuleCategory SPAWNING = new GameRuleCategory("spawning");
    public static final GameRuleCategory DROPS = new GameRuleCategory("drops");
    public static final GameRuleCategory UPDATES = new GameRuleCategory("updates");
    public static final GameRuleCategory CHAT = new GameRuleCategory("chat");
    public static final GameRuleCategory MISC = new GameRuleCategory("misc");
}
