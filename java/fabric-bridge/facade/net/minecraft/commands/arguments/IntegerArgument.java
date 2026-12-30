// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments;

import com.mojang.brigadier.arguments.IntegerArgumentType;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.arguments.IntegerArgument}.
 */
public class IntegerArgument {
    private IntegerArgument() {}

    public static IntegerArgumentType integer(int min, int max) {
        return IntegerArgumentType.integer(min, max);
    }
}
