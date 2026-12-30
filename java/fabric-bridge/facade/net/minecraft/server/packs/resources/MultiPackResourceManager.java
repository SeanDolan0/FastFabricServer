// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.util.List;
import java.util.stream.Stream;
import net.minecraft.server.packs.PackResources;
import net.minecraft.server.packs.PackType;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.MultiPackResourceManager}.
 */
public class MultiPackResourceManager implements CloseableResourceManager {
    private final PackType type;
    private final List<PackResources> packs;

    public MultiPackResourceManager(PackType type, List<PackResources> packs) {
        this.type = type;
        this.packs = packs == null ? List.of() : List.copyOf(packs);
    }

    public PackType type() {
        return type;
    }

    @Override
    public Stream<PackResources> listPacks() {
        return packs.stream();
    }

    @Override
    public void close() {
        for (PackResources pack : packs) {
            pack.close();
        }
    }
}
