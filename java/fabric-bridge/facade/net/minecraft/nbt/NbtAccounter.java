// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.NbtAccounter}.
 */
public final class NbtAccounter {
    private NbtAccounter() {}

    public static NbtAccounter unlimitedHeap() {
        return new NbtAccounter();
    }
}
