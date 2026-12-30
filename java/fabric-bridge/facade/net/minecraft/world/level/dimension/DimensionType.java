// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.dimension;

import net.minecraft.world.attribute.EnvironmentAttributeMap;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.dimension.DimensionType}.
 */
public class DimensionType {
    private EnvironmentAttributeMap attributes = EnvironmentAttributeMap.EMPTY;

    public DimensionType() {}

    public EnvironmentAttributeMap attributes() {
        return attributes;
    }
}
