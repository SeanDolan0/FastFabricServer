#!/usr/bin/env python3
"""M3 Batch 5 E2E verification: 25 server-compatible Fabric API 0.170.1+26.4.1 modules together.

22 prior (already green) + Batch 5 (+3):
  fabric-tag-api-v1 (2.1.21+d014d2f6ed)
  fabric-recipe-api-v1 (10.0.26+d014d2f6ed)
  fabric-events-interaction-v0 (5.3.24+d014d2f6ed)

Deferred to Batch 6:
  fabric-entity-events-v1 (6.0.12+d014d2f6ed) — 13 server mixins with 24 @Inject,
  4 @Redirect, @ModifyVariable/@ModifyArg hooks across LivingEntity/ServerPlayer/
  PlayerList/Mob/Player and command execution tasks.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from test_m0 import BridgeSession, assert_no_remap_cache, find_java, find_runtime_dir
from test_m1_stage4_networking import find_fabric_api_jar, find_libs

SCRIPT_DIR = Path(__file__).resolve().parent

MODULES = (
    ("fabric-api-base", "2.2.0"),
    ("fabric-command-api-v2", "4.0.6"),
    ("fabric-lifecycle-events-v1", "4.1.16"),
    ("fabric-networking-api-v1", "6.4.11"),
    ("fabric-registry-sync-v0", "8.1.17"),
    ("fabric-message-api-v1", "7.1.5"),
    ("fabric-mod-protocol-api-v1", "1.0.7"),
    ("fabric-rendering-fluids-v1", "7.0.3"),
    ("fabric-convention-tags-v2", "4.12.6"),
    ("fabric-api-lookup-api-v1", "2.0.32"),
    ("fabric-permission-api-v1", "2.0.7"),
    ("fabric-crash-report-info-v1", "1.0.12"),
    ("fabric-debug-api-v1", "1.0.13"),
    ("fabric-block-getter-api-v2", "2.0.16"),
    ("fabric-resource-loader-v1", "3.1.9"),
    ("fabric-resource-loader-v0", "3.3.37"),
    ("fabric-advancement-api-v1", "1.0.12"),
    ("fabric-creative-tab-api-v1", "5.0.33"),
    ("fabric-loot-api-v3", "4.0.20"),
    ("fabric-menu-api-v1", "2.0.51"),
    ("fabric-dimensions-v1", "5.1.30"),
    ("fabric-serialization-api-v1", "2.0.14"),
    ("fabric-tag-api-v1", "2.1.21"),
    ("fabric-recipe-api-v1", "10.0.26"),
    ("fabric-events-interaction-v0", "5.3.24"),
)


def build_batch5_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-b5-src"
    cls_dir = workdir / "m3-b5-cls"
    (src_dir / "org/fastfabric/m3b5").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b5/Batch5TestMod.java").write_text(
        """package org.fastfabric.m3b5;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.recipe.v1.FabricRecipeAccess;
import net.fabricmc.fabric.api.recipe.v1.FabricRecipeManager;
import net.fabricmc.fabric.api.recipe.v1.ingredient.FabricIngredient;
import net.fabricmc.fabric.api.tag.v1.FabricTagFile;
import net.minecraft.core.HolderSet;
import net.minecraft.core.MappedRegistry;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.PlayerAdvancements;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.level.ServerPlayerGameMode;
import net.minecraft.tags.TagEntry;
import net.minecraft.tags.TagFile;
import net.minecraft.tags.TagKey;
import net.minecraft.tags.TagLoader;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.crafting.CraftingInput;
import net.minecraft.world.item.crafting.CraftingRecipe;
import net.minecraft.world.item.crafting.Ingredient;
import net.minecraft.world.item.crafting.Recipe;
import net.minecraft.world.item.crafting.RecipeManager;
import net.minecraft.world.item.crafting.RecipeMap;
import net.minecraft.world.item.crafting.ShapelessRecipe;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

