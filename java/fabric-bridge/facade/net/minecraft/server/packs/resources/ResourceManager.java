// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import java.util.stream.Stream;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.PackResources;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.resources.ResourceManager}.
 */
public interface ResourceManager {
    default Stream<PackResources> listPacks() {
        return Stream.empty();
    }

    default Map<Identifier, Resource> listResources(String path, Predicate<Identifier> filter) {
        return Map.of();
    }

    default Map<Identifier, List<Resource>> listResourceStacks(String path, Predicate<Identifier> filter) {
        return Map.of();
    }
}
