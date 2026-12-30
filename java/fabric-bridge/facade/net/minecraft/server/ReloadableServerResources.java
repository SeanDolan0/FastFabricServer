// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

import java.util.List;
import net.minecraft.commands.Commands;
import net.minecraft.core.RegistryAccess;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.flag.FeatureFlagSet;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.ReloadableServerResources}.
 */
public class ReloadableServerResources {
    private final RegistryAccess.Frozen layeredRegistries;

    public ReloadableServerResources(
            ReloadableServerRegistries.LoadResult loadResult,
            FeatureFlagSet enabledFeatures,
            Commands.CommandSelection commandSelection,
            List<?> functionLibrary,
            PermissionSet permissionSet,
            List<?> pendingTags) {
        this.layeredRegistries = RegistryAccess.empty();
    }

    public RegistryAccess.Frozen fullRegistries() {
        return layeredRegistries;
    }

    public void updateComponentsAndStaticRegistryTags() {}
}
