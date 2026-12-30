// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.permissions;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.permissions.PermissionSet}.
 */
public interface PermissionSet {
    PermissionSet NO_PERMISSIONS = permission -> false;
    PermissionSet ALL_PERMISSIONS = permission -> true;

    boolean hasPermission(Permission permission);
}
