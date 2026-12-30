// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.phys;

import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.phys.BlockHitResult}.
 */
public class BlockHitResult {
    private final Vec3 location;
    private final Direction direction;
    private final BlockPos blockPos;
    private final boolean miss;

    public BlockHitResult(Vec3 location, Direction direction, BlockPos blockPos, boolean inside) {
        this(false, location, direction, blockPos, inside);
    }

    private BlockHitResult(
            boolean miss, Vec3 location, Direction direction, BlockPos blockPos, boolean inside) {
        this.miss = miss;
        this.location = location;
        this.direction = direction;
        this.blockPos = blockPos;
    }

    public static BlockHitResult miss(Vec3 location, Direction direction, BlockPos blockPos) {
        return new BlockHitResult(true, location, direction, blockPos, false);
    }

    public Vec3 getLocation() {
        return location;
    }

    public Direction getDirection() {
        return direction;
    }

    public BlockPos getBlockPos() {
        return blockPos;
    }

    public boolean isMiss() {
        return miss;
    }
}
