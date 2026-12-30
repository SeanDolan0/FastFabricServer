// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import java.util.List;
import java.util.Map;
import net.minecraft.server.packs.resources.Resource;
import net.minecraft.server.packs.resources.ResourceManager;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.FileToIdConverter}.
 */
public class FileToIdConverter {
    private final String prefix;
    private final String extension;

    public FileToIdConverter(String prefix, String extension) {
        this.prefix = prefix;
        this.extension = extension;
    }

    public static FileToIdConverter json(String name) {
        return new FileToIdConverter(name, ".json");
    }

    public Identifier idToFile(Identifier id) {
        return id.withPath(prefix + "/" + id.getPath() + extension);
    }

    public Identifier fileToId(Identifier file) {
        String path = file.getPath();
        return file.withPath(path.substring(prefix.length() + 1, path.length() - extension.length()));
    }

    public Map<Identifier, Resource> listMatchingResources(ResourceManager resourceManager) {
        return resourceManager.listResources(prefix, path -> path.getPath().endsWith(extension));
    }

    public Map<Identifier, List<Resource>> listMatchingResourceStacks(ResourceManager resourceManager) {
        return resourceManager.listResourceStacks(prefix, path -> path.getPath().endsWith(extension));
    }
}
