// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.permissions;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.permissions.PermissionLevel}.
 */
public enum PermissionLevel {
    ALL(0),
    MODERATORS(2),
    GAMEMASTERS(3),
    ADMINS(3),
    OWNERS(4);

    private final int id;

    PermissionLevel(int id) {
        this.id = id;
    }

    public int id() {
        return id;
    }
}
