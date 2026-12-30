// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft;

import java.util.concurrent.Callable;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.CrashReportDetail}.
 */
@FunctionalInterface
public interface CrashReportDetail<T> extends Callable<T> {}
