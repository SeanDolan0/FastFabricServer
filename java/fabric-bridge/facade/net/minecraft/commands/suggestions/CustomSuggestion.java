// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.commands.suggestions;

import com.mojang.brigadier.context.CommandContext;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.brigadier.suggestion.SuggestionProvider;
import com.mojang.brigadier.suggestion.Suggestions;
import com.mojang.brigadier.suggestion.SuggestionsBuilder;
import java.util.concurrent.CompletableFuture;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.commands.suggestions.CustomSuggestion}.
 */
public interface CustomSuggestion {
    static <T> BrigadierWrapper<T> castOrThrow(SuggestionProvider<T> provider) {
        if (provider instanceof BrigadierWrapper<T> wrapper) {
            return wrapper;
        }
        throw new IllegalArgumentException(
                "Expected CustomSuggestion.BrigadierWrapper, got " + provider);
    }

    static CustomSuggestion unwrapOrThrow(SuggestionProvider<?> provider) {
        return castOrThrow(provider).suggestion();
    }

    final class BrigadierWrapper<T> implements SuggestionProvider<T> {
        private final CustomSuggestion suggestion;

        public BrigadierWrapper(CustomSuggestion suggestion) {
            this.suggestion = suggestion;
        }

        public CustomSuggestion suggestion() {
            return suggestion;
        }

        @Override
        public CompletableFuture<Suggestions> getSuggestions(
                CommandContext<T> context, SuggestionsBuilder builder) throws CommandSyntaxException {
            return builder.buildFuture();
        }
    }
}
