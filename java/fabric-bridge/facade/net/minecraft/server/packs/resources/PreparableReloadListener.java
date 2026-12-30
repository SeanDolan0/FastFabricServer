// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.IdentityHashMap;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.PreparableReloadListener}.
 */
@FunctionalInterface
public interface PreparableReloadListener {
    CompletableFuture<Void> reload(
            SharedState currentReload,
            Executor taskExecutor,
            PreparationBarrier preparationBarrier,
            Executor reloadExecutor);

    default void prepareSharedState(SharedState currentReload) {}

    default String getName() {
        return getClass().getSimpleName();
    }

    @FunctionalInterface
    interface PreparationBarrier {
        <T> CompletableFuture<T> wait(T backgroundResult);
    }

    final class StateKey<T> {}

    final class SharedState {
        private final ResourceManager manager;
        private final Map<StateKey<?>, Object> state = new IdentityHashMap<>();

        public SharedState(ResourceManager manager) {
            this.manager = manager;
        }

        public ResourceManager resourceManager() {
            return manager;
        }

        public <T> void set(StateKey<T> key, T value) {
            state.put(key, value);
        }

        @SuppressWarnings("unchecked")
        public <T> T get(StateKey<T> key) {
            return (T) state.get(key);
        }
    }
}
