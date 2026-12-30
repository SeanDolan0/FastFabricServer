// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.ProfiledReloadInstance}.
 */
public class ProfiledReloadInstance extends SimpleReloadInstance {
    protected ProfiledReloadInstance(CompletableFuture<Void> allDone) {
        super(allDone);
    }

    public static ReloadInstance of(
            ResourceManager resourceManager,
            List<PreparableReloadListener> listeners,
            Executor taskExecutor,
            Executor mainThreadExecutor,
            CompletableFuture<Void> initialTask) {
        return new ProfiledReloadInstance(
                SimpleReloadInstance.of(resourceManager, listeners, taskExecutor, mainThreadExecutor, initialTask)
                        .done()
                        .thenRun(() -> {}));
    }
}
