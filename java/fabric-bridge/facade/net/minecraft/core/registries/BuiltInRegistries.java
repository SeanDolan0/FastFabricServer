// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.registries;

import net.minecraft.core.DefaultedRegistry;
import net.minecraft.core.MappedRegistry;
import net.minecraft.core.Registry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.item.Item;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.registries.BuiltInRegistries}.
 */
public class BuiltInRegistries {
    public static final ResourceKey<Registry<Object>> BLOCK_KEY =
            ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("block"));
    public static final ResourceKey<Registry<Object>> FLUID_KEY =
            ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("fluid"));
    public static final ResourceKey<Registry<Item>> ITEM_KEY =
            ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("item"));

    public static final DefaultedRegistry<Object> BLOCK =
            new DefaultedMappedRegistry<>(BLOCK_KEY, Identifier.withDefaultNamespace("air"));
    public static final DefaultedRegistry<Object> FLUID =
            new DefaultedMappedRegistry<>(FLUID_KEY, Identifier.withDefaultNamespace("empty"));
    public static final DefaultedRegistry<Item> ITEM =
            new DefaultedMappedRegistry<>(ITEM_KEY, Identifier.withDefaultNamespace("air"));

    private BuiltInRegistries() {}

    private static final class DefaultedMappedRegistry<T> extends MappedRegistry<T>
            implements DefaultedRegistry<T> {
        private final Identifier defaultKey;

        DefaultedMappedRegistry(ResourceKey<? extends Registry<T>> key, Identifier defaultKey) {
            super(key);
            this.defaultKey = defaultKey;
        }

        @Override
        public Identifier getDefaultKey() {
            return defaultKey;
        }
    }
}
