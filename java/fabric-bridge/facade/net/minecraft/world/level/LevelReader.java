// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import net.minecraft.core.Holder;
import net.minecraft.world.level.biome.Biome;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.LevelReader}.
 */
public interface LevelReader extends BlockAndLightGetter {
    Holder<Biome> getBiome(int x, int y, int z);
}
