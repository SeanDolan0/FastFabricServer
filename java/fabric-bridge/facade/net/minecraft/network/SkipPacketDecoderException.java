// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.network;

import io.netty.handler.codec.DecoderException;

/**
 * Clean-room façade for Minecraft 26.4.1
 * {@code net.minecraft.network.SkipPacketDecoderException}.
 */
public class SkipPacketDecoderException extends DecoderException {
    private static final long serialVersionUID = 1L;

    public SkipPacketDecoderException(String message) {
        super(message);
    }

    public SkipPacketDecoderException(Throwable cause) {
        super(cause);
    }

    public SkipPacketDecoderException(String message, Throwable cause) {
        super(message, cause);
    }
}
