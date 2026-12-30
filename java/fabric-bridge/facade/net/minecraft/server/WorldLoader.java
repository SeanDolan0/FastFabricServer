// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.core.RegistryAccess;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.WorldLoader}.
 */
public class WorldLoader {
    private WorldLoader() {}

    @SuppressWarnings("unused")
    private static CompletableFuture<RegistryAccess.Frozen> lambda$load$0(
            ResourceManager resourceManager, List<?> a, List<?> b, Executor executor) {
        return RegistryDataLoader.load(resourceManager, a, b, executor);
    }
}
