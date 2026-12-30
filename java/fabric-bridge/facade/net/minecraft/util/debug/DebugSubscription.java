// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util.debug;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.debug.DebugSubscription}.
 */
public class DebugSubscription<T> {
    private final String name;

    public DebugSubscription(String name) {
        this.name = name;
    }

    public String name() {
        return name;
    }
}
