// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

import java.util.Objects;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.PlayerChatMessage}.
 */
public record PlayerChatMessage(Component unsignedContent) {
    public PlayerChatMessage(Component unsignedContent) {
        this.unsignedContent = unsignedContent == null ? Component.literal("") : unsignedContent;
    }

    public static PlayerChatMessage system(String content) {
        return new PlayerChatMessage(Component.literal(Objects.requireNonNullElse(content, "")));
    }

    public Component decoratedContent() {
        return unsignedContent;
    }

    public String signedContent() {
        return unsignedContent.getString();
    }
}
