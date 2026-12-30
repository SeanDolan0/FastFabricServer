// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.entity.player;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.entity.player.Inventory}.
 */
public class Inventory {
    public final Player player;

    public Inventory(Player player) {
        this.player = player;
    }
}
