// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import net.minecraft.core.Holder;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.biome.Biome;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.Level}.
 */
public abstract class Level implements LevelReader {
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
}
