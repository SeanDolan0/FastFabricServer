// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.BlockGetter}.
 *
 * <p>{@code fabric-block-getter-api-v2}'s classtweaker injects {@code FabricBlockGetter}
 * onto this interface at load time inside KnotClassLoader.
 */
public interface BlockGetter extends LevelHeightAccessor {}
