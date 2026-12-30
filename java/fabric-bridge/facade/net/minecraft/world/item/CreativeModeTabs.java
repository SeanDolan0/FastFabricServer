// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.item;

import net.minecraft.core.Registry;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.item.CreativeModeTabs}.
 */
public class CreativeModeTabs {
    private static final ResourceKey<Registry<CreativeModeTab>> REGISTRY_KEY =
            Registries.createRegistryKey("creative_mode_tab");
    private static final ResourceKey<CreativeModeTab> BUILDING_BLOCKS = key("building_blocks");
    private static final ResourceKey<CreativeModeTab> COLORED_BLOCKS = key("colored_blocks");
    private static final ResourceKey<CreativeModeTab> NATURAL_BLOCKS = key("natural_blocks");
    private static final ResourceKey<CreativeModeTab> FUNCTIONAL_BLOCKS = key("functional_blocks");
    private static final ResourceKey<CreativeModeTab> REDSTONE_BLOCKS = key("redstone_blocks");
    private static final ResourceKey<CreativeModeTab> HOTBAR = key("hotbar");
    private static final ResourceKey<CreativeModeTab> SEARCH = key("search");
    private static final ResourceKey<CreativeModeTab> TOOLS_AND_UTILITIES = key("tools_and_utilities");
    private static final ResourceKey<CreativeModeTab> COMBAT = key("combat");
    private static final ResourceKey<CreativeModeTab> FOOD_AND_DRINKS = key("food_and_drinks");
    private static final ResourceKey<CreativeModeTab> INGREDIENTS = key("ingredients");
    private static final ResourceKey<CreativeModeTab> SPAWN_EGGS = key("spawn_eggs");
    private static final ResourceKey<CreativeModeTab> OP_BLOCKS = key("op_blocks");
    private static final ResourceKey<CreativeModeTab> INVENTORY = key("inventory");
    private static CreativeModeTab.ItemDisplayParameters CACHED_PARAMETERS;

    private CreativeModeTabs() {}

    public static void validate() {}

    public static void buildAllTabContents() {}

    private static ResourceKey<CreativeModeTab> key(String name) {
        return ResourceKey.create(REGISTRY_KEY, Identifier.withDefaultNamespace(name));
    }
}
