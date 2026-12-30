// SPDX-License-Identifier: LGPL-3.0-or-later
package net.minecraft.server.level;

import com.mojang.datafixers.util.Either;
import java.util.List;
import java.util.Objects;
import java.util.OptionalInt;
import java.util.UUID;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.util.Unit;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.MenuProvider;
import net.minecraft.world.attribute.BedRule;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.monster.Monster;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.AbstractBedBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.storage.LevelData;

/**
 * Clean-room façade for Minecraft 26.4.1 {@code net.minecraft.server.level.ServerPlayer}.
 */
public class ServerPlayer extends Player {
    public ServerGamePacketListenerImpl connection;
    private final MinecraftServer server;
    private final UUID uuid;
    private final String name;
    private int containerCounter;

    public ServerPlayer(MinecraftServer server, ServerLevel level, UUID uuid, String name) {
        super(level);
        this.server = Objects.requireNonNull(server, "server");
        this.uuid = Objects.requireNonNull(uuid, "uuid");
        this.name = Objects.requireNonNull(name, "name");
    }

    public MinecraftServer server() {
        return server;
    }

    @Override
    public ServerLevel level() {
        return (ServerLevel) super.level();
    }

    @Override
    public UUID getUUID() {
        return uuid;
    }

    public Component getDisplayName() {
        return Component.literal(name);
    }

    public String getScoreboardName() {
        return name;
    }

    public CommandSourceStack createCommandSourceStack() {
        return new CommandSourceStack(server, level(), this, getDisplayName());
    }

    public void closeContainer() {}

    @Override
    protected void checkFallDamage(boolean onGround, BlockState state, BlockPos pos) {
        new BlockParticleOption(null, state);
    }

    public ItemStack getItemInHand(InteractionHand hand) {
        return ItemStack.EMPTY;
    }

    public GameType calculateGameModeForNewPlayer(GameType gameType) {
        return gameType == null ? GameType.SURVIVAL : gameType;
    }

    public LivingEntity getKillCredit() {
        return null;
    }

    @Override
    public void die(DamageSource source) {
        getKillCredit();
        super.die(source);
    }

    public void triggerDimensionChangeTriggers(ServerLevel level) {}

    public void restoreFrom(ServerPlayer oldPlayer, boolean keepEverything) {}

    public void setRespawnPosition(RespawnConfig config, boolean sendMessage) {}

    @Override
    public Either<BedSleepingProblem, Unit> startSleepInBed(
            AbstractBedBlock bed, BlockState state, BedRule rule, BlockPos pos) {
        if (state != null) {
            state.getValue(AbstractBedBlock.OCCUPIED);
        }
        List<Monster> nearby = List.of();
        if (!nearby.isEmpty()) {
            return Either.left(BedSleepingProblem.NOT_SAFE);
        }
        setRespawnPosition(null, true);
        return Either.right(Unit.INSTANCE);
    }

    public record RespawnConfig(LevelData.RespawnData respawnData, boolean forced) {}

    public OptionalInt openMenu(MenuProvider provider) {
        if (provider == null) {
            return OptionalInt.empty();
        }
        closeContainer();
        int nextId = (containerCounter = containerCounter % 100 + 1);
        AbstractContainerMenu menu = provider.createMenu(nextId, null, this);
        if (menu == null) {
            return OptionalInt.empty();
        }
        if (connection != null) {
            connection.send(null);
        }
        return OptionalInt.of(menu.containerId);
    }
}
