// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.flag;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.flag.FeatureFlag}.
 */
public final class FeatureFlag {
    final FeatureFlagUniverse universe;
    final long mask;

    FeatureFlag(FeatureFlagUniverse universe, int bit) {
        this.universe = universe;
        this.mask = 1L << bit;
    }

    record FeatureFlagUniverse(String id) {}
}
