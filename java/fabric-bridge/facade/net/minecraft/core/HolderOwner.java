// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.HolderOwner}.
 */
public interface HolderOwner<T> {
    default boolean canSerializeIn(HolderOwner<T> owner) {
        return owner == this;
    }
}
