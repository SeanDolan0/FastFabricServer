// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments.selector.options;

import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Predicate;
import net.minecraft.commands.arguments.selector.EntitySelectorParser;
import net.minecraft.network.chat.Component;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.commands.arguments.selector.options.EntitySelectorOptions}.
 */
public class EntitySelectorOptions {
    private static final Map<String, Option> OPTIONS = new LinkedHashMap<>();

    private EntitySelectorOptions() {}

    private static void register(
            String id,
            Modifier modifier,
            Predicate<EntitySelectorParser> canUse,
            Component description) {
        OPTIONS.put(id, new Option(modifier, canUse, description));
    }

    public static Map<String, Option> registeredOptions() {
        return Collections.unmodifiableMap(OPTIONS);
    }

    @FunctionalInterface
    public interface Modifier {
        void handle(EntitySelectorParser parser) throws CommandSyntaxException;
    }

    public record Option(
            Modifier modifier, Predicate<EntitySelectorParser> canUse, Component description) {}
}
