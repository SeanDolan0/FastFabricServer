// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.advancements.predicates;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.advancements.predicates.MinMaxBounds}.
 */
public interface MinMaxBounds<T extends Number> {
    record Bounds<T extends Number>(java.util.Optional<T> min, java.util.Optional<T> max) {
        public static <T extends Number> Bounds<T> any() {
            return new Bounds<>(java.util.Optional.empty(), java.util.Optional.empty());
        }
    }
}
