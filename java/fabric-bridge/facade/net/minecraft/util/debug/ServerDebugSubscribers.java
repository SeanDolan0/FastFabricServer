// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util.debug;

import net.minecraft.server.level.ServerPlayer;
import net.minecraft.util.DevUtil;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.debug.ServerDebugSubscribers}.
 */
public class ServerDebugSubscribers {
    public ServerDebugSubscribers() {}

    public boolean hasRequiredPermissions(ServerPlayer player) {
        return DevUtil.IS_RUNNING_IN_IDE;
    }
}
