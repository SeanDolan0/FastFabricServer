// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import net.minecraft.core.LayeredRegistryAccess;
import net.minecraft.core.RegistryAccess;
import net.minecraft.resources.RegistryDataLoader;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ReloadableServerRegistries}.
 */
public final class ReloadableServerRegistries {
    private ReloadableServerRegistries() {}

    public static List<RegistryDataLoader.RegistryData<?>> reload() {
        return RegistryDataLoader.RELOADABLE_REGISTRIES;
    }

    public static final class LoadResult {
        private final LayeredRegistryAccess<?> layers = new LayeredRegistryAccess<>(RegistryAccess.empty());

        public LoadResult() {}

        public LayeredRegistryAccess<?> layers() {
            return layers;
        }
    }
}
