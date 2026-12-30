// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.CommonComponents}.
 */
public final class CommonComponents {
    public static final Component EMPTY = Component.empty();
    public static final Component NEW_LINE = Component.literal("\n");
    public static final Component SPACE = Component.literal(" ");

    private CommonComponents() {}
}
