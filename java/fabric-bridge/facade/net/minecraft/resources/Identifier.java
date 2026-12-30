// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.resources;

import com.mojang.serialization.Codec;
import com.mojang.serialization.DataResult;
import io.netty.buffer.ByteBuf;
import java.nio.charset.StandardCharsets;
import java.util.Objects;
import net.minecraft.network.VarInt;
import net.minecraft.network.codec.StreamCodec;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.resources.Identifier}.
 */
public final class Identifier implements Comparable<Identifier> {
    public static final char NAMESPACE_SEPARATOR = ':';
    public static final String DEFAULT_NAMESPACE = "minecraft";
    public static final String REALMS_NAMESPACE = "realms";
    public static final Codec<Identifier> CODEC =
            Codec.STRING.comapFlatMap(Identifier::read, Identifier::toString).stable();
    public static final StreamCodec<ByteBuf, Identifier> STREAM_CODEC = new StreamCodec<>() {
        @Override
        public Identifier decode(ByteBuf buf) {
            int len = VarInt.read(buf);
            byte[] bytes = new byte[len];
            buf.readBytes(bytes);
            return Identifier.parse(new String(bytes, StandardCharsets.UTF_8));
        }

        @Override
        public void encode(ByteBuf buf, Identifier value) {
            byte[] bytes = value.toString().getBytes(StandardCharsets.UTF_8);
            VarInt.write(buf, bytes.length);
            buf.writeBytes(bytes);
        }
    };

    private final String namespace;
    private final String path;

    private Identifier(String namespace, String path) {
        if (!isValidNamespace(namespace)) {
            throw new IllegalArgumentException("Invalid namespace: " + namespace);
        }
        if (!isValidPath(path)) {
            throw new IllegalArgumentException("Invalid path: " + path);
        }
        this.namespace = namespace;
        this.path = path;
    }

    public static Identifier fromNamespaceAndPath(String namespace, String path) {
        Objects.requireNonNull(namespace, "namespace");
        Objects.requireNonNull(path, "path");
        return new Identifier(namespace, path);
    }

    public static Identifier withDefaultNamespace(String path) {
        Objects.requireNonNull(path, "path");
        return new Identifier(DEFAULT_NAMESPACE, path);
    }

    public static Identifier parse(String input) {
        Objects.requireNonNull(input, "input");
        return bySeparator(input, NAMESPACE_SEPARATOR);
    }

    public static Identifier tryParse(String input) {
        if (input == null) {
            return null;
        }
        return tryBySeparator(input, NAMESPACE_SEPARATOR);
    }

    public static DataResult<Identifier> read(String input) {
        Identifier parsed = tryParse(input);
        return parsed != null
                ? DataResult.success(parsed)
                : DataResult.error(() -> "Invalid identifier: " + input);
    }

    public static Identifier tryBuild(String namespace, String path) {
        if (namespace == null || path == null || !isValidNamespace(namespace) || !isValidPath(path)) {
            return null;
        }
        return new Identifier(namespace, path);
    }

    public static Identifier bySeparator(String input, char separator) {
        int idx = input.indexOf(separator);
        if (idx < 0) {
            return new Identifier(DEFAULT_NAMESPACE, input);
        }
        String ns = idx == 0 ? DEFAULT_NAMESPACE : input.substring(0, idx);
        String p = input.substring(idx + 1);
        return new Identifier(ns, p);
    }

    public static Identifier tryBySeparator(String input, char separator) {
        int idx = input.indexOf(separator);
        if (idx < 0) {
            return tryBuild(DEFAULT_NAMESPACE, input);
        }
        String ns = idx == 0 ? DEFAULT_NAMESPACE : input.substring(0, idx);
        String p = input.substring(idx + 1);
        return tryBuild(ns, p);
    }

    public String getNamespace() {
        return namespace;
    }

    public String getPath() {
        return path;
    }

    public Identifier withPath(String newPath) {
        return fromNamespaceAndPath(namespace, newPath);
    }

    public Identifier withPrefix(String prefix) {
        return fromNamespaceAndPath(namespace, prefix + path);
    }

    public Identifier withSuffix(String suffix) {
        return fromNamespaceAndPath(namespace, path + suffix);
    }

    public String toShortString() {
        return DEFAULT_NAMESPACE.equals(namespace) ? path : toString();
    }

    public static boolean isValidNamespace(String namespace) {
        for (int i = 0; i < namespace.length(); i++) {
            if (!isAllowedNamespaceChar(namespace.charAt(i))) {
                return false;
            }
        }
        return true;
    }

    public static boolean isValidPath(String path) {
        for (int i = 0; i < path.length(); i++) {
            if (!validPathChar(path.charAt(i))) {
                return false;
            }
        }
        return true;
    }

    public static boolean validPathChar(char c) {
        return c == '_' || c == '-' || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '/' || c == '.';
    }

    public static boolean isAllowedInIdentifier(char c) {
        return validPathChar(c) || c == NAMESPACE_SEPARATOR;
    }

    private static boolean isAllowedNamespaceChar(char c) {
        return c == '_' || c == '-' || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '.';
    }

    @Override
    public int compareTo(Identifier other) {
        int cmp = path.compareTo(other.path);
        return cmp != 0 ? cmp : namespace.compareTo(other.namespace);
    }

    @Override
    public boolean equals(Object obj) {
        if (this == obj) {
            return true;
        }
        if (!(obj instanceof Identifier other)) {
            return false;
        }
        return namespace.equals(other.namespace) && path.equals(other.path);
    }

    @Override
    public int hashCode() {
        return 31 * namespace.hashCode() + path.hashCode();
    }

    @Override
    public String toString() {
        return namespace + NAMESPACE_SEPARATOR + path;
    }
}
