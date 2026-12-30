// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.codec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.codec.StreamMemberEncoder}.
 */
@FunctionalInterface
public interface StreamMemberEncoder<O, T> {
    void encode(T value, O buf);
}
