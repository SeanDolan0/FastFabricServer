// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network.chat;

import com.mojang.brigadier.Message;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.network.chat.Component}.
 */
public interface Component extends Message {
    @Override
    String getString();

    default MutableComponent copy() {
        return new MutableComponent(getString());
    }

    static MutableComponent empty() {
        return new MutableComponent("");
    }

    static MutableComponent literal(String text) {
        return new MutableComponent(text == null ? "" : text);
    }

    static MutableComponent translatable(String key) {
        return new MutableComponent(key == null ? "" : key);
    }

    static MutableComponent translatable(String key, Object... args) {
        if (key == null) {
            return new MutableComponent("");
        }
        return new MutableComponent(formatFallback(key, args));
    }

    static MutableComponent translatableWithFallback(String key, String fallback) {
        return new MutableComponent(fallback != null ? fallback : (key == null ? "" : key));
    }

    static MutableComponent translatableWithFallback(String key, String fallback, Object... args) {
        String base = fallback != null ? fallback : (key == null ? "" : key);
        return new MutableComponent(formatFallback(base, args));
    }

    private static String formatFallback(String template, Object... args) {
        if (args == null || args.length == 0) {
            return template;
        }
        StringBuilder sb = new StringBuilder(template);
        sb.append('[');
        for (int i = 0; i < args.length; i++) {
            if (i > 0) {
                sb.append(", ");
            }
            sb.append(args[i]);
        }
        sb.append(']');
        return sb.toString();
    }
}
