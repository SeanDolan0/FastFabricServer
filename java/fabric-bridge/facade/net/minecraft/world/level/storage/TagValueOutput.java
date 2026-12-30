// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

import net.minecraft.nbt.CompoundTag;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.TagValueOutput}.
 */
public class TagValueOutput implements ValueOutput {
    private final CompoundTag output;

    public TagValueOutput() {
        this(new CompoundTag());
    }

    public TagValueOutput(CompoundTag output) {
        this.output = output == null ? new CompoundTag() : output;
    }

    public CompoundTag buildResult() {
        return output;
    }
}
