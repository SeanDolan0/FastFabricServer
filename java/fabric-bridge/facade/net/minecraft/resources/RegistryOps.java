// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.mojang.serialization.DynamicOps;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.RegistryOps}.
 */
public class RegistryOps<T> {
    private final DynamicOps<T> delegate;

    public RegistryOps(DynamicOps<T> delegate) {
        this.delegate = delegate;
    }

    public DynamicOps<T> delegate() {
        return delegate;
    }
}
