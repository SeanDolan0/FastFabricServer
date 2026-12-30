// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import com.mojang.brigadier.tree.CommandNode;
import java.lang.ScopedValue;
import java.util.function.Predicate;
import net.minecraft.server.permissions.PermissionSetSupplier;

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

    public static boolean canNodeRun(
            CommandNode<? extends PermissionSetSupplier> node, PermissionSetSupplier supplier) {
        throw new UnsupportedOperationException("Unsupported permission check predicate");
    }

    public static Predicate<PermissionSetSupplier> convertNodePermissionCheck(
            Predicate<? extends PermissionSetSupplier> predicate) {
        throw new UnsupportedOperationException("Unsupported permission check predicate");
    }
}
