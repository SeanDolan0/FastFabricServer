// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import net.minecraft.network.chat.Component;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.repository.PackSource}.
 */
public interface PackSource {
    PackSource DEFAULT = create(false);
    PackSource BUILT_IN = create(true);
    PackSource FEATURE = create(true);
    PackSource WORLD = create(true);
    PackSource SERVER = create(false);

    default Component decorate(Component component) {
        return component;
    }

    boolean shouldAddAutomatically();

    static PackSource create(boolean addAutomatically) {
        return () -> addAutomatically;
    }
}
