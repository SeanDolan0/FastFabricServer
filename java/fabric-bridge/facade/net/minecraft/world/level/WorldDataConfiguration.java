// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

import net.minecraft.world.flag.FeatureFlagSet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.WorldDataConfiguration}.
 */
public record WorldDataConfiguration(DataPackConfig dataPacks, FeatureFlagSet enabledFeatures) {
    public static final WorldDataConfiguration DEFAULT =
            new WorldDataConfiguration(DataPackConfig.DEFAULT, FeatureFlagSet.of());
}
