// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.metadata;

import com.mojang.serialization.Codec;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.metadata.MetadataSectionType}.
 */
public record MetadataSectionType<T>(String name, Codec<T> codec) {}
