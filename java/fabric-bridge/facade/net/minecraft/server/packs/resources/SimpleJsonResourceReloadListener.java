// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.resources;

import com.google.gson.JsonElement;
import com.mojang.serialization.Codec;
import com.mojang.serialization.DataResult;
import com.mojang.serialization.DynamicOps;
import com.mojang.serialization.JsonOps;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.resources.FileToIdConverter;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.resources.SimpleJsonResourceReloadListener}.
 */
public abstract class SimpleJsonResourceReloadListener<T> {
    private final DynamicOps<JsonElement> ops;
    private final Codec<T> codec;
    private final FileToIdConverter lister;

    protected SimpleJsonResourceReloadListener(Codec<T> codec, FileToIdConverter lister) {
        this(JsonOps.INSTANCE, codec, lister);
    }

    protected SimpleJsonResourceReloadListener(
            DynamicOps<JsonElement> ops, Codec<T> codec, FileToIdConverter lister) {
        this.ops = ops;
        this.codec = codec;
        this.lister = lister;
    }

    protected Map<Identifier, T> prepare(ResourceManager resourceManager) {
        Map<Identifier, T> output = new HashMap<>();
        for (Map.Entry<Identifier, Resource> entry : lister.listMatchingResources(resourceManager).entrySet()) {
            Identifier fileId = entry.getKey();
            Identifier id = lister.fileToId(fileId);
            DataResult<T> result = codec.parse(ops, new com.google.gson.JsonObject());
            result.ifSuccess(value -> output.put(id, value));
        }
        return output;
    }

    protected void apply(Map<Identifier, T> objects, ResourceManager resourceManager) {
        Map<Identifier, T> target = new HashMap<>();
        objects.forEach((id, value) -> target.put(id, value));
    }
}
