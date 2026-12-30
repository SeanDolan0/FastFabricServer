// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.data.registries;

import java.util.List;
import net.minecraft.resources.RegistryDataLoader;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.data.registries.RegistriesDatapackGenerator}.
 */
public class RegistriesDatapackGenerator {
    public static List<RegistryDataLoader.RegistryData<?>> forWorldLayer() {
        return RegistryDataLoader.WORLD_REGISTRIES;
    }

    public static List<RegistryDataLoader.RegistryData<?>> forReloadableLayer() {
        return RegistryDataLoader.RELOADABLE_REGISTRIES;
    }
}
