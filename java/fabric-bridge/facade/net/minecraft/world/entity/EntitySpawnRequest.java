// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.EntitySpawnRequest}.
 */
public class EntitySpawnRequest {
    private final EntitySpawnReason reason;

    public EntitySpawnRequest(EntitySpawnReason reason) {
        this.reason = reason;
    }

    public EntitySpawnReason reason() {
        return reason;
    }
}
