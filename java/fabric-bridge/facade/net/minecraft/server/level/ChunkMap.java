// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import it.unimi.dsi.fastutil.ints.Int2ObjectLinkedOpenHashMap;
import it.unimi.dsi.fastutil.ints.Int2ObjectMap;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import net.minecraft.server.network.ServerPlayerConnection;
import net.minecraft.world.level.chunk.ChunkAccess;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ChunkMap}.
 */
public class ChunkMap {
    private final ServerLevel level;
    private final Int2ObjectMap<TrackedEntity> entityMap = new Int2ObjectLinkedOpenHashMap<>();

    public ChunkMap(ServerLevel level) {
        this.level = level;
    }

    public ServerLevel getLevel() {
        return level;
    }

    private boolean save(ChunkAccess chunk) {
        return true;
    }

    @SuppressWarnings("unused")
    private void lambda$scheduleUnload$0(
            ChunkHolder holder, CompletableFuture<?> future, long posKey) {
        ChunkAccess chunk = new ChunkAccess();
        save(chunk);
    }

    final class TrackedEntity {
        final Set<ServerPlayerConnection> seenBy = new HashSet<>();

        TrackedEntity() {}
    }
}
