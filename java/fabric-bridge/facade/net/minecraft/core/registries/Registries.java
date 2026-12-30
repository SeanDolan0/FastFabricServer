// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.registries;

import net.minecraft.core.Registry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.registries.Registries}.
 */
public class Registries {
    public static final ResourceKey<Registry<Object>> BIOME = createRegistryKey("worldgen/biome");
    public static final ResourceKey<Registry<Object>> ENCHANTMENT = createRegistryKey("enchantment");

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
