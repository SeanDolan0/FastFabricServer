// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.state.properties;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.state.properties.Property}.
 */
public abstract class Property<T extends Comparable<T>> {
    private final String name;
    private final Class<T> clazz;

    protected Property(String name, Class<T> clazz) {
        this.name = name;
        this.clazz = clazz;
    }

    public String getName() {
        return name;
    }

    public Class<T> getValueClass() {
        return clazz;
    }
}
