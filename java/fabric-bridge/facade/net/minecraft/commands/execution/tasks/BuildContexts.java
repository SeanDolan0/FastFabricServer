// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.execution.tasks;

import com.mojang.brigadier.context.ContextChain;
import net.minecraft.commands.ExecutionCommandSource;
import net.minecraft.commands.execution.EntryAction;
import net.minecraft.commands.execution.ExecutionContext;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.commands.execution.tasks.BuildContexts}.
 */
public class BuildContexts<T extends ExecutionCommandSource<T>> implements EntryAction<T> {
    private final String commandInput;
    private final ContextChain<T> command;

    public BuildContexts(String commandInput, ContextChain<T> command) {
        this.commandInput = commandInput;
        this.command = command;
    }

    public String commandInput() {
        return commandInput;
    }

    public ContextChain<T> command() {
        return command;
    }

    @Override
    public void execute(ExecutionContext<T> context, Object frame) {}

    public static class TopLevel<T extends ExecutionCommandSource<T>> extends BuildContexts<T> {
        public TopLevel(String commandInput, ContextChain<T> command) {
            super(commandInput, command);
        }
    }

    public static class Unbound<T extends ExecutionCommandSource<T>> extends BuildContexts<T> {
        public Unbound(String commandInput, ContextChain<T> command) {
            super(commandInput, command);
        }
    }
}
