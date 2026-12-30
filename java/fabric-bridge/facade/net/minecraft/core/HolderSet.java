// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core;

import com.mojang.datafixers.util.Either;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Optional;
import java.util.stream.Stream;
import net.minecraft.tags.TagKey;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.HolderSet}.
 */
public interface HolderSet<T> extends Iterable<Holder<T>> {
    Stream<Holder<T>> stream();

    int size();

    Either<TagKey<T>, List<Holder<T>>> unwrap();

    Optional<TagKey<T>> unwrapKey();

    Holder<T> get(int index);

    boolean contains(Holder<T> holder);

    @Override
    default Iterator<Holder<T>> iterator() {
        return stream().iterator();
    }

    static <T> Named<T> emptyNamed(HolderOwner<T> owner, TagKey<T> key) {
        return new Named<>(owner, key);
    }

    static <T> Direct<T> direct(List<Holder<T>> contents) {
        return new Direct<>(List.copyOf(contents));
    }

    @SafeVarargs
    @SuppressWarnings("varargs")
    static <T> Direct<T> direct(Holder<T>... contents) {
        return new Direct<>(java.util.Arrays.asList(contents));
    }

    class Direct<T> implements HolderSet<T> {
        private final List<Holder<T>> contents;

        Direct(List<Holder<T>> contents) {
            this.contents = List.copyOf(contents);
        }

        @Override
        public Stream<Holder<T>> stream() {
            return contents.stream();
        }

        @Override
        public int size() {
            return contents.size();
        }

        @Override
        public Either<TagKey<T>, List<Holder<T>>> unwrap() {
            return Either.right(contents);
        }

        @Override
        public Optional<TagKey<T>> unwrapKey() {
            return Optional.empty();
        }

        @Override
        public Holder<T> get(int index) {
            return contents.get(index);
        }

        @Override
        public boolean contains(Holder<T> holder) {
            return contents.contains(holder);
        }
    }

    class Named<T> implements HolderSet<T> {
        private final HolderOwner<T> owner;
        private final TagKey<T> key;
        List<Holder<T>> contents;

        Named(HolderOwner<T> owner, TagKey<T> key) {
            this.owner = owner;
            this.key = key;
        }

        public void bind(List<Holder<T>> contents) {
            this.contents = List.copyOf(contents);
        }

        public boolean isBound() {
            return contents != null;
        }

        public TagKey<T> key() {
            return key;
        }

        public HolderOwner<T> owner() {
            return owner;
        }

        private List<Holder<T>> contents() {
            return contents == null ? Collections.emptyList() : contents;
        }

        @Override
        public Stream<Holder<T>> stream() {
            return contents().stream();
        }

        @Override
        public int size() {
            return contents().size();
        }

        @Override
        public Either<TagKey<T>, List<Holder<T>>> unwrap() {
            return Either.left(key);
        }

        @Override
        public Optional<TagKey<T>> unwrapKey() {
            return Optional.of(key);
        }

        @Override
        public Holder<T> get(int index) {
            return contents().get(index);
        }

        @Override
        public boolean contains(Holder<T> holder) {
            return contents().contains(holder);
        }
    }
}
