// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

import java.util.function.Function;
import java.util.function.Supplier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.Optionull}.
 */
public final class Optionull {
    private Optionull() {}

    public static <T> T firstOrDefault(Iterable<T> iterable, T defaultValue) {
        if (iterable == null) {
            return defaultValue;
        }
        var it = iterable.iterator();
        return it.hasNext() ? it.next() : defaultValue;
    }

    public static <T, R> R map(T value, Function<T, R> mapper) {
        return value == null ? null : mapper.apply(value);
    }

    public static <T, R> R mapOrDefault(T value, Function<T, R> mapper, R defaultValue) {
        return value == null ? defaultValue : mapper.apply(value);
    }

    public static <T, R> R mapOrElse(T value, Function<T, R> mapper, Supplier<R> defaultValue) {
        return value == null ? defaultValue.get() : mapper.apply(value);
    }
}
