// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ReloadableServerRegistries}.
 */
public final class ReloadableServerRegistries {
    private ReloadableServerRegistries() {}

    public static CompletableFuture<LoadResult> reload(
            LayeredRegistryAccess<?> registries,
            List<Registry.PendingTags<?>> pendingTags,
            ResourceManager resourceManager,
            Executor executor) {
        HolderLookup.Provider loadingContextWithTags = new HolderLookup.Provider() {
            @Override
            public <T> Optional<HolderLookup.RegistryLookup<T>> lookup(
                    ResourceKey<? extends Registry<? extends T>> key) {
                return Optional.empty();
            }
        };
        return RegistryDataLoader.load(
                        resourceManager, List.of(), RegistryDataLoader.RELOADABLE_REGISTRIES, executor)
                .thenApply(frozen -> new LoadResult(loadingContextWithTags));
    }

    public static List<RegistryDataLoader.RegistryData<?>> reload() {
        return RegistryDataLoader.RELOADABLE_REGISTRIES;
    }

    public static final class LoadResult {
        private final LayeredRegistryAccess<?> layers = new LayeredRegistryAccess<>(RegistryAccess.empty());
        private final HolderLookup.Provider lookup;

        public LoadResult() {
            this(new HolderLookup.Provider() {
                @Override
                public <T> Optional<HolderLookup.RegistryLookup<T>> lookup(
                        ResourceKey<? extends Registry<? extends T>> key) {
                    return Optional.empty();
                }
            });
        }

        public LoadResult(HolderLookup.Provider lookup) {
            this.lookup = lookup;
        }

        public LayeredRegistryAccess<?> layers() {
            return layers;
        }

        public HolderLookup.Provider lookupWithUpdatedTags() {
            return lookup;
        }
    }
}
