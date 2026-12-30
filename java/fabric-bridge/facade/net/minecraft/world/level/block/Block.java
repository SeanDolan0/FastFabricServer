// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.block.Block}.
 */
public class Block {
    private final String descriptionId;

    public Block() {
        this("block.minecraft.air");
    }

    public Block(String descriptionId) {
        this.descriptionId = descriptionId;
    }

    public String getDescriptionId() {
        return descriptionId;
    }
}
