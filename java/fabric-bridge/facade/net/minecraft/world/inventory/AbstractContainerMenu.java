// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.inventory;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.inventory.AbstractContainerMenu}.
 */
public abstract class AbstractContainerMenu {
    private final MenuType<?> menuType;
    public final int containerId;

    protected AbstractContainerMenu(MenuType<?> menuType, int containerId) {
        this.menuType = menuType;
        this.containerId = containerId;
    }

    public MenuType<?> getType() {
        return menuType;
    }
}
