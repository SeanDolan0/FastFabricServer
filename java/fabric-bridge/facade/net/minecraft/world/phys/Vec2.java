// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.phys;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.phys.Vec2}.
 */
public class Vec2 {
    public static final Vec2 ZERO = new Vec2(0.0F, 0.0F);

    public final float x;
    public final float y;

    public Vec2(float x, float y) {
        this.x = x;
        this.y = y;
    }
}
