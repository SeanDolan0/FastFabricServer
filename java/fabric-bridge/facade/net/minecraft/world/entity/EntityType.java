// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

import net.minecraft.world.level.Level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.EntityType}.
 */
public class EntityType<T extends Entity> {
    public EntityType() {}

    public T create(Level level, EntitySpawnRequest request) {
        return null;
    }
}
