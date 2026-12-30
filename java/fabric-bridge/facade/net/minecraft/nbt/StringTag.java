// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.StringTag}.
 */
public record StringTag(String value) implements Tag {
    public static StringTag valueOf(String value) {
        return new StringTag(value == null ? "" : value);
    }
}
