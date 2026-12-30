// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.permissions;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.permissions.Permissions}.
 */
public final class Permissions {
    public static final Permission COMMANDS_MODERATOR =
            new Permission.HasCommandLevel(PermissionLevel.MODERATORS);
    public static final Permission COMMANDS_GAMEMASTER =
            new Permission.HasCommandLevel(PermissionLevel.GAMEMASTERS);
    public static final Permission COMMANDS_ADMIN =
            new Permission.HasCommandLevel(PermissionLevel.ADMINS);
    public static final Permission COMMANDS_OWNER =
            new Permission.HasCommandLevel(PermissionLevel.OWNERS);

    private Permissions() {}
}
