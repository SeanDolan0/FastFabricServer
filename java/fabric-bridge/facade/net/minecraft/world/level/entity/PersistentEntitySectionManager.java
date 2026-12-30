// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.entity;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.entity.PersistentEntitySectionManager}.
 */
public class PersistentEntitySectionManager<T extends EntityAccess> {
    public PersistentEntitySectionManager() {}

    private boolean addEntity(T entity, boolean worldGenSpawned) {
        return true;
    }
}
