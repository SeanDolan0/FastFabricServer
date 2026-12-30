// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.RegistryAccess;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.WorldStem}.
 */
public record WorldStem(LayeredRegistryAccess<?> registries) {
    public WorldStem() {
        this(new LayeredRegistryAccess<>(RegistryAccess.empty()));
    }
}
