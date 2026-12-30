// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

import net.minecraft.nbt.CompoundTag;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.TagValueInput}.
 */
public class TagValueInput implements ValueInput {
    private final CompoundTag input;

    public TagValueInput(CompoundTag input) {
        this.input = input == null ? new CompoundTag() : input;
    }

    public CompoundTag input() {
        return input;
    }
}
