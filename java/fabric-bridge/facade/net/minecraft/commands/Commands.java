// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import com.mojang.brigadier.CommandDispatcher;
import com.mojang.brigadier.arguments.ArgumentType;
import com.mojang.brigadier.builder.LiteralArgumentBuilder;
import com.mojang.brigadier.builder.RequiredArgumentBuilder;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.Commands}.
 */
public class Commands {
    private final CommandDispatcher<CommandSourceStack> dispatcher = new CommandDispatcher<>();
    private final CommandSelection selection;
    private final CommandBuildContext buildContext;

    public Commands(CommandSelection selection) {
        this(selection, CommandBuildContext.simple());
    }

    public Commands(CommandSelection selection, CommandBuildContext buildContext) {
        this.selection = selection;
        this.buildContext = buildContext;
        registerVanillaCommands(dispatcher, selection, buildContext);
    }

    public static void registerVanillaCommands(
            CommandDispatcher<CommandSourceStack> dispatcher,
            CommandSelection selection,
            CommandBuildContext buildContext) {
        // Intentionally minimal; Fabric's CommandsMixin injects CommandRegistrationCallback at RETURN.
    }

    public CommandDispatcher<CommandSourceStack> getDispatcher() {
        return dispatcher;
    }

    public CommandSelection getSelection() {
        return selection;
    }

    public CommandBuildContext getBuildContext() {
        return buildContext;
    }

    public static LiteralArgumentBuilder<CommandSourceStack> literal(String name) {
        return LiteralArgumentBuilder.literal(name);
    }

    public static <T> RequiredArgumentBuilder<CommandSourceStack, T> argument(
            String name, ArgumentType<T> type) {
        return RequiredArgumentBuilder.argument(name, type);
    }

    public enum CommandSelection {
        ALL(true, true),
        DEDICATED(false, true),
        INTEGRATED(true, false);

        final boolean includeIntegrated;
        final boolean includeDedicated;

        CommandSelection(boolean includeIntegrated, boolean includeDedicated) {
            this.includeIntegrated = includeIntegrated;
            this.includeDedicated = includeDedicated;
        }
    }
}
