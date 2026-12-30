// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import java.util.function.Consumer;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.repository.RepositorySource}.
 */
@FunctionalInterface
public interface RepositorySource {
    void loadPacks(Consumer<Pack> consumer);
}
