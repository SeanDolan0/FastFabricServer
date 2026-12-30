// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util.debug;

import net.minecraft.server.level.ServerLevel;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.debug.DebugValueSource}.
 */
public interface DebugValueSource {
    void registerDebugValues(ServerLevel level, Registration registration);

    @FunctionalInterface
    interface ValueGetter<T> {
        T get();
    }

    @FunctionalInterface
    interface Registration {
        <T> void register(DebugSubscription<T> subscription, ValueGetter<T> getter);
    }
}
