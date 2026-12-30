// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.flag;

import com.mojang.serialization.Codec;
import com.mojang.serialization.MapCodec;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.flag.FeatureFlagRegistry}.
 */
public class FeatureFlagRegistry {
    private final Map<Identifier, FeatureFlag> names;

    public FeatureFlagRegistry(Map<Identifier, FeatureFlag> names) {
        this.names = Collections.unmodifiableMap(new LinkedHashMap<>(names));
    }

    public Map<Identifier, FeatureFlag> names() {
        return names;
    }

    public FeatureFlagSet allFlags() {
        return FeatureFlagSet.of();
    }

    public Codec<FeatureFlagSet> codec() {
        return MapCodec.unit(FeatureFlagSet.of()).codec();
    }
}
