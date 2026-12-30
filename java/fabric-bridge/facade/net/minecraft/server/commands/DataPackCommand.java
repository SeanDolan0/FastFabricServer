// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.commands;

import com.mojang.brigadier.context.CommandContext;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.brigadier.exceptions.DynamicCommandExceptionType;
import java.util.Collection;
import java.util.List;
import java.util.function.Supplier;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.repository.Pack;
import net.minecraft.server.packs.repository.PackRepository;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.commands.DataPackCommand}.
 */
public class DataPackCommand {
    // Lambdas 0..9 align source order so the suggestion lambdas are lambda$static$10 and $11.
    private static final DynamicCommandExceptionType ERROR_UNKNOWN_PACK =
            new DynamicCommandExceptionType(id -> Component.literal("Unknown pack: " + id));
    private static final Runnable PAD_1 = () -> {};
    private static final Runnable PAD_2 = () -> {};
    private static final Runnable PAD_3 = () -> {};
    private static final Runnable PAD_4 = () -> {};
    private static final Runnable PAD_5 = () -> {};
    private static final Runnable PAD_6 = () -> {};
    private static final Runnable PAD_7 = () -> {};
    private static final Runnable PAD_8 = () -> {};
    private static final Runnable PAD_9 = () -> {};
    public static final Supplier<Collection<String>> ENABLED_SUGGESTIONS = () -> {
        PackRepository repo = new PackRepository();
        return repo.getSelectedIds();
    };
    public static final Supplier<List<Pack>> DISABLED_SUGGESTIONS = () -> {
        PackRepository repo = new PackRepository();
        return repo.getAvailablePacks().stream().filter(p -> true).toList();
    };

    private DataPackCommand() {}

    private static Pack getPack(
            CommandContext<CommandSourceStack> context, String name, boolean enabling)
            throws CommandSyntaxException {
        PackRepository repository = new PackRepository();
        Pack pack = repository.getPack(name);
        if (pack == null) {
            throw ERROR_UNKNOWN_PACK.create(name);
        }
        boolean contains = repository.getSelectedIds().contains(name);
        if (enabling && contains) {
            throw ERROR_UNKNOWN_PACK.create(name);
        }
        if (!enabling && !contains) {
            throw ERROR_UNKNOWN_PACK.create(name);
        }
        return pack;
    }

    static {
        PAD_1.run();
        PAD_2.run();
        PAD_3.run();
        PAD_4.run();
        PAD_5.run();
        PAD_6.run();
        PAD_7.run();
        PAD_8.run();
        PAD_9.run();
    }
}
