// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.ComponentSerialization}.
 */
public final class ComponentSerialization {
    public static final StreamCodec<RegistryFriendlyByteBuf, Component> STREAM_CODEC = new StreamCodec<>() {
        @Override
        public Component decode(RegistryFriendlyByteBuf buf) {
            return Component.literal(buf.readUtf());
        }

        @Override
        public void encode(RegistryFriendlyByteBuf buf, Component value) {
            buf.writeUtf(value.getString());
        }
    };

    private ComponentSerialization() {}
}
