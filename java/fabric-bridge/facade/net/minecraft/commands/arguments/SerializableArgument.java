// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments;

import com.mojang.brigadier.StringReader;
import com.mojang.brigadier.arguments.ArgumentType;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import net.minecraft.commands.ParseContext;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.arguments.SerializableArgument}.
 */
public interface SerializableArgument<T> {
    T parse(StringReader reader, ParseContext context) throws CommandSyntaxException;

    static <T> BrigadierWrapper<T> castOrThrow(ArgumentType<T> argumentType) {
        if (argumentType instanceof BrigadierWrapper<T> wrapper) {
            return wrapper;
        }
        throw new IllegalArgumentException(
                "Expected SerializableArgument.BrigadierWrapper, got " + argumentType);
    }

    static <T> SerializableArgument<T> unwrapOrThrow(ArgumentType<T> argumentType) {
        return castOrThrow(argumentType).argument();
    }

    interface BrigadierWrapper<T> extends ArgumentType<T> {
        SerializableArgument<T> argument();
    }
}
