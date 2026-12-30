// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

import java.io.InputStream;
import java.util.List;
import java.util.Set;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.IoSupplier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.OverlayedPackResources}.
 */
public class OverlayedPackResources implements PackResources {
    private final PackResources primary;
    private final List<PackResources> overlays;

    public OverlayedPackResources(PackResources primary, List<PackResources> overlays) {
        this.primary = primary;
        this.overlays = overlays == null ? List.of() : List.copyOf(overlays);
    }

    @Override
    public PackLocationInfo location() {
        return primary.location();
    }

    @Override
    public IoSupplier<InputStream> getRootResource(String... elements) {
        return primary.getRootResource(elements);
    }

    @Override
    public IoSupplier<InputStream> getResource(PackType type, Identifier location) {
        return primary.getResource(type, location);
    }

    @Override
    public void listResources(PackType type, String namespace, String path, ResourceOutput output) {
        primary.listResources(type, namespace, path, output);
    }

    @Override
    public Set<String> getNamespaces(PackType type) {
        return primary.getNamespaces(type);
    }

    @Override
    public void close() {
        primary.close();
        for (PackResources overlay : overlays) {
            overlay.close();
        }
    }
}
