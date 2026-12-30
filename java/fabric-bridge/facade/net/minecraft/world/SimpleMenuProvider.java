// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world;

import net.minecraft.network.chat.Component;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.MenuConstructor;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.SimpleMenuProvider}.
 */
public final class SimpleMenuProvider implements MenuProvider {
    private final MenuConstructor menuConstructor;
    private final Component title;

    public SimpleMenuProvider(MenuConstructor menuConstructor, Component title) {
        this.menuConstructor = menuConstructor;
        this.title = title;
    }

    @Override
    public Component getDisplayName() {
        return title;
    }

    @Override
    public AbstractContainerMenu createMenu(
            int containerId, Inventory playerInventory, Player player) {
        return menuConstructor.createMenu(containerId, playerInventory, player);
    }
}
