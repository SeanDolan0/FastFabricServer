// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.RegistryLayer}.
 */
public enum RegistryLayer {
    STATIC,
    WORLD,
    DIMENSIONS,
    RELOADABLE;

    public static final List<RegistryLayer> VALUES = List.of(values());
}
