// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.Level}.
 */
public abstract class Level implements LevelReader, LevelAccessor, CollisionGetter {
    private final ResourceKey<Level> dimension;
    private final boolean clientSide;

    protected Level(ResourceKey<Level> dimension, boolean clientSide) {
        this.dimension = dimension;
        this.clientSide = clientSide;
    }

    public ResourceKey<Level> dimension() {
        return dimension;
    }

    public Identifier dimensionIdentifier() {
        return dimension == null ? Identifier.withDefaultNamespace("overworld") : dimension.identifier();
    }

    public boolean isClientSide() {
        return clientSide;
    }

    public MinecraftServer getServer() {
        return null;
    }

    @Override
    public Holder<Biome> getBiome(int x, int y, int z) {
        return null;
    }

    @Override
    public int getHeight() {
        return 384;
    }

    @Override
    public int getMinY() {
        return -64;
    }

    public void broadcastEntityEvent(Entity entity, byte event) {}

    public BlockState getBlockState(BlockPos pos) {
        return new BlockState(new Block());
    }

    public boolean setBlockAndUpdate(BlockPos pos, BlockState state) {
        return true;
    }
}
