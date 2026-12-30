// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.phys;

import net.minecraft.core.Position;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.phys.Vec3}.
 */
public class Vec3 implements Position {
    public static final Vec3 ZERO = new Vec3(0.0, 0.0, 0.0);

    public final double x;
    public final double y;
    public final double z;

    public Vec3(double x, double y, double z) {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    @Override
    public double x() {
        return x;
    }

    @Override
    public double y() {
        return y;
    }

    @Override
    public double z() {
        return z;
    }
}
