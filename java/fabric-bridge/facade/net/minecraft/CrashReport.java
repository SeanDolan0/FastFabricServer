// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.CrashReport}.
 */
public class CrashReport {
    private final String title;
    private final Throwable exception;
    private final SystemReport systemReport = new SystemReport();

    public CrashReport(String title, Throwable exception) {
        this.title = title;
        this.exception = exception;
    }

    public String getTitle() {
        return title;
    }

    public Throwable getException() {
        return exception;
    }

    public SystemReport getSystemReport() {
        return systemReport;
    }
}
