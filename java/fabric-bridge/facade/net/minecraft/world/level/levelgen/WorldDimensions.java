// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.levelgen;

import com.mojang.serialization.Codec;
import com.mojang.serialization.Lifecycle;
import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.RecordCodecBuilder;
import java.util.Map;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.dimension.LevelStem;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.levelgen.WorldDimensions}.
 */
public record WorldDimensions(Map<ResourceKey<LevelStem>, LevelStem> dimensions) {
    public static final MapCodec<WorldDimensions> CODEC = RecordCodecBuilder.mapCodec(instance ->
            instance.group(
                    Codec.unboundedMap(
                            Codec.STRING.xmap(
                                    s -> ResourceKey.create(Registries.LEVEL_STEM, Identifier.parse(s)),
                                    k -> k.identifier().toString()),
                            MapCodec.unit(new LevelStem(null)).codec())
                            .fieldOf("dimensions")
                            .forGetter(WorldDimensions::dimensions))
                    .apply(instance, WorldDimensions::new));

    public Complete bake(Registry<LevelStem> registry) {
        return new Complete(Lifecycle.stable());
    }

    private static Lifecycle checkStability(ResourceKey<LevelStem> key, LevelStem stem) {
        return Lifecycle.stable();
    }

    public record Complete(Lifecycle lifecycle) {}
}
