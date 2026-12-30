// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.world.level.gamerules;

import java.util.LinkedHashMap;
import java.util.Map;
import net.minecraft.server.MinecraftServer;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.world.level.gamerules.GameRules}.
 */
public class GameRules {
    private final Map<GameRule<?>, Object> values = new LinkedHashMap<>();

    public interface VisitorCaller<T> {
        void call(GameRuleTypeVisitor visitor, GameRule<T> gameRule);
    }

    @SuppressWarnings("unchecked")
    public <T> T get(GameRule<T> rule) {
        return (T) values.getOrDefault(rule, rule.defaultValue());
    }

    public <T> void set(GameRule<T> rule, T value, MinecraftServer server) {
        values.put(rule, value);
        if (server != null) {
            server.onGameRuleChanged(rule, value);
        }
    }

    public void visitGameRuleTypes(GameRuleTypeVisitor visitor) {
        values.keySet().forEach(visitor::visit);
    }
}
