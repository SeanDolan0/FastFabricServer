// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.tags;

import com.google.gson.JsonElement;
import com.mojang.datafixers.util.Either;
import com.mojang.serialization.JsonOps;
import java.io.Reader;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.SequencedSet;
import java.util.function.Consumer;
import net.minecraft.core.Holder;
import net.minecraft.core.Registry;
import net.minecraft.core.WritableRegistry;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.FileToIdConverter;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.packs.resources.Resource;
import net.minecraft.server.packs.resources.ResourceManager;
import net.minecraft.util.StrictJsonParser;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.tags.TagLoader}.
 */
public class TagLoader<T> {
    private final ElementLookup<T> elementLookup;
    private final String directory;

    public TagLoader(ElementLookup<T> elementLookup, String directory) {
        this.elementLookup = elementLookup;
        this.directory = directory;
    }

    public Map<Identifier, List<EntryWithSource>> load(ResourceManager resourceManager) {
        Map<Identifier, List<EntryWithSource>> builders = new HashMap<>();
        FileToIdConverter converter = FileToIdConverter.json(directory);
        for (Map.Entry<Identifier, List<Resource>> entry : converter.listMatchingResourceStacks(resourceManager).entrySet()) {
            Identifier fileId = entry.getKey();
            Identifier id = converter.fileToId(fileId);
            for (Resource resource : entry.getValue()) {
                try (Reader reader = resource.openAsReader()) {
                    JsonElement json = StrictJsonParser.parse(reader);
                    List<EntryWithSource> existing = builders.computeIfAbsent(id, k -> new ArrayList<>());
                    TagFile parsedContents = TagFile.CODEC.parse(JsonOps.INSTANCE, json).getOrThrow();
                    if (parsedContents.replace()) {
                        existing.clear();
                    }
                    String sourceId = resource.sourcePackId();
                    parsedContents.entries().forEach(tagEntry -> existing.add(new EntryWithSource(tagEntry, sourceId)));
                } catch (Exception ignored) {
                    // Clean-room stub skips malformed tag resources.
                }
            }
        }
        return builders;
    }

    private Either<List<EntryWithSource>, List<T>> tryBuildTag(TagEntry.Lookup<T> lookup, List<EntryWithSource> entries) {
        SequencedSet<T> values = new LinkedHashSet<>();
        List<EntryWithSource> missing = new ArrayList<>();
        for (EntryWithSource entry : entries) {
            if (!entry.entry().build(lookup, values::add)) {
                missing.add(entry);
            }
        }
        return missing.isEmpty() ? Either.right(List.copyOf(values)) : Either.left(missing);
    }

    public Map<Identifier, List<T>> build(Map<Identifier, List<EntryWithSource>> builders) {
        Map<Identifier, List<T>> results = new HashMap<>();
        TagEntry.Lookup<T> lookup = new TagEntry.Lookup<>() {
            @Override
            public T element(Identifier id, boolean required) {
                return elementLookup.get(id, required).orElse(null);
            }

            @Override
            public Collection<T> tag(Identifier id) {
                return results.get(id);
            }
        };
        Map<Identifier, SortingEntry> sorter = new LinkedHashMap<>();
        builders.forEach((id, list) -> sorter.put(id, new SortingEntry(list)));
        sorter.forEach((id, sortingEntry) -> {
            Either<List<EntryWithSource>, List<T>> built = tryBuildTag(lookup, sortingEntry.entries());
            built.ifRight(list -> results.put(id, list));
        });
        return results;
    }

    @SuppressWarnings("unchecked")
    public Map<TagKey<T>, List<T>> build(Map<Identifier, List<EntryWithSource>> builders, ResourceKey<? extends Registry<?>> key) {
        Map<TagKey<T>, List<T>> out = new HashMap<>();
        ResourceKey<? extends Registry<T>> typedKey = (ResourceKey<? extends Registry<T>>) key;
        build(builders).forEach((id, list) -> out.put(TagKey.create(typedKey, id), list));
        return out;
    }

    public static <T> Map<TagKey<T>, List<Holder<T>>> loadTagsForRegistry(
            ResourceManager resourceManager,
            ResourceKey<? extends Registry<T>> registryKey,
            ElementLookup<Holder<T>> elementLookup) {
        TagLoader<Holder<T>> loader = new TagLoader<>(elementLookup, Registries.tagsDirPath(registryKey));
        Map<Identifier, List<EntryWithSource>> raw = loader.load(resourceManager);
        Map<TagKey<T>, List<Holder<T>>> result = new HashMap<>();
        loader.build(raw).forEach((id, list) -> result.put(TagKey.create(registryKey, id), list));
        return result;
    }

    public static <T> void loadTagsForRegistry(ResourceManager resourceManager, WritableRegistry<T> registry) {
        Map<TagKey<T>, List<Holder<T>>> tags = loadTagsForRegistry(
                resourceManager,
                registry.key(),
                ElementLookup.fromGetters(registry, registry));
        registry.bindTags(tags);
    }

    public record EntryWithSource(TagEntry entry, String source) {}

    public record SortingEntry(List<EntryWithSource> entries) {}

    public interface ElementLookup<T> {
        Optional<T> get(Identifier id, boolean required);

        static <T> ElementLookup<Holder<T>> fromGetters(Registry<T> first, Registry<T> second) {
            return (id, required) -> first.get(id).or(() -> second.get(id)).map(h -> h);
        }
    }
}
