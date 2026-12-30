// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.gamerules;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.gamerules.GameRuleTypeVisitor}.
 */
public interface GameRuleTypeVisitor {
    default <T> void visit(GameRule<T> gameRule) {}

    default void visitBoolean(GameRule<Boolean> gameRule) {}

    default void visitInteger(GameRule<Integer> gameRule) {}
}
