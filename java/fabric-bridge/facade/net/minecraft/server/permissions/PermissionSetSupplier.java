// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.permissions;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.permissions.PermissionSetSupplier}.
 */
public interface PermissionSetSupplier {
    PermissionSet permissions();
}
