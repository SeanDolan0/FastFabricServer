// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.RunningOnDifferentThreadException}.
 */
public final class RunningOnDifferentThreadException extends RuntimeException {
    private static final long serialVersionUID = 1L;
    public static final RunningOnDifferentThreadException RUNNING_ON_DIFFERENT_THREAD =
            new RunningOnDifferentThreadException();

    private RunningOnDifferentThreadException() {}

    @Override
    public synchronized Throwable fillInStackTrace() {
        return this;
    }
}
