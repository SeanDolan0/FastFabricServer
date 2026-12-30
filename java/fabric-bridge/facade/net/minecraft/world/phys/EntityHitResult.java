// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.phys;

import net.minecraft.world.entity.Entity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.phys.EntityHitResult}.
 */
public class EntityHitResult {
    private final Entity entity;
    private final Vec3 location;

    public EntityHitResult(Entity entity) {
        this(entity, entity == null ? Vec3.ZERO : entity.position());
    }

    public EntityHitResult(Entity entity, Vec3 location) {
        this.entity = entity;
        this.location = location;
    }

    public Entity getEntity() {
        return entity;
    }

    public Vec3 getLocation() {
        return location;
    }
}
