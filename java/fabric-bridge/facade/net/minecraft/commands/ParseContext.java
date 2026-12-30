// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands;

import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.ParseContext}.
 *
 * <p>{@code fabric-permission-api-v1}'s classtweaker injects {@code PermissionContextOwner}
 * onto this interface at load time inside KnotClassLoader.
 */
public interface ParseContext {
    default boolean allowsSelectors() {
        return true;
    }

    static ParseContext of(CommandSourceStack source) {
        return new ParseContext() {};
    }

    static ParseContext of(ServerPlayer player) {
        return new ParseContext() {};
    }
}
