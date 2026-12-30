// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world;

import net.minecraft.network.chat.Component;
import net.minecraft.world.inventory.MenuConstructor;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.MenuProvider}.
 *
 * <p>{@code fabric-menu-api-v1}'s classtweaker injects {@code FabricMenuProvider} onto this
 * interface at load time inside KnotClassLoader.
 */
public interface MenuProvider extends MenuConstructor {
    Component getDisplayName();
}
