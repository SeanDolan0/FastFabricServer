// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.registries;

import net.minecraft.advancements.Advancement;
import net.minecraft.core.Registry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.dimension.LevelStem;
import net.minecraft.world.level.storage.loot.LootTable;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.registries.Registries}.
 */
public class Registries {
    public static final ResourceKey<Registry<Advancement>> ADVANCEMENT = createRegistryKey("advancement");
    public static final ResourceKey<Registry<Object>> BIOME = createRegistryKey("worldgen/biome");
    public static final ResourceKey<Registry<DimensionType>> DIMENSION_TYPE = createRegistryKey("dimension_type");
    public static final ResourceKey<Registry<Object>> ENCHANTMENT = createRegistryKey("enchantment");
    public static final ResourceKey<Registry<Item>> ITEM = createRegistryKey("item");
    public static final ResourceKey<Registry<LevelStem>> LEVEL_STEM = createRegistryKey("dimension");
    public static final ResourceKey<Registry<LootTable>> LOOT_TABLE = createRegistryKey("loot_table");

    private Registries() {}

    public static <T> ResourceKey<Registry<T>> createRegistryKey(String path) {
        return ResourceKey.createRegistryKey(Identifier.withDefaultNamespace(path));
    }

    public static String elementsDirPath(ResourceKey<? extends Registry<?>> key) {
        return key.identifier().getPath();
    }

    public static String tagsDirPath(ResourceKey<? extends Registry<?>> key) {
        return "tags/" + key.identifier().getPath();
    }
}
