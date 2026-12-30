// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item.component;

import net.minecraft.nbt.CompoundTag;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.component.CustomData}.
 */
public final class CustomData {
    public static final CustomData EMPTY = new CustomData(new CompoundTag());

    private final CompoundTag tag;

    private CustomData(CompoundTag tag) {
        this.tag = tag;
    }

    public static CustomData of(CompoundTag tag) {
        return new CustomData(tag.copy());
    }

    public CompoundTag copyTag() {
        return tag.copy();
    }

    public boolean isEmpty() {
        return tag.isEmpty();
    }
}
