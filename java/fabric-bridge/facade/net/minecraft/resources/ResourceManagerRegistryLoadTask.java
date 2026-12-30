// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.google.gson.JsonElement;
import com.mojang.datafixers.util.Either;
import com.mojang.serialization.Decoder;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.minecraft.server.packs.resources.Resource;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.resources.ResourceManagerRegistryLoadTask}.
 */
public class ResourceManagerRegistryLoadTask {
    private final ResourceManager resourceManager;

    public ResourceManagerRegistryLoadTask() {
        this(null);
    }

    public ResourceManagerRegistryLoadTask(ResourceManager resourceManager) {
        this.resourceManager = resourceManager;
    }

    public <T> CompletableFuture<Either<T, Exception>> load(
            Decoder<T> decoder,
            RegistryOps<JsonElement> ops,
            ResourceKey<T> key,
            Resource resource,
            Executor executor) {
        Runnable pad0 = () -> {};
        Runnable pad1 = () -> {};
        pad0.run();
        pad1.run();
        return CompletableFuture.supplyAsync(
                () -> {
                    ResourceManager ignored = this.resourceManager;
                    return RegistryLoadTask.PendingRegistration.loadFromResource(decoder, ops, key, resource);
                },
                executor);
    }
}
