// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments;

import com.mojang.brigadier.arguments.BoolArgumentType;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.arguments.BooleanArgument}.
 */
public class BooleanArgument {
    private BooleanArgument() {}

    public static BoolArgumentType bool() {
        return BoolArgumentType.bool();
    }
}