public final class Batch5TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // 1. fabric-tag-api-v1: TagFileMixin (FabricTagFile injected interface + CODEC),
        //    MappedRegistryMixin ($2, $3, $TagSet$2), TagLoaderMixin
        TagFile tf = new TagFile(List.of(TagEntry.element(Identifier.parse("minecraft:stone"))), false);
        if (!((Object) tf instanceof FabricTagFile ftf)) {
            throw new AssertionError("TagFile missing FabricTagFile");
        }
        if (ftf.remove() == null) {
            throw new AssertionError("FabricTagFile.remove() returned null");
        }
        if (TagFile.CODEC == null) {
            throw new AssertionError("TagFile.CODEC is null");
        }
        ResourceKey<Registry<String>> key = Registries.createRegistryKey("m3b5_test");
        MappedRegistry<String> reg = new MappedRegistry<>(key);
        reg.register(ResourceKey.create(key, Identifier.parse("m3b5:alpha")), "alpha", null);
        reg.bindTags(Map.of(TagKey.create(key, Identifier.parse("m3b5:group")), List.of()));
        if (reg.asLookup() == null) {
            throw new AssertionError("MappedRegistry.asLookup() returned null");
        }
        if (reg.prepareTagReload(Map.of()) == null) {
            throw new AssertionError("MappedRegistry.prepareTagReload() returned null");
        }
        TagLoader<String> loader = new TagLoader<>((id, req) -> java.util.Optional.empty(), "tags/m3b5_test");
        if (loader.build(Map.of()) == null) {
            throw new AssertionError("TagLoader.build() returned null");
        }
        checks.add("tag-api-v1");

        // 2. fabric-recipe-api-v1: IngredientMixin, ShapelessRecipeMixin, RecipeManagerMixin,
        //    RecipeMapMixin, RecipeAccessMixin, ConnectionMixin
        Ingredient ing = Ingredient.of(null);
        if (!((Object) ing instanceof FabricIngredient fi)) {
            throw new AssertionError("Ingredient missing FabricIngredient");
        }
        if (Ingredient.CODEC == null || Ingredient.CONTENTS_STREAM_CODEC == null
                || Ingredient.OPTIONAL_CONTENTS_STREAM_CODEC == null) {
            throw new AssertionError("Ingredient codecs null");
        }
        if (fi.getCustomIngredient() != null) {
            throw new AssertionError("vanilla Ingredient had custom ingredient");
        }
        ShapelessRecipe shapeless = new ShapelessRecipe(
                Recipe.CommonInfo.DEFAULT,
                new CraftingRecipe.CraftingBookInfo(null, ""),
                null,
                List.of(ing));
        if (shapeless.matches(CraftingInput.EMPTY, null)) {
            throw new AssertionError("empty crafting input should not match 1-ingredient recipe");
        }
        RecipeMap map = RecipeMap.create(List.of());
        if (map == null || !map.values().isEmpty()) {
            throw new AssertionError("RecipeMap.create returned unexpected map");
        }
        RecipeManager rm = new RecipeManager(null);
        if (!((Object) rm instanceof FabricRecipeManager frm) || !((Object) rm instanceof FabricRecipeAccess)) {
            throw new AssertionError("RecipeManager missing FabricRecipeManager/FabricRecipeAccess");
        }
        if (frm.getSynchronizedRecipes() == null) {
            throw new AssertionError("getSynchronizedRecipes() returned null");
        }
        Connection conn = new Connection(PacketFlow.SERVERBOUND);
        if (conn.getReceiving() != PacketFlow.SERVERBOUND) {
            throw new AssertionError("Connection sanity failed");
        }
        checks.add("recipe-api-v1");

        // 3. fabric-events-interaction-v0: BlockBehaviour$BlockStateBase, ItemStack,
        //    PlayerAdvancements, ServerPlayer, ServerPlayerGameMode mixins
        DedicatedServer srv = new DedicatedServer();
        net.minecraft.server.level.ServerLevel lvl = new net.minecraft.server.level.ServerLevel(
                srv, ResourceKey.create(Registries.createRegistryKey("dimension"), Identifier.parse("minecraft:overworld")));
        ServerPlayer sp = new ServerPlayer(srv, lvl, java.util.UUID.randomUUID(), "Test");
        BlockState state = new BlockState(new Block());
        net.minecraft.world.phys.BlockHitResult hit = new net.minecraft.world.phys.BlockHitResult(
                net.minecraft.world.phys.Vec3.ZERO,
                net.minecraft.core.Direction.UP,
                new net.minecraft.core.BlockPos(0, 64, 0),
                false);
        if (state.useWithoutItem(lvl, sp, hit) != InteractionResult.PASS) {
            throw new AssertionError("expected PASS from default useWithoutItem");
        }
        if (ItemStack.EMPTY.use(lvl, sp, InteractionHand.MAIN_HAND) != InteractionResult.PASS) {
            throw new AssertionError("expected PASS from EMPTY.use");
        }
        if (sp.calculateGameModeForNewPlayer(GameType.SURVIVAL) != GameType.SURVIVAL) {
            throw new AssertionError("calculateGameModeForNewPlayer unexpected");
        }
        PlayerAdvancements adv = new PlayerAdvancements();
        adv.setPlayer(sp);
        if (!adv.award(null, "test")) {
            throw new AssertionError("PlayerAdvancements.award unexpected");
        }
        ServerPlayerGameMode gm = new ServerPlayerGameMode(sp);
        if (!gm.destroyBlock(new net.minecraft.core.BlockPos(0, 0, 0))) {
            throw new AssertionError("ServerPlayerGameMode.destroyBlock unexpected");
        }
        checks.add("events-interaction-v0");

        System.out.println("M3_BATCH5_OK:" + String.join(",", checks));
    }
}
""",
        encoding="utf-8",
    )

    cp = os.pathsep.join(str(j) for j in compile_jars)
    src_files = [str(p) for p in src_dir.rglob("*.java")]
    subprocess.run(
        [javac, "--release", "25", "-cp", cp, "-d", str(cls_dir), *src_files],
        check=True,
    )

    fmj = {
        "schemaVersion": 1,
        "id": "m3-batch5-test",
        "version": "1.0.0",
        "name": "M3 Batch 5 Verification Mod",
        "environment": "*",
        "entrypoints": {"server": ["org.fastfabric.m3b5.Batch5TestMod"]},
        "depends": {
            "fabricloader": ">=0.20.0",
            "java": ">=25",
            "minecraft": "26.4.1",
            **{mod_id: "*" for mod_id, _ in MODULES},
        },
    }
    with zipfile.ZipFile(out_jar, "w") as zf:
        zf.writestr("fabric.mod.json", json.dumps(fmj, indent=2))
        for p in sorted(cls_dir.rglob("*.class")):
            zf.write(p, p.relative_to(cls_dir).as_posix())


def run_batch5_test() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    parent_mc_libs, brigadier_jar = find_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b5-") as tmp:
        workdir = Path(tmp)
        build_dir = workdir / "build"
        mods_dir = workdir / "mods"
        game_dir = workdir / "game"
        mods_dir.mkdir()
        game_dir.mkdir()

        subprocess.run(
            [
                "bash",
                str(SCRIPT_DIR / "build.sh"),
                "--out",
                str(build_dir),
                "--runtime-dir",
                str(runtime_dir),
            ],
            check=True,
        )

        extracted: list[Path] = []
        with zipfile.ZipFile(fabric_api_jar) as outer:
            names = outer.namelist()
            for mod_id, _ver in MODULES:
                prefix = f"META-INF/jars/{mod_id}-"
                entry = next(n for n in names if n.startswith(prefix) and n.endswith(".jar"))
                dest = mods_dir / Path(entry).name
                dest.write_bytes(outer.read(entry))
                extracted.append(dest)

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        compile_jars = [*runtime_jars, *parent_mc_libs, brigadier_jar, bridge_jar, *extracted]
        build_batch5_test_mod(java_bin, compile_jars, mods_dir / "m3-batch5-test.jar", workdir)

        dfu_jar = next(p for p in parent_mc_libs if p.name.startswith("datafixerupper-"))
        cp_jars = [*runtime_jars, *(p for p in parent_mc_libs if p != dfu_jar), launcher_jar]
        knot_libs = os.pathsep.join([str(brigadier_jar), str(dfu_jar)])
        assert all(p.name != "bridge.jar" for p in cp_jars)
        assert all(p != brigadier_jar and p != dfu_jar for p in cp_jars)

        session = BridgeSession(
            java_bin,
            cp_jars,
            bridge_jar,
            mods_dir,
            game_dir,
            extra_jvm_args=[f"-Dhorizon.fabric.knotLibs={knot_libs}"],
        )
        try:
            ready = session.wait_event("ready")
            assert ready["params"]["protocol"] == 1, ready

            boot = session.call(
                "boot",
                {
                    "mc_version": "26.4.1",
                    "java_version": 25,
                    "mods_dir": str(mods_dir),
                    "bridge_jar": str(bridge_jar),
                    "game_dir": str(game_dir),
                    "side": "server",
                    "runtime_mapping_namespace": "official",
                },
            )
            assert boot.get("ok") is True, f"boot failed: {boot}; events={session.events}"
            mods_by_id = {m["id"]: m for m in boot["result"]["mods"]}
            for mod_id, ver_prefix in MODULES:
                assert mod_id in mods_by_id, f"Missing {mod_id}: {mods_by_id}"
                assert mods_by_id[mod_id]["version"].startswith(ver_prefix), mods_by_id[mod_id]

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            assert any(
                "M3_BATCH5_OK:tag-api-v1,recipe-api-v1,events-interaction-v0" in m
                for m in stdout_logs
            ), f"Missing Batch 5 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print(
        f"PASS: M3 Batch 5 ({len(MODULES)}/38 server Fabric API 0.170.1+26.4.1 modules: "
        "22 prior + tag-api-v1 + recipe-api-v1 + events-interaction-v0 + zero remap cache)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(run_batch5_test())
