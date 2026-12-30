// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.ChatType}.
 */
public record ChatType() {
    public record Bound(Component name) {
        public Bound(Component name) {
            this.name = name == null ? Component.literal("") : name;
        }
    }
}
