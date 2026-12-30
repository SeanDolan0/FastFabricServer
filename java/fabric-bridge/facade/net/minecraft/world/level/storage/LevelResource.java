// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.LevelResource}.
 */
public record LevelResource(String id) {
    public static final LevelResource DATA = new LevelResource("data");
}
