// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.BlockPos}.
 */
public class BlockPos {
    private final int x;
    private final int y;
    private final int z;

    public BlockPos(int x, int y, int z) {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public int getX() {
        return x;
    }

    public int getY() {
        return y;
    }

    public int getZ() {
        return z;
    }

    public BlockPos immutable() {
        return this;
    }

    public static BlockPos containing(Position pos) {
        return new BlockPos((int) Math.floor(pos.x()), (int) Math.floor(pos.y()), (int) Math.floor(pos.z()));
    }

    @Override
    public boolean equals(Object obj) {
        return obj instanceof BlockPos other && x == other.x && y == other.y && z == other.z;
    }

    @Override
    public int hashCode() {
        return (x * 31 + y) * 31 + z;
    }
}
