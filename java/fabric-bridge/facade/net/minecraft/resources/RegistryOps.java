// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.mojang.serialization.DynamicOps;
import net.minecraft.core.HolderGetter;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.RegistryOps}.
 */
public class RegistryOps<T> {
    private final DynamicOps<T> delegate;
    private final HolderGetter.Provider getterProvider;

    public RegistryOps(DynamicOps<T> delegate) {
        this(delegate, null);
    }

    public RegistryOps(DynamicOps<T> delegate, HolderGetter.Provider getterProvider) {
        this.delegate = delegate;
        this.getterProvider = getterProvider;
    }

    public DynamicOps<T> delegate() {
        return delegate;
    }

    public HolderGetter.Provider getterProvider() {
        return getterProvider;
    }
}
