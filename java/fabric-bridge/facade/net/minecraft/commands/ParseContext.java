// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.ParseContext}.
 */
public interface ParseContext {
    default boolean allowsSelectors() {
        return true;
    }

    static ParseContext of(CommandSourceStack source) {
        return new ParseContext() {};
    }
}
