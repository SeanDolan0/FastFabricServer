// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.particles;

import com.mojang.serialization.MapCodec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.particles.SimpleParticleType}.
 */
public class SimpleParticleType extends ParticleType<SimpleParticleType> implements ParticleOptions {
    private final MapCodec<SimpleParticleType> codec;
    private final StreamCodec<RegistryFriendlyByteBuf, SimpleParticleType> streamCodec;

    @SuppressWarnings("this-escape")
    public SimpleParticleType(boolean overrideLimiter) {
        super(overrideLimiter);
        this.codec = MapCodec.unit(() -> this);
        this.streamCodec = StreamCodec.unit(null);
    }

    @Override
    public SimpleParticleType getType() {
        return this;
    }

    @Override
    public MapCodec<SimpleParticleType> codec() {
        return codec;
    }

    @Override
    public StreamCodec<RegistryFriendlyByteBuf, SimpleParticleType> streamCodec() {
        return streamCodec;
    }
}
