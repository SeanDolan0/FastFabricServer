// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.inventory;

import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.inventory.MenuConstructor}.
 */
@FunctionalInterface
public interface MenuConstructor {
    AbstractContainerMenu createMenu(int containerId, Inventory playerInventory, Player player);
}
