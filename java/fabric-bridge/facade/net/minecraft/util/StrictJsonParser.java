// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.util;

import com.google.gson.JsonElement;
import com.google.gson.JsonParser;
import java.io.Reader;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.util.StrictJsonParser}.
 */
public final class StrictJsonParser {
    private StrictJsonParser() {}

    public static JsonElement parse(Reader reader) {
        return JsonParser.parseReader(reader);
    }

    public static JsonElement parse(String json) {
        return JsonParser.parseString(json);
    }
}
