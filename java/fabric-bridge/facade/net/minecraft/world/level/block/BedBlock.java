// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block;

import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.level.BlockGetter;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.block.BedBlock}.
 */
public class BedBlock extends AbstractBedBlock {
    public BedBlock() {
        super("block.minecraft.bed");
    }

    public static Direction getBedOrientation(BlockGetter level, BlockPos pos) {
        return Direction.NORTH;
    }
}
