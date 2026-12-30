// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.stream.Stream;
import net.minecraft.server.packs.PackResources;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.resources.ResourceManager}.
 */
public interface ResourceManager {
    default Stream<PackResources> listPacks() {
        return Stream.empty();
    }
}
