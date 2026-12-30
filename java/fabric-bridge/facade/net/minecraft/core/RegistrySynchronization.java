// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import com.mojang.serialization.DynamicOps;
import java.util.HashSet;
import java.util.Set;
import java.util.function.BiConsumer;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.resources.ResourceKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.RegistrySynchronization}.
 */
public class RegistrySynchronization {
    private static final Set<ResourceKey<? extends Registry<?>>> NETWORKABLE_REGISTRIES = new HashSet<>();

    private RegistrySynchronization() {}

    @SuppressWarnings("unused")
    private static boolean lambda$ownedNetworkableRegistries$0(RegistryAccess.RegistryEntry<?> entry) {
        return NETWORKABLE_REGISTRIES.contains(entry.key());
    }

    @SuppressWarnings("unused")
    private static void lambda$packRegistry$0(
            Set<?> knownPacks,
            RegistryDataLoader.RegistryData<?> data,
            DynamicOps<?> ops,
            BiConsumer<?, ?> output,
            Registry<?> registry) {}
}
