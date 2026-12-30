// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import net.minecraft.world.entity.Entity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ServerEntity}.
 */
public class ServerEntity {
    private final Entity entity;

    public ServerEntity(Entity entity) {
        this.entity = entity;
    }

    public Entity getEntity() {
        return entity;
    }

    public void addPairing(ServerPlayer player) {}

    public void removePairing(ServerPlayer player) {}
}
