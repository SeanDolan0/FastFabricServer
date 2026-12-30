// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.player;

import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.entity.LivingEntity;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.player.Player}.
 */
public class Player extends LivingEntity {
    public Player() {}

    public PermissionSet permissions() {
        return PermissionSet.NO_PERMISSIONS;
    }
}
