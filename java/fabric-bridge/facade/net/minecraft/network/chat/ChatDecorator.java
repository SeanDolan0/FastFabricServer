// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

import net.minecraft.server.level.ServerPlayer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.ChatDecorator}.
 */
@FunctionalInterface
public interface ChatDecorator {
    ChatDecorator PLAIN = (player, message) -> message;

    Component decorate(ServerPlayer player, Component message);
}
