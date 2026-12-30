// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.dedicated;

import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import net.minecraft.CrashReport;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.dedicated.ServerWatchdog}.
 */
public class ServerWatchdog {
    private ServerWatchdog() {}

    public static CrashReport createWatchdogCrashReport(String message, long threadId) {
        ThreadMXBean bean = ManagementFactory.getThreadMXBean();
        ThreadInfo[] infos = bean.dumpAllThreads(true, true);
        StringBuilder dump = new StringBuilder();
        for (ThreadInfo info : infos) {
            dump.append((Object) info);
            dump.append('\n');
        }
        CrashReport report = new CrashReport(message, new Error(dump.toString()));
        report.getSystemReport().setDetail("Thread Dump", dump.toString());
        return report;
    }
}
