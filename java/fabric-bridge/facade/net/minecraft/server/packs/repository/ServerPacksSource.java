// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.packs.repository;

import java.util.function.Consumer;
import net.minecraft.world.level.validation.DirectoryValidator;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.packs.repository.ServerPacksSource}.
 */
public class ServerPacksSource implements RepositorySource {
    public ServerPacksSource(DirectoryValidator validator) {}

    @Override
    public void loadPacks(Consumer<Pack> consumer) {}
}
