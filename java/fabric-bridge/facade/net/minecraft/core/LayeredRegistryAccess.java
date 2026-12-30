// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.LayeredRegistryAccess}.
 */
public class LayeredRegistryAccess<T> {
    private final RegistryAccess.Frozen composite;

    public LayeredRegistryAccess(RegistryAccess.Frozen composite) {
        this.composite = composite;
    }

    public RegistryAccess.Frozen compositeAccess() {
        return composite;
    }

    public RegistryAccess.Frozen getLayer(T layer) {
        return composite;
    }

    public RegistryAccess.Frozen getAccessForLoading(T layer) {
        return composite;
    }

    public List<T> getKeys() {
        return List.of();
    }
}
