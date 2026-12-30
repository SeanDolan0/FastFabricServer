// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.inventory;

import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.flag.FeatureFlagSet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.inventory.MenuType}.
 */
public class MenuType<T extends AbstractContainerMenu> {
    private final MenuSupplier<T> constructor;
    private final FeatureFlagSet requiredFeatures;

    MenuType(MenuSupplier<T> constructor, FeatureFlagSet requiredFeatures) {
        this.constructor = constructor;
        this.requiredFeatures = requiredFeatures;
    }

    public T create(int containerId, Inventory playerInventory) {
        return constructor.create(containerId, playerInventory);
    }

    public FeatureFlagSet requiredFeatures() {
        return requiredFeatures;
    }

    interface MenuSupplier<T extends AbstractContainerMenu> {
        T create(int containerId, Inventory playerInventory);
    }
}
