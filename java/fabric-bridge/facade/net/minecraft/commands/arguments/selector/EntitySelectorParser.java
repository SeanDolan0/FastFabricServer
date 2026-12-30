// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.arguments.selector;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.commands.arguments.selector.EntitySelectorParser}.
 *
 * <p>{@code fabric-command-api-v2}'s classtweaker injects {@code FabricEntitySelectorParser}
 * onto this class at load time inside KnotClassLoader.
 */
public class EntitySelectorParser {
    public static final char SYNTAX_SELECTOR_START = '@';
    public static final char SYNTAX_OPTIONS_KEY_VALUE_SEPARATOR = '=';
    public static final char SYNTAX_NOT = '!';
    public static final char SYNTAX_TAG = '#';

    public EntitySelectorParser() {}
}
