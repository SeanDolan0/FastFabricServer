// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.execution;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.commands.execution.EntryAction}.
 */
@FunctionalInterface
public interface EntryAction<T> {
    void execute(ExecutionContext<T> context, Object frame);
}
