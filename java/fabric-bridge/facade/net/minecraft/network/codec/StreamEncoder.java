// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.StreamEncoder}.
 */
@FunctionalInterface
public interface StreamEncoder<O, T> {
    void encode(O buf, T value);
}
