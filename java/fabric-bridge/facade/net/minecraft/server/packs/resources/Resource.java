// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import net.minecraft.server.packs.PackResources;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.resources.Resource}.
 *
 * <p>{@code fabric-resource-loader-v1}'s classtweaker injects {@code FabricResource}
 * onto this class at load time inside KnotClassLoader.
 */
public class Resource {
    private final PackResources source;
    private final IoSupplier<InputStream> streamSupplier;
    private final IoSupplier<ResourceMetadata> metadataSupplier;

    public Resource(PackResources source, IoSupplier<InputStream> streamSupplier) {
        this(source, streamSupplier, () -> ResourceMetadata.EMPTY);
    }

    public Resource(
            PackResources source,
            IoSupplier<InputStream> streamSupplier,
            IoSupplier<ResourceMetadata> metadataSupplier) {
        this.source = source;
        this.streamSupplier = streamSupplier;
        this.metadataSupplier = metadataSupplier;
    }

    public PackResources source() {
        return source;
    }

    public String sourcePackId() {
        return source.packId();
    }

    public InputStream open() throws IOException {
        return streamSupplier.get();
    }

    public BufferedReader openAsReader() throws IOException {
        return new BufferedReader(new InputStreamReader(open(), StandardCharsets.UTF_8));
    }

    public ResourceMetadata metadata() throws IOException {
        return metadataSupplier.get();
    }
}
