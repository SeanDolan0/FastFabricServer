// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage.loot.providers.number.ints;

import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.storage.loot.providers.number.ints.ContextIntProviders}.
 */
public final class ContextIntProviders {
    private ContextIntProviders() {}

    static ContextIntProvider compostable(HolderGetter<?> getter, int value) {
        return new ContextIntProvider() {};
    }

    static ContextIntProvider cooking(
            HolderGetter<?> getter,
            Holder.Reference<?> a,
            Holder.Reference<?> b,
            int value) {
        return new ContextIntProvider() {};
    }
}
