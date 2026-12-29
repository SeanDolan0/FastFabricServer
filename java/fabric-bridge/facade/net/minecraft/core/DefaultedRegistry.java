// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.DefaultedRegistry}.
 */
public interface DefaultedRegistry<T> extends Registry<T> {
    Identifier getDefaultKey();
}
