// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.storage.ValueOutput}.
 *
 * <p>{@code fabric-serialization-api-v1}'s classtweaker injects {@code FabricValueOutput}
 * onto this interface at load time inside KnotClassLoader.
 */
public interface ValueOutput {}
