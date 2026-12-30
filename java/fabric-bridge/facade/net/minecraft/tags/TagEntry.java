// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.tags;

import com.mojang.serialization.Codec;
import java.util.Collection;
import java.util.function.Consumer;
import net.minecraft.resources.Identifier;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.tags.TagEntry}.
 */
public class TagEntry {
    public static final Codec<TagEntry> CODEC = Codec.STRING.xmap(
            s -> {
                boolean optional = s.endsWith("?");
                String raw = optional ? s.substring(0, s.length() - 1) : s;
                boolean isTag = raw.startsWith("#");
                String idStr = isTag ? raw.substring(1) : raw;
                return new TagEntry(Identifier.parse(idStr), isTag, !optional);
            },
            TagEntry::toString);

    private final Identifier id;
    private final boolean tag;
    private final boolean required;

    private TagEntry(Identifier id, boolean tag, boolean required) {
        this.id = id;
        this.tag = tag;
        this.required = required;
    }

    public static TagEntry element(Identifier id) {
        return new TagEntry(id, false, true);
    }

    public static TagEntry optionalElement(Identifier id) {
        return new TagEntry(id, false, false);
    }

    public static TagEntry tag(Identifier id) {
        return new TagEntry(id, true, true);
    }

    public static TagEntry optionalTag(Identifier id) {
        return new TagEntry(id, true, false);
    }

    public <T> boolean build(Lookup<T> lookup, Consumer<T> consumer) {
        if (this.tag) {
            Collection<T> values = lookup.tag(this.id);
            if (values == null) {
                return !this.required;
            }
            values.forEach(consumer);
        } else {
            T value = lookup.element(this.id, this.required);
            if (value == null) {
                return !this.required;
            }
            consumer.accept(value);
        }
        return true;
    }

    @Override
    public String toString() {
        StringBuilder sb = new StringBuilder();
        if (tag) {
            sb.append('#');
        }
        sb.append(id);
        if (!required) {
            sb.append('?');
        }
        return sb.toString();
    }

    public interface Lookup<T> {
        T element(Identifier id, boolean required);

        Collection<T> tag(Identifier id);
    }
}
