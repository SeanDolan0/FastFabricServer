// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.locale;

import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;
import java.util.function.BiConsumer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.locale.Language}.
 */
public abstract class Language {
    private static final Logger LOGGER = LoggerFactory.getLogger(Language.class);
    private static volatile Language instance = loadDefault();

    private static Language loadDefault() {
        Map<String, String> map = new HashMap<>();
        parseTranslations(map::put, "/assets/minecraft/lang/en_us.json");
        Map<String, String> immutable = Map.copyOf(map);
        return new Language() {
            @Override
            public String getOrDefault(String key, String fallback) {
                return immutable.getOrDefault(key, fallback);
            }

            @Override
            public boolean has(String key) {
                return immutable.containsKey(key);
            }
        };
    }

    private static void parseTranslations(BiConsumer<String, String> consumer, String path) {
        try (InputStream is = Language.class.getResourceAsStream(path)) {
            if (is == null) {
                return;
            }
        } catch (IOException ignored) {
            // Optional built-in resource in headless façade.
        }
    }

    public static void loadFromJson(InputStream stream, BiConsumer<String, String> consumer) {}

    public static Language getInstance() {
        return instance;
    }

    public abstract String getOrDefault(String key, String fallback);

    public abstract boolean has(String key);
}
