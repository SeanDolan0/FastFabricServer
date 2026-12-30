// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.entity;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.entity.BlockEntity}.
 */
public class BlockEntity {
    private boolean removed;

    public BlockEntity() {}

    public void setRemoved() {
        this.removed = true;
    }

    public boolean isRemoved() {
        return removed;
    }
}
