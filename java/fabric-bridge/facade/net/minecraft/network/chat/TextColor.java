// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.TextColor}.
 */
public final class TextColor {
    public static final TextColor GREEN = new TextColor(0x55FF55);
    public static final TextColor GOLD = new TextColor(0xFFAA00);
    public static final TextColor RED = new TextColor(0xFF5555);
    public static final TextColor YELLOW = new TextColor(0xFFFF55);
    public static final TextColor WHITE = new TextColor(0xFFFFFF);
    public static final TextColor GRAY = new TextColor(0xAAAAAA);

    private final int value;

    private TextColor(int value) {
        this.value = value;
    }

    public static TextColor fromRgb(int rgb) {
        return new TextColor(rgb & 0xFFFFFF);
    }

    public int getValue() {
        return value;
    }
}
