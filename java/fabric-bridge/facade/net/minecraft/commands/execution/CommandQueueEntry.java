// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.execution;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.commands.execution.CommandQueueEntry}.
 */
public record CommandQueueEntry<T>(Object frame, EntryAction<T> action) {
    public void execute(ExecutionContext<T> context) {
        action.execute(context, frame);
    }
}
