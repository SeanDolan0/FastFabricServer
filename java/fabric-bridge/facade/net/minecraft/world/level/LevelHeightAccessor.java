// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.LevelHeightAccessor}.
 */
public interface LevelHeightAccessor {
    int getHeight();

    int getMinY();
}
