// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.gamerules;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.gamerules.GameRule}.
 */
public final class GameRule<T> {
    private final GameRuleCategory category;
    private final GameRuleType gameRuleType;
    private final Class<T> valueClass;
    private final T defaultValue;

    public GameRule(
            GameRuleCategory category,
            GameRuleType gameRuleType,
            Class<T> valueClass,
            T defaultValue) {
        this.category = category;
        this.gameRuleType = gameRuleType;
        this.valueClass = valueClass;
        this.defaultValue = defaultValue;
    }

    public GameRuleCategory category() {
        return category;
    }

    public GameRuleType gameRuleType() {
        return gameRuleType;
    }

    public Class<T> valueClass() {
        return valueClass;
    }

    public T defaultValue() {
        return defaultValue;
    }

    public com.mojang.serialization.DataResult<T> deserialize(String raw) {
        return com.mojang.serialization.DataResult.error(() -> "Unsupported game rule value: " + raw);
    }

    public String serialize(T value) {
        return String.valueOf(value);
    }
}
