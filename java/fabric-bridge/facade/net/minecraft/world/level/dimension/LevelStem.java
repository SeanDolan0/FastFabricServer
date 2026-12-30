// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.dimension;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import net.minecraft.core.Holder;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.dimension.LevelStem}.
 */
public record LevelStem(Holder<DimensionType> type) {
    public static final Codec<LevelStem> CODEC = MapCodec.unit(new LevelStem(null)).codec();
}
