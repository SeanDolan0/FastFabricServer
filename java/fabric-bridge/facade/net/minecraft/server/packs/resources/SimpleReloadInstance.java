// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.SimpleReloadInstance}.
 */
public class SimpleReloadInstance implements ReloadInstance {
    private final CompletableFuture<Void> allDone;

    protected SimpleReloadInstance(CompletableFuture<Void> allDone) {
        this.allDone = allDone;
    }

    public static ReloadInstance of(
            ResourceManager resourceManager,
            List<PreparableReloadListener> listeners,
            Executor taskExecutor,
            Executor mainThreadExecutor,
            CompletableFuture<Void> initialTask) {
        PreparableReloadListener.SharedState state = new PreparableReloadListener.SharedState(resourceManager);
        PreparableReloadListener.PreparationBarrier barrier = CompletableFuture::completedFuture;
        CompletableFuture<Void> chain = initialTask;
        for (PreparableReloadListener listener : listeners) {
            listener.prepareSharedState(state);
            chain = chain.thenCompose(ignored -> listener.reload(state, taskExecutor, barrier, mainThreadExecutor));
        }
        return new SimpleReloadInstance(chain);
    }

    public static ReloadInstance create(
            ResourceManager resourceManager,
            List<PreparableReloadListener> listeners,
            Executor taskExecutor,
            Executor mainThreadExecutor,
            CompletableFuture<Void> initialTask,
            boolean enableProfiling) {
        if (enableProfiling) {
            return ProfiledReloadInstance.of(
                    resourceManager, listeners, taskExecutor, mainThreadExecutor, initialTask);
        }
        return of(resourceManager, listeners, taskExecutor, mainThreadExecutor, initialTask);
    }

    @Override
    public CompletableFuture<?> done() {
        return allDone;
    }

    @Override
    public float getActualProgress() {
        return allDone.isDone() ? 1.0F : 0.0F;
    }
}
