// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.commands;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.gamerules.GameRuleTypeVisitor;
import net.minecraft.world.level.gamerules.GameRules;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.commands.GameRuleCommand}.
 *
 * <p>Anonymous class slot 1 captures {@code val$base} to match {@code GameRuleCommandVisitorMixin}.
 */
public class GameRuleCommand {
    public static void register(CommandDispatcher<CommandSourceStack> dispatcher, GameRules rules) {
        LiteralArgumentBuilder<CommandSourceStack> base = LiteralArgumentBuilder.literal("gamerule");
        rules.visitGameRuleTypes(new GameRuleTypeVisitor() {
            @Override
            public <T> void visit(GameRule<T> gameRule) {
                base.then(LiteralArgumentBuilder.literal(gameRule.toString()));
            }
        });
        dispatcher.register(base);
    }

    private static <T> int queryRule(CommandSourceStack source, GameRule<T> gameRule) {
        return 1;
    }
}
