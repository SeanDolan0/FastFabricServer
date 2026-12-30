// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.particles;

import com.mojang.serialization.MapCodec;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.core.particles.BlockParticleOption}.
 *
 * <p>{@code fabric-particles-v1}'s classtweaker injects {@code FabricBlockParticleOption}
 * onto this class at load time inside KnotClassLoader.
 */
public class BlockParticleOption implements ParticleOptions {
    private final ParticleType<BlockParticleOption> type;
    private final BlockState state;

    public BlockParticleOption(ParticleType<BlockParticleOption> type, BlockState state) {
        this.type = type;
        this.state = state;
    }

    public static MapCodec<BlockParticleOption> codec(ParticleType<BlockParticleOption> type) {
        return MapCodec.unit(new BlockParticleOption(type, new BlockState(new Block())));
    }

    public static StreamCodec<? super RegistryFriendlyByteBuf, BlockParticleOption> streamCodec(
            ParticleType<BlockParticleOption> type) {
        return StreamCodec.unit(new BlockParticleOption(type, new BlockState(new Block())));
    }

    @Override
    public ParticleType<BlockParticleOption> getType() {
        return type;
    }

    public BlockState getState() {
        return state;
    }
}
