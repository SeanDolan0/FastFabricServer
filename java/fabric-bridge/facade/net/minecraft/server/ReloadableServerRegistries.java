// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import java.util.Optional;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ReloadableServerRegistries}.
 */
public final class ReloadableServerRegistries {
    private ReloadableServerRegistries() {}

    public static List<RegistryDataLoader.RegistryData<?>> reload() {
        return RegistryDataLoader.RELOADABLE_REGISTRIES;
    }

    public static final class LoadResult {
        private final LayeredRegistryAccess<?> layers = new LayeredRegistryAccess<>(RegistryAccess.empty());
        private final HolderLookup.Provider lookup = new HolderLookup.Provider() {
            @Override
            public <T> Optional<HolderLookup.RegistryLookup<T>> lookup(
                    ResourceKey<? extends Registry<? extends T>> key) {
                return Optional.empty();
            }
        };

        public LoadResult() {}

        public LayeredRegistryAccess<?> layers() {
            return layers;
        }

        public HolderLookup.Provider lookupWithUpdatedTags() {
            return lookup;
        }
    }
}
