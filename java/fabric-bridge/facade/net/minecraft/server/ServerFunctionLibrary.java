// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.server.packs.resources.PreparableReloadListener;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ServerFunctionLibrary}.
 */
public class ServerFunctionLibrary implements PreparableReloadListener {
    public ServerFunctionLibrary() {}

    @Override
    public CompletableFuture<Void> reload(
            SharedState currentReload,
            Executor taskExecutor,
            PreparationBarrier preparationBarrier,
            Executor reloadExecutor) {
        return preparationBarrier.wait(null);
    }
}
