// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.storage;

import java.nio.file.Path;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.world.level.storage.LevelStorageSource}.
 */
public class LevelStorageSource {
    public static class LevelStorageAccess {
        private final Path root;

        public LevelStorageAccess() {
            this(Path.of("."));
        }

        public LevelStorageAccess(Path root) {
            this.root = root;
        }

        public Path getLevelPath(LevelResource resource) {
            return root.resolve(resource.id());
        }
    }
}
