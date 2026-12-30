// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.commands;

import com.mojang.brigadier.CommandDispatcher;
import net.minecraft.commands.CommandSourceStack;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.commands.BanIpCommands}.
 */
public class BanIpCommands {
    private BanIpCommands() {}

    public static void register(CommandDispatcher<CommandSourceStack> dispatcher) {}
}
