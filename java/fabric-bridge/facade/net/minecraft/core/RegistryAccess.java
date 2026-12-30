// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.RegistryAccess}.
 */
public interface RegistryAccess {
    interface Frozen extends RegistryAccess {}

    static Frozen empty() {
        return new Frozen() {};
    }
}
