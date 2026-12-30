// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.jsonrpc.methods;

import com.mojang.serialization.MapCodec;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.gamerules.GameRuleType;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.jsonrpc.methods.GameRulesService}.
 */
public class GameRulesService {
    public record GameRuleUpdate<T>(String key, T value, GameRuleType valueType) {
        public GameRuleUpdate(GameRule<T> rule, T value) {
            this(String.valueOf(rule), value, rule == null ? GameRuleType.BOOL : rule.gameRuleType());
        }

        private static <T> MapCodec<? extends GameRuleUpdate<T>> getValueAndTypeCodec(GameRule<T> rule) {
            return MapCodec.unit(new GameRuleUpdate<>(rule, rule == null ? null : rule.defaultValue()));
        }
    }
}
