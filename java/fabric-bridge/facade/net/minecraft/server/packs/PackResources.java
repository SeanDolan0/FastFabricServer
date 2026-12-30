// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs;

import java.io.IOException;
import java.io.InputStream;
import java.util.Set;
import java.util.function.BiConsumer;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.metadata.MetadataSectionType;
import net.minecraft.server.packs.resources.IoSupplier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.PackResources}.
 */
public interface PackResources extends PackMetadataResources {
    PackLocationInfo location();

    default String packId() {
        return location().id();
    }

    IoSupplier<InputStream> getRootResource(String... elements);

    IoSupplier<InputStream> getResource(PackType type, Identifier location);

    void listResources(PackType type, String namespace, String path, ResourceOutput output);

    Set<String> getNamespaces(PackType type);

    @Override
    default <T> T getMetadataSection(MetadataSectionType<T> type) throws IOException {
        return null;
    }

    @Override
    void close();

    @FunctionalInterface
    interface ResourceOutput extends BiConsumer<Identifier, IoSupplier<InputStream>> {}
}
