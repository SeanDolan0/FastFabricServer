// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments;

import net.minecraft.advancements.predicates.MinMaxBounds;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.arguments.DoubleArgument}.
 */
public class DoubleArgument {
    private final MinMaxBounds.Bounds<Double> bounds;

    DoubleArgument(MinMaxBounds.Bounds<Double> bounds) {
        this.bounds = bounds;
    }

    public MinMaxBounds.Bounds<Double> bounds() {
        return bounds;
    }
}
