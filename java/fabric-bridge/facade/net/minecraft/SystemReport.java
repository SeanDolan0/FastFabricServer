// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.SystemReport}.
 */
public class SystemReport {
    private final Map<String, String> entries = new LinkedHashMap<>();

    public SystemReport() {}

    public void setDetail(String key, String value) {
        entries.put(key, value);
    }

    public void setDetail(String key, CrashReportDetail<?> detail) {
        try {
            Object val = detail.call();
            entries.put(key, String.valueOf(val));
        } catch (Exception e) {
            entries.put(key, "ERROR: " + e.getMessage());
        }
    }

    public Map<String, String> getEntries() {
        return Collections.unmodifiableMap(entries);
    }
}
