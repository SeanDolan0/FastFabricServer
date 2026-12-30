// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.block.state.properties;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.block.state.properties.BooleanProperty}.
 */
public final class BooleanProperty extends Property<Boolean> {
    private BooleanProperty(String name) {
        super(name, Boolean.class);
    }

    public static BooleanProperty create(String name) {
        return new BooleanProperty(name);
    }
}
