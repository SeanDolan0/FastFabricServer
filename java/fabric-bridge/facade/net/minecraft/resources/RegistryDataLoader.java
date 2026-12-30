// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.RegistryAccess;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.RegistryDataLoader}.
 */
public class RegistryDataLoader {
    public static final List<RegistryData<?>> WORLD_REGISTRIES = new ArrayList<>();
    public static final List<RegistryData<?>> DIMENSION_REGISTRIES = new ArrayList<>();
    public static final List<RegistryData<?>> RELOADABLE_REGISTRIES = new ArrayList<>();
    static final List<RegistryData<?>> SYNCHRONIZED_REGISTRIES = new ArrayList<>();

    private RegistryDataLoader() {}

    public static CompletableFuture<RegistryAccess.Frozen> load(
            ResourceManager resourceManager,
            List<?> registries,
            List<?> data,
            Executor executor) {
        return load((LoaderFactory) () -> {}, registries, data, executor);
    }

    public static CompletableFuture<RegistryAccess.Frozen> load(
            LoaderFactory factory,
            List<?> registries,
            List<?> data,
            Executor executor) {
        return CompletableFuture.supplyAsync(() -> lambda$load$0(registries, data, executor), executor)
                .thenCompose(f -> f);
    }

    private static CompletableFuture<RegistryAccess.Frozen> lambda$load$0(
            List<?> registries, List<?> data, Executor executor) {
        createContext(registries, data);
        return CompletableFuture.<Void>completedFuture(null)
                .thenApplyAsync(v -> RegistryAccess.empty(), executor);
    }

    private static HolderGetter.Provider createContext(List<?> a, List<?> b) {
        return null;
    }

    public interface LoaderFactory {
        void apply();
    }

    public record RegistryData<T>(ResourceKey<?> key) {}
}
