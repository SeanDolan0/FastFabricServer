// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import java.lang.ScopedValue;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.CommandBox}.
 */
public class CommandBox<C extends ParseContext> {
    private static final ScopedValue<ParseContext> CURRENT_CONTEXT = ScopedValue.newInstance();

    protected static <T> T runWithParseContext(
            ScopedValue.CallableOp<T, RuntimeException> op, ParseContext context) {
        return ScopedValue.where(CURRENT_CONTEXT, context).call(op);
    }

    protected static void runWithParseContext(Runnable runnable, ParseContext context) {
        ScopedValue.where(CURRENT_CONTEXT, context).run(runnable);
    }
}
