// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import java.util.function.Consumer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.repository.FolderRepositorySource}.
 */
public class FolderRepositorySource implements RepositorySource {
    final PackSource packSource;

    public FolderRepositorySource(PackSource packSource) {
        this.packSource = packSource;
    }

    @Override
    public void loadPacks(Consumer<Pack> consumer) {}
}
