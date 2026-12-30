// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import java.util.List;
import java.util.stream.Stream;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.PackLocationInfo;
import net.minecraft.server.packs.PackMetadataResources;
import net.minecraft.server.packs.PackResources;
import net.minecraft.server.packs.PackSelectionConfig;
import net.minecraft.server.packs.PackType;
import net.minecraft.world.flag.FeatureFlagSet;
import net.minecraft.world.flag.FeatureFlags;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.packs.repository.Pack}.
 */
public class Pack {
    private final PackLocationInfo location;
    private final ResourcesSupplier resources;
    private final Metadata metadata;
    private final PackSelectionConfig selectionConfig;

    public Pack(
            PackLocationInfo location,
            ResourcesSupplier resources,
            Metadata metadata,
            PackSelectionConfig selectionConfig) {
        this.location = location;
        this.resources = resources;
        this.metadata = metadata;
        this.selectionConfig = selectionConfig;
    }

    public PackLocationInfo location() {
        return location;
    }

    public String getId() {
        return location.id();
    }

    public Component getTitle() {
        return location.title();
    }

    public PackSource getPackSource() {
        return location.source();
    }

    public PackSelectionConfig selectionConfig() {
        return selectionConfig;
    }

    public Metadata metadata() {
        return metadata;
    }

    public static Pack readMetaAndCreate(
            PackLocationInfo location,
            ResourcesSupplier resources,
            PackType type,
            PackSelectionConfig selectionConfig) {
        Metadata metadata = readPackMetadata(location, resources);
        return new Pack(location, resources, metadata, selectionConfig);
    }

    public static Metadata readPackMetadata(PackLocationInfo location, ResourcesSupplier resources) {
        PackMetadataResources pack = resources == null ? null : resources.openMetadata(location);
        List<String> overlaySet = List.of();
        return new Metadata(location.title(), FeatureFlags.DEFAULT_FLAGS, pack == null ? overlaySet : overlaySet);
    }

    public Stream<PackResources> open() {
        return resources.openResources(location, metadata);
    }

    public enum Position {
        TOP,
        BOTTOM
    }

    public interface ResourcesSupplier {
        PackMetadataResources openMetadata(PackLocationInfo location);

        Stream<PackResources> openResources(PackLocationInfo location, Metadata metadata);
    }

    public record Metadata(
            Component description, FeatureFlagSet requestedFeatures, List<String> overlays) {}
}
