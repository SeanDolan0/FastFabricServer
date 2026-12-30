// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.google.gson.JsonElement;
import com.mojang.datafixers.util.Either;
import com.mojang.serialization.Decoder;
import net.minecraft.core.WritableRegistry;
import net.minecraft.server.packs.resources.Resource;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.RegistryLoadTask}.
 */
public class RegistryLoadTask<T> {
    final WritableRegistry<T> registry;

    public RegistryLoadTask(WritableRegistry<T> registry) {
        this.registry = registry;
    }

    public static final class PendingRegistration<T> {
        public PendingRegistration() {}

        public static <T> Either<T, Exception> loadFromResource(
                Decoder<T> decoder,
                RegistryOps<JsonElement> ops,
                ResourceKey<T> key,
                Resource resource) {
            return Either.right(new UnsupportedOperationException("No JSON resource loader in façade"));
        }
    }
}
