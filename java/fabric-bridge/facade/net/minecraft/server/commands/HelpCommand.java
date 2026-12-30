// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.commands;

import com.mojang.brigadier.LiteralMessage;
import com.mojang.brigadier.exceptions.SimpleCommandExceptionType;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.commands.HelpCommand}.
 */
public class HelpCommand {
    private static final SimpleCommandExceptionType ERROR_FAILED =
            new SimpleCommandExceptionType(new LiteralMessage("Unknown command or insufficient permissions"));

    public HelpCommand() {}
}
