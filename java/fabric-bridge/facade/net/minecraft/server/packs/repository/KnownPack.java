// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import io.netty.buffer.ByteBuf;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.repository.KnownPack}.
 */
public record KnownPack(String namespace, String id, String version) {
    public static final StreamCodec<ByteBuf, KnownPack> STREAM_CODEC = StreamCodec.composite(
            ByteBufCodecs.STRING_UTF8,
            KnownPack::namespace,
            ByteBufCodecs.STRING_UTF8,
            KnownPack::id,
            ByteBufCodecs.STRING_UTF8,
            KnownPack::version,
            KnownPack::new);

    public boolean isVanilla() {
        return "minecraft".equals(namespace);
    }
}
