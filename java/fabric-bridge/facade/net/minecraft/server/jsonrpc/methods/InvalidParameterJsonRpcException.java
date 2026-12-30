// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.jsonrpc.methods;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.server.jsonrpc.methods.InvalidParameterJsonRpcException}.
 */
public class InvalidParameterJsonRpcException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    public InvalidParameterJsonRpcException(String message) {
        super(message);
    }
}
