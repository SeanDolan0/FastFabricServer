// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.ResourceManagerReloadListener}.
 */
@FunctionalInterface
public interface ResourceManagerReloadListener extends PreparableReloadListener {
    @Override
    default CompletableFuture<Void> reload(
            SharedState currentReload,
            Executor taskExecutor,
            PreparationBarrier preparationBarrier,
            Executor reloadExecutor) {
        ResourceManager manager = currentReload.resourceManager();
        return preparationBarrier.wait(null).thenRunAsync(() -> onResourceManagerReload(manager), reloadExecutor);
    }

    void onResourceManagerReload(ResourceManager resourceManager);
}
