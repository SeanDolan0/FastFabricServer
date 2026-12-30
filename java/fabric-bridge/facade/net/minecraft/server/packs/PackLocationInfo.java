// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

import java.util.Optional;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.repository.KnownPack;
import net.minecraft.server.packs.repository.PackSource;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.PackLocationInfo}.
 */
public record PackLocationInfo(
        String id, Component title, PackSource source, Optional<KnownPack> knownPackInfo) {}
