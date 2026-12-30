// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.core.registries;

import net.minecraft.core.DefaultedRegistry;
import net.minecraft.core.MappedRegistry;
import net.minecraft.core.Registry;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.Item;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.core.registries.BuiltInRegistries}.
 */
public class BuiltInRegistries {
    static final BuiltinRegistryBuilder BUILDER = new BuiltinRegistryBuilder();

    public static final ResourceKey<Registry<Object>> BLOCK_KEY = Registries.createRegistryKey("block");
    public static final ResourceKey<Registry<Object>> FLUID_KEY = Registries.createRegistryKey("fluid");
    public static final ResourceKey<Registry<Item>> ITEM_KEY = Registries.createRegistryKey("item");

    public static final DefaultedRegistry<Object> GAME_EVENT = defaulted(Registries.createRegistryKey("game_event"), "step");
    public static final Registry<Object> SOUND_EVENT = reg("sound_event");
    public static final DefaultedRegistry<Object> FLUID = defaulted(FLUID_KEY, "empty");
    public static final Registry<Object> MOB_EFFECT = reg("mob_effect");
    public static final DefaultedRegistry<Object> BLOCK = defaulted(BLOCK_KEY, "air");
    public static final Registry<Object> DEBUG_SUBSCRIPTION = reg("debug_subscription");
    public static final DefaultedRegistry<Object> ENTITY_TYPE = defaulted(Registries.createRegistryKey("entity_type"), "pig");
    public static final DefaultedRegistry<Item> ITEM = defaulted(ITEM_KEY, "air");
    public static final Registry<Object> POTION = reg("potion");
    public static final Registry<Object> PARTICLE_TYPE = reg("particle_type");
    public static final Registry<Object> BLOCK_ENTITY_TYPE = reg("block_entity_type");
    public static final Registry<Object> CUSTOM_STAT = reg("custom_stat");
    public static final DefaultedRegistry<Object> CHUNK_STATUS = defaulted(Registries.createRegistryKey("chunk_status"), "empty");
    public static final Registry<Object> RULE_TEST_TYPE = reg("rule_test_type");
    public static final Registry<Object> POS_RULE_TEST = reg("pos_rule_test");
    public static final Registry<Object> MENU = reg("menu");
    public static final Registry<Object> RECIPE_TYPE = reg("recipe_type");
    public static final Registry<Object> RECIPE_SERIALIZER = reg("recipe_serializer");
    public static final Registry<Object> ATTRIBUTE = reg("attribute");
    public static final Registry<Object> POSITION_SOURCE_TYPE = reg("position_source_type");
    public static final Registry<Object> COMMAND_ARGUMENT_TYPE = reg("command_argument_type");
    public static final Registry<Object> COMMAND_SUGGESTION_TYPE = reg("command_suggestion_type");
    public static final Registry<Object> STAT_TYPE = reg("stat_type");
    public static final DefaultedRegistry<Object> VILLAGER_TYPE = defaulted(Registries.createRegistryKey("villager_type"), "plains");
    public static final DefaultedRegistry<Object> VILLAGER_PROFESSION = defaulted(Registries.createRegistryKey("villager_profession"), "none");
    public static final Registry<Object> POINT_OF_INTEREST_TYPE = reg("point_of_interest_type");
    public static final DefaultedRegistry<Object> MEMORY_MODULE_TYPE = defaulted(Registries.createRegistryKey("memory_module_type"), "dummy");
    public static final DefaultedRegistry<Object> SENSOR_TYPE = defaulted(Registries.createRegistryKey("sensor_type"), "dummy");
    public static final Registry<Object> ACTIVITY = reg("activity");
    public static final Registry<Object> LOOT_POOL_ENTRY_TYPE = reg("loot_pool_entry_type");
    public static final Registry<Object> LOOT_FUNCTION_TYPE = reg("loot_function_type");
    public static final Registry<Object> LOOT_CONDITION_TYPE = reg("loot_condition_type");
    public static final Registry<Object> NUMBER_FORMAT_TYPE = reg("number_format_type");
    public static final Registry<Object> CARVER_TYPE = reg("worldgen/carver_type");
    public static final Registry<Object> FEATURE_TYPE = reg("worldgen/feature_type");
    public static final Registry<Object> STRUCTURE_TYPE = reg("worldgen/structure_type");
    public static final Registry<Object> STRUCTURE_PIECE = reg("worldgen/structure_piece");
    public static final Registry<Object> STRUCTURE_PROCESSOR = reg("worldgen/structure_processor");
    public static final Registry<Object> STRUCTURE_POOL_ELEMENT = reg("worldgen/structure_pool_element");
    public static final Registry<Object> BLOCK_STATE_PROVIDER_TYPE = reg("worldgen/block_state_provider_type");
    public static final Registry<Object> FOLIAGE_PLACER_TYPE = reg("worldgen/foliage_placer_type");
    public static final Registry<Object> TRUNK_PLACER_TYPE = reg("worldgen/trunk_placer_type");
    public static final Registry<Object> TREE_DECORATOR_TYPE = reg("worldgen/tree_decorator_type");
    public static final Registry<Object> FEATURE_SIZE_TYPE = reg("worldgen/feature_size_type");
    public static final Registry<Object> BIOME_SOURCE = reg("worldgen/biome_source");
    public static final Registry<Object> MAP_DECORATION_TYPE = reg("map_decoration_type");
    public static final Registry<Object> DATA_COMPONENT_TYPE = reg("data_component_type");
    public static final Registry<Object> CONSUME_EFFECT_TYPE = reg("consume_effect_type");
    public static final Registry<Object> RECIPE_DISPLAY = reg("recipe_display");
    public static final Registry<Object> SLOT_DISPLAY = reg("slot_display");
    public static final Registry<Object> RECIPE_BOOK_CATEGORY = reg("recipe_book_category");
    public static final Registry<Object> DATA_COMPONENT_PREDICATE_TYPE = reg("data_component_predicate_type");
    public static final Registry<Object> CONTEXT_KEY_SET = reg("context_key_set");
    public static final Registry<Object> GAME_RULE = reg("game_rule");
    public static final Registry<CreativeModeTab> CREATIVE_MODE_TAB =
            new MappedRegistry<>(Registries.createRegistryKey("creative_mode_tab"));

    private BuiltInRegistries() {}

    public static void bootStrap() {
        BUILDER.bootStrap();
    }

    private static Registry<Object> reg(String path) {
        return new MappedRegistry<>(Registries.createRegistryKey(path));
    }

    private static <T> DefaultedRegistry<T> defaulted(
            ResourceKey<Registry<T>> key, String defaultPath) {
        return new DefaultedMappedRegistry<>(key, Identifier.withDefaultNamespace(defaultPath));
    }

    private static final class DefaultedMappedRegistry<T> extends MappedRegistry<T>
            implements DefaultedRegistry<T> {
        private final Identifier defaultKey;

        DefaultedMappedRegistry(ResourceKey<? extends Registry<T>> key, Identifier defaultKey) {
            super(key);
            this.defaultKey = defaultKey;
        }

        @Override
        public Identifier getDefaultKey() {
            return defaultKey;
        }
    }
}
