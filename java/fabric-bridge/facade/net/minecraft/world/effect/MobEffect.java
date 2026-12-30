// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.effect;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.effect.MobEffect}.
 *
 * <p>{@code fabric-entity-events-v1}'s classtweaker injects {@code FabricMobEffect}
 * onto this class at load time inside KnotClassLoader.
 */
public class MobEffect {
    private final int color;

    public MobEffect(int color) {
        this.color = color;
    }

    public int getColor() {
        return color;
    }
}
