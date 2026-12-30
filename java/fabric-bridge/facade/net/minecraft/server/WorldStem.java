// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.RegistryAccess;
import net.minecraft.server.packs.resources.CloseableResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.WorldStem}.
 */
public record WorldStem(LayeredRegistryAccess<?> registries, CloseableResourceManager resourceManager) {
    public WorldStem() {
        this(new LayeredRegistryAccess<>(RegistryAccess.empty()), new CloseableResourceManager() {
            @Override
            public void close() {}
        });
    }

    public WorldStem(LayeredRegistryAccess<?> registries) {
        this(registries, new CloseableResourceManager() {
            @Override
            public void close() {}
        });
    }
}
