// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.nbt;

import java.io.IOException;
import java.nio.file.Path;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.nbt.NbtIo}.
 */
public final class NbtIo {
    private NbtIo() {}

    public static CompoundTag readCompressed(Path path, NbtAccounter accounter) throws IOException {
        return new CompoundTag();
    }

    public static void writeCompressed(CompoundTag tag, Path path) throws IOException {}
}
