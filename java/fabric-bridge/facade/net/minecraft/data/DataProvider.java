// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.data;

import it.unimi.dsi.fastutil.objects.Object2IntOpenHashMap;
import java.util.function.ToIntFunction;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.data.DataProvider}.
 */
public interface DataProvider {
    ToIntFunction<String> FIXED_ORDER_FIELDS = Util.make(new Object2IntOpenHashMap<>(), map -> {
        map.put("type", 0);
        map.put("id", 1);
    });

    String getName();

    final class Util {
        private Util() {}

        static <T> T make(T obj, java.util.function.Consumer<T> init) {
            init.accept(obj);
            return obj;
        }
    }
}
