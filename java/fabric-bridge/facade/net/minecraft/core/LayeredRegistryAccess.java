// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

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
}
