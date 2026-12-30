// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.CollisionGetter}.
 */
public interface CollisionGetter extends BlockGetter {
    default BlockState getBlockState(BlockPos pos) {
        return new BlockState(new Block());
    }
}
