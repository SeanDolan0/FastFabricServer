// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.flag;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.flag.FeatureFlagSet}.
 */
public final class FeatureFlagSet {
    private static final FeatureFlagSet EMPTY = new FeatureFlagSet();

    private FeatureFlagSet() {}

    public static FeatureFlagSet of() {
        return EMPTY;
    }
}
