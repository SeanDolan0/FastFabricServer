// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import net.minecraft.core.WritableRegistry;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.RegistryLoadTask}.
 */
public class RegistryLoadTask<T> {
    final WritableRegistry<T> registry;

    public RegistryLoadTask(WritableRegistry<T> registry) {
        this.registry = registry;
    }
}
