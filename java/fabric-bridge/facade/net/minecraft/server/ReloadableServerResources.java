// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.commands.Commands;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.RegistryAccess;
import net.minecraft.server.packs.resources.PreparableReloadListener;
import net.minecraft.server.packs.resources.ReloadInstance;
import net.minecraft.server.packs.resources.ResourceManager;
import net.minecraft.server.packs.resources.SimpleReloadInstance;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.flag.FeatureFlagSet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ReloadableServerResources}.
 */
public class ReloadableServerResources {
    private final RegistryAccess.Frozen layeredRegistries;

    public ReloadableServerResources(
            ReloadableServerRegistries.LoadResult loadResult,
            FeatureFlagSet enabledFeatures,
            Commands.CommandSelection commandSelection,
            List<?> functionLibrary,
            PermissionSet permissionSet,
            List<?> pendingTags) {
        this.layeredRegistries = RegistryAccess.empty();
    }

    public RegistryAccess.Frozen fullRegistries() {
        return layeredRegistries;
    }

    public List<PreparableReloadListener> listeners() {
        return List.of();
    }

    public void updateComponentsAndStaticRegistryTags() {}

    public static CompletableFuture<ReloadableServerResources> loadResources(
            ResourceManager resourceManager,
            LayeredRegistryAccess<?> registries,
            List<?> pendingTags,
            FeatureFlagSet enabledFeatures,
            Commands.CommandSelection commandSelection,
            PermissionSet permissionSet,
            Executor backgroundExecutor,
            Executor gameExecutor) {
        Runnable noop0 = () -> {};
        Runnable noop1 = () -> {};
        noop0.run();
        noop1.run();
        return CompletableFuture.completedFuture(new ReloadableServerRegistries.LoadResult())
                .thenCompose(loadResult -> {
                    ReloadableServerResources result = new ReloadableServerResources(
                            loadResult,
                            enabledFeatures,
                            commandSelection,
                            List.of(),
                            permissionSet,
                            pendingTags);
                    ReloadInstance reload = SimpleReloadInstance.create(
                            resourceManager,
                            result.listeners(),
                            backgroundExecutor,
                            gameExecutor,
                            CompletableFuture.completedFuture(null),
                            false);
                    return reload.done().thenApply(v -> result);
                });
    }
}
