import com.google.common.hash.HashCode;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import com.mojang.serialization.DynamicOps;
import java.io.BufferedWriter;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.SectionPos;
import net.minecraft.core.component.DataComponentType;
import net.minecraft.core.component.TypedDataComponent;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.nbt.NbtIo;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.Tag;
import net.minecraft.nbt.TagParser;
import net.minecraft.resources.Identifier;
import net.minecraft.server.Bootstrap;
import net.minecraft.util.HashOps;
import net.minecraft.util.Mth;
import net.minecraft.util.RandomSource;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.ai.attributes.Attribute;
import net.minecraft.world.entity.ai.attributes.DefaultAttributes;
import net.minecraft.world.entity.ai.attributes.RangedAttribute;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Mirror;
import net.minecraft.world.level.block.Rotation;
import net.minecraft.world.level.block.SupportType;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.PositionalRandomFactory;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.phys.shapes.CollisionContext;
import net.minecraft.world.phys.shapes.Shapes;
import net.minecraft.world.phys.shapes.VoxelShape;

/**
 * Calls vanilla functions with many inputs and writes {@code name TAB arguments TAB result} lines, which
 * {@code pumpkin-parity} answers with the Rust code. Floats are written as their raw bits.
 */
public final class Golden {
    private static final int N = 4000;
    private static final Random INPUT = new Random(26_4);
    private static PrintWriter out;

    private Golden() {}

    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        HolderLookup.Provider registries = VanillaRegistries.createReloadableLookup(VanillaRegistries.createWorldLookup());
        BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(registries).forEach(p -> p.apply());
        try (BufferedWriter w = Files.newBufferedWriter(Path.of(args[0]), StandardCharsets.UTF_8)) {
            out = new PrintWriter(w);
            math();
            random();
            positions();
            boxes();
            blockStates();
            blocks();
            items(registries);
            if (args.length > 1) components(registries, Path.of(args[1]));
            entities();
            enchantments(registries);
            biomes(registries);
            out.flush();
        }
        System.exit(0);
    }

    private static void line(String name, String args, Object result) {
        out.println(name + "\t" + args + "\t" + result);
    }

    private static String s(Object... values) {
        StringBuilder b = new StringBuilder();
        for (Object v : values) {
            if (!b.isEmpty()) b.append(' ');
            if (v instanceof Float f) b.append(String.format("%08x", Float.floatToRawIntBits(f)));
            else if (v instanceof Double d) b.append(String.format("%016x", Double.doubleToRawLongBits(d)));
            else b.append(v);
        }
        return b.toString();
    }

    private static final double[] EDGES = {0, -0.0, 1, -1, 0.5, 90, -90, 180, -180, 359.99, 360, 540, 1e-7, 1e-5, 1e9, -1e9, Math.PI};

    private static double number(int i, double range) {
        return i < EDGES.length ? EDGES[i] : (INPUT.nextDouble() * 2 - 1) * range;
    }

    private static void math() {
        for (int i = 0; i < N; i++) {
            double a = number(i, 1000), b = number((i * 7) % (N / 2), 1000), c = (INPUT.nextDouble() * 2 - 1) * 50;
            float x = (float) a, y = (float) b, z = (float) c, t = INPUT.nextFloat() * 1.4F - 0.2F;
            line("sin", s(x), s(Mth.sin(x)));
            line("cos", s(x), s(Mth.cos(x)));
            line("atan2", s(a, b), s(Mth.atan2(a, b)));
            line("wrap_degrees_f32", s(x), s(Mth.wrapDegrees(x)));
            line("wrap_degrees_f64", s(a), s(Mth.wrapDegrees(a)));
            line("wrap_degrees_i32", s((int) a), s(Mth.wrapDegrees((int) a)));
            line("wrap_degrees_90", s(x), s(Mth.wrapDegrees90(x)));
            line("pack_degrees", s(x), s(Mth.packDegrees(x) & 0xFF));
            line("degrees_difference", s(x, y), s(Mth.degreesDifference(x, y)));
            line("degrees_difference_abs", s(x, y), s(Mth.degreesDifferenceAbs(x, y)));
            line("rotate_if_necessary", s(x, y, Math.abs(z)), s(Mth.rotateIfNecessary(x, y, Math.abs(z))));
            line("approach", s(x, y, z), s(Mth.approach(x, y, z)));
            line("approach_degrees", s(x, y, z), s(Mth.approachDegrees(x, y, z)));
            line("fast_inv_sqrt", s(Math.abs(a)), s(Mth.fastInvSqrt(Math.abs(a))));
            line("fast_inv_cube_root", s(Math.abs(x)), s(Mth.fastInvCubeRoot(Math.abs(x))));
            line("floor", s(a), s(Mth.floor(a)));
            line("lerp_f32", s(t, x, y), s(Mth.lerp(t, x, y)));
            line("lerp_f64", s((double) t, a, b), s(Mth.lerp((double) t, a, b)));
            line("clamped_lerp_f64", s((double) t, a, b), s(Mth.clampedLerp((double) t, a, b)));
            line("inverse_lerp_f64", s(c, a, b), s(Mth.inverseLerp(c, a, b)));
            line("map_f64", s(c, a, b, -3.0, 9.0), s(Mth.map(c, a, b, -3.0, 9.0)));
            line("clamped_map_f64", s(c, a, b, -3.0, 9.0), s(Mth.clampedMap(c, a, b, -3.0, 9.0)));
            line("catmullrom", s(t, x, y, z, 2F), s(Mth.catmullrom(t, x, y, z, 2F)));
            line("smoothstep", s(t), s(Mth.smoothstep(t)));
            line("smoothstep_derivative", s(t), s(Mth.smoothstepDerivative(t)));
            line("triangle_wave", s(x, 7F), s(Mth.triangleWave(x, 7F)));
            line("rot_lerp", s(t, x, y), s(Mth.rotLerp(t, x, y)));
            line("rot_lerp_f64", s((double) t, a, b), s(Mth.rotLerp((double) t, a, b)));
            // Radians: vanilla wraps them in a loop that never ends for huge angles.
            line("rot_lerp_rad", s(t, z, y / 100), s(Mth.rotLerpRad(t, z, y / 100)));
            line("quantize", s(a, 16), s(Mth.quantize(a, 16)));
            int p = INPUT.nextInt(100000), q = 1 + INPUT.nextInt(64);
            line("positive_ceil_div", s(p, q), s(Mth.positiveCeilDiv(p, q)));
            line("round_toward", s(p, q), s(Mth.roundToward(p, q)));
            line("ceil_log2", s(p), s(Mth.ceillog2(p)));
            line("smallest_power_of_two", s(p), s(Mth.smallestEncompassingPowerOfTwo(p)));
            if (p > 0) line("floor_log2", s(p), s(Mth.log2(p)));
            Vec3 v = Vec3.directionFromRotation(z, x);
            line("direction_from_rotation", s(z, x), s(v.x, v.y, v.z));
            Vec3 view = Entity.calculateViewVector(z, x);
            line("view_vector", s(z, x), s(view.x, view.y, view.z));
            Vec3 n = new Vec3(a, b, c).normalize();
            line("normalize", s(a, b, c), s(n.x, n.y, n.z));
            line("nearest_direction", s(a, b, c), Direction.getApproximateNearest(a, b, c).get3DDataValue());
        }
    }

    private static void sequence(String name, long seed, RandomSource r) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < 3; i++)
            b.append(s(r.nextInt(), r.nextInt(1 + i * 7), r.nextInt(64), r.nextInt(1 << 30 | 5), r.nextLong(), r.nextBoolean(), r.nextFloat(), r.nextDouble(), r.nextGaussian())).append(' ');
        PositionalRandomFactory factory = r.forkPositional();
        b.append(s(factory.at(12, -40, (int) seed).nextLong(), factory.fromHashOf("minecraft:test").nextLong(), r.fork().nextLong(), r.nextGaussian()));
        line(name, s(seed), b);
    }

    private static void random() {
        for (int i = 0; i < 1000; i++) {
            long seed = i < 4 ? i - 1 : INPUT.nextLong();
            int x = INPUT.nextInt(4_000_000) - 2_000_000, z = INPUT.nextInt(4_000_000) - 2_000_000, k = INPUT.nextInt(200);
            sequence("random_legacy", seed, new LegacyRandomSource(seed));
            sequence("random_xoroshiro", seed, new XoroshiroRandomSource(seed));
            sequence("random_worldgen", seed, new WorldgenRandom(new XoroshiroRandomSource(seed)));
            WorldgenRandom w = new WorldgenRandom(new XoroshiroRandomSource(0));
            line("decoration_seed", s(seed, x, z), w.setDecorationSeed(seed, x, z));
            w.setFeatureSeed(seed, k, k % 11);
            line("feature_seed", s(seed, k, k % 11), w.nextLong());
            WorldgenRandom l = new WorldgenRandom(new LegacyRandomSource(0));
            l.setLargeFeatureSeed(seed, x, z);
            line("large_feature_seed", s(seed, x, z), l.nextLong());
            l.setLargeFeatureWithSalt(seed, x, z, k);
            line("large_feature_with_salt", s(seed, x, z, k), l.nextLong());
            line("slime_chunk", s(x, z, seed, 987234911L), WorldgenRandom.seedSlimeChunk(x, z, seed, 987234911L).nextInt(10));
        }
    }

    private static void positions() {
        for (int i = 0; i < N; i++) {
            int x = INPUT.nextInt(60_000_000) - 30_000_000, y = INPUT.nextInt(4096) - 2048, z = INPUT.nextInt(60_000_000) - 30_000_000;
            BlockPos pos = new BlockPos(x, y, z);
            line("position_seed", s(x, y, z), Mth.getSeed(x, y, z));
            line("block_pos_long", s(x, y, z), pos.asLong());
            line("section_relative", s(x, y, z), SectionPos.sectionRelativePos(pos));
            line("section_long", s(x >> 4, y >> 4, z >> 4), SectionPos.asLong(x >> 4, y >> 4, z >> 4));
            line("chunk_pos", s(x, y, z), s(ChunkPos.getX(ChunkPos.containing(pos).pack()), ChunkPos.getZ(ChunkPos.containing(pos).pack())));
        }
    }

    private static double near() {
        // Mostly on a 1/16 grid, where touching faces and edges matter.
        return INPUT.nextInt(4) == 0 ? INPUT.nextDouble() * 3 - 1 : (INPUT.nextInt(48) - 16) / 16.0;
    }

    private static AABB box() {
        return new AABB(near(), near(), near(), near(), near(), near());
    }

    private static String s(AABB b) {
        return s(b.minX, b.minY, b.minZ, b.maxX, b.maxY, b.maxZ);
    }

    private static void boxes() {
        for (int i = 0; i < N * 4; i++) {
            AABB a = box(), b = box();
            Vec3 from = new Vec3(near(), near(), near()), to = new Vec3(near(), near(), near());
            line("box_intersects", s(a) + " " + s(b), a.intersects(b));
            line("box_clip", s(a) + " " + s(from.x, from.y, from.z, to.x, to.y, to.z), a.clip(from, to).map(v -> s(v.x, v.y, v.z)).orElse("-"));
            line("box_distance", s(a) + " " + s(from.x, from.y, from.z), s(a.distanceToSqr(from)));
            if (b.getXsize() < 1e-6 || b.getYsize() < 1e-6 || b.getZsize() < 1e-6) continue;
            double distance = near();
            for (Direction.Axis axis : Direction.Axis.values())
                line("box_collide", axis.ordinal() + " " + s(a) + " " + s(b) + " " + s(distance), s(Shapes.collide(axis, a, List.of(Shapes.create(b)), distance)));
        }
    }

    private static String s(VoxelShape shape) {
        StringBuilder b = new StringBuilder();
        // Sorted: the order of the boxes means nothing.
        shape.toAabbs().stream().map(Golden::s).sorted().forEach(x -> b.append(x).append(';'));
        return b.toString();
    }

    private static void blockStates() {
        EmptyBlockGetter world = EmptyBlockGetter.INSTANCE;
        BlockPos zero = BlockPos.ZERO, away = new BlockPos(1234, 70, -987);
        for (Block block : BuiltInRegistries.BLOCK)
            for (BlockState state : block.getStateDefinition().getPossibleStates()) {
                String id = Integer.toString(Block.getId(state));
                line("state_block", id, BuiltInRegistries.BLOCK.getKey(block).getPath());
                line("state_light", id, state.getLightEmission());
                line("state_opacity", id, state.getLightDampening());
                line("state_hardness", id, s(state.getDestroySpeed(world, zero)));
                line("state_piston", id, state.getPistonPushReaction());
                line("state_air", id, state.isAir());
                line("state_burnable", id, state.ignitedByLava());
                line("state_liquid", id, state.liquid());
                line("state_has_fluid", id, !state.getFluidState().isEmpty());
                line("state_replaceable", id, state.canBeReplaced());
                line("state_solid", id, state.isSolid());
                line("state_solid_render", id, state.isSolidRender());
                line("state_can_occlude", id, state.canOcclude());
                line("state_analog_output", id, state.hasAnalogOutputSignal());
                line("state_block_entity", id, state.hasBlockEntity());
                line("state_random_ticks", id, state.isRandomlyTicking());
                line("state_tool_required", id, state.requiresCorrectToolForDrops());
                line("state_conductor", id, state.isRedstoneConductor(world, zero));
                line("state_shape_occlusion", id, state.useShapeForLightOcclusion());
                line("state_collision_full", id, state.isCollisionShapeFullBlock(world, zero));
                line("state_instrument", id, state.instrument().getSerializedName().replace("_", ""));
                StringBuilder sturdy = new StringBuilder(), center = new StringBuilder();
                for (Direction d : Direction.values()) {
                    sturdy.append(state.isFaceSturdy(world, zero, d) ? 1 : 0);
                    if (d.getAxis() == Direction.Axis.Y) center.append(state.isFaceSturdy(world, zero, d, SupportType.CENTER) ? 1 : 0);
                }
                line("state_sturdy", id, sturdy);
                line("state_center_support", id, center);
                line("state_collision", id, s(state.getCollisionShape(world, zero, CollisionContext.empty())));
                line("state_outline", id, s(state.getShape(world, zero, CollisionContext.empty())));
                if (state.hasOffsetFunction()) {
                    line("state_collision_at", id + " " + s(away.getX(), away.getY(), away.getZ()), s(state.getCollisionShape(world, away, CollisionContext.empty())));
                    line("state_outline_at", id + " " + s(away.getX(), away.getY(), away.getZ()), s(state.getShape(world, away, CollisionContext.empty())));
                }
                for (Rotation r : Rotation.values()) line("state_rotate", id + " " + r.ordinal(), Block.getId(state.rotate(r)));
                for (Mirror m : Mirror.values()) line("state_mirror", id + " " + m.ordinal(), Block.getId(state.mirror(m)));
            }
    }

    private static void blocks() {
        for (Block block : BuiltInRegistries.BLOCK) {
            String id = BuiltInRegistries.BLOCK.getKey(block).getPath();
            line("block_resistance", id, s(block.getExplosionResistance()));
            line("block_friction", id, s(block.getFriction()));
            line("block_speed", id, s(block.getSpeedFactor()));
            line("block_jump", id, s(block.getJumpFactor()));
            line("block_bounce", id, s(block.getBounceRestitution()));
            line("block_fall_reduction", id, s(block.getFallDistanceReduction()));
            line("block_default_state", id, Block.getId(block.defaultBlockState()));
        }
    }

    private static void items(HolderLookup.Provider registries) {
        DynamicOps<HashCode> ops = registries.createSerializationContext(HashOps.CRC32C_INSTANCE);
        for (Item item : BuiltInRegistries.ITEM) {
            String id = BuiltInRegistries.ITEM.getKey(item).getPath();
            line("item_id", id, BuiltInRegistries.ITEM.getId(item));
            var remainder = item.getCraftingRemainder();
            line("item_remainder", id, remainder == null ? "-" : BuiltInRegistries.ITEM.getKey(remainder.item().value()).getPath());
            TreeMap<String, TypedDataComponent<?>> components = new TreeMap<>();
            for (TypedDataComponent<?> c : item.components()) components.put(BuiltInRegistries.DATA_COMPONENT_TYPE.getKey(c.type()).getPath(), c);
            line("item_components", id, String.join(",", components.keySet()));
            components.forEach((name, c) -> {
                // Transient components have no codec and are never hashed.
                if (c.type().codec() != null) line("item_component_hash", id + " " + name, c.encodeValue(ops).getOrThrow().asInt());
            });
        }
    }

    /** The component values of {@code components.txt} as written there and as vanilla saves them. */
    private static void components(HolderLookup.Provider registries, Path samples) throws IOException {
        DynamicOps<Tag> nbt = registries.createSerializationContext(NbtOps.INSTANCE);
        DynamicOps<HashCode> hash = registries.createSerializationContext(HashOps.CRC32C_INSTANCE);
        for (Item item : BuiltInRegistries.ITEM)
            for (TypedDataComponent<?> c : item.components())
                if (c.type().codec() != null) component(BuiltInRegistries.DATA_COMPONENT_TYPE.getKey(c.type()).getPath(), c.type(), c.encodeValue(nbt).getOrThrow(), nbt, hash);
        for (String sample : Files.readAllLines(samples)) {
            String name = sample.substring(0, sample.indexOf('|'));
            try {
                Tag input = TagParser.create(NbtOps.INSTANCE).parseFully(sample.substring(name.length() + 1));
                component(name, BuiltInRegistries.DATA_COMPONENT_TYPE.getValue(Identifier.withDefaultNamespace(name)), input, nbt, hash);
            } catch (RuntimeException | CommandSyntaxException e) {
                System.err.println("sample " + sample + ": " + e);
            }
        }
    }

    private static final Set<String> SAVED = new HashSet<>();
    private static final Set<String> READ = new HashSet<>();

    private static <T> void component(String name, DataComponentType<T> type, Tag input, DynamicOps<Tag> nbt, DynamicOps<HashCode> hash) throws IOException {
        var read = type.codecOrThrow().parse(nbt, input);
        if (read.isError()) {
            System.err.println("sample " + name + " " + input + ": " + read.error().get().message());
            return;
        }
        T value = read.getOrThrow();
        int expected = type.codecOrThrow().encodeStart(hash, value).getOrThrow().asInt();
        Tag saved = type.codecOrThrow().encodeStart(nbt, value).getOrThrow();
        if (READ.add(name + input)) line("component_hash", name + " " + hex(input), expected);
        // The last argument is only there to be read.
        if (SAVED.add(name + saved)) line("component_saved", name + " " + hex(saved) + " " + saved.toString().replaceAll("[\t\n]", " "), "same");
    }

    private static String hex(Tag tag) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        NbtIo.writeAnyTag(tag, new DataOutputStream(bytes));
        return HexFormat.of().formatHex(bytes.toByteArray());
    }

    @SuppressWarnings("unchecked")
    private static void entities() {
        for (Attribute a : BuiltInRegistries.ATTRIBUTE)
            if (a instanceof RangedAttribute r)
                line("attribute", BuiltInRegistries.ATTRIBUTE.getKey(a).getPath(), s(r.getDefaultValue(), r.getMinValue(), r.getMaxValue(), r.isClientSyncable()));
        for (EntityType<?> type : BuiltInRegistries.ENTITY_TYPE) {
            String id = BuiltInRegistries.ENTITY_TYPE.getKey(type).getPath();
            line("entity_size", id, s(type.getDimensions().width(), type.getDimensions().height(), type.getDimensions().eyeHeight()));
            line("entity_fire_immune", id, type.fireImmune());
            line("entity_summonable", id, type.canSummon());
            line("entity_saveable", id, type.canSerialize());
            line("entity_tracking", id, s(type.clientTrackingRange(), type.updateInterval(), type.trackDeltas()));
            line("entity_category", id, s(type.getCategory().getMaxInstancesPerChunk(), type.getCategory().isFriendly(), type.getCategory().isPersistent(), type.getCategory().getDespawnDistance()));
            if (!DefaultAttributes.hasSupplier(type)) continue;
            var supplier = DefaultAttributes.getSupplier((EntityType<? extends LivingEntity>) type);
            StringBuilder b = new StringBuilder();
            BuiltInRegistries.ATTRIBUTE.listElements().sorted((x, y) -> x.key().identifier().compareTo(y.key().identifier())).forEach(a -> {
                if (supplier.hasAttribute(a)) b.append(a.key().identifier().getPath()).append('=').append(s(supplier.getBaseValue(a))).append(';');
            });
            line("entity_attributes", id, b);
        }
    }

    private static void enchantments(HolderLookup.Provider registries) {
        registries.lookupOrThrow(Registries.ENCHANTMENT).listElements().forEach(h -> {
            String id = h.key().identifier().getPath();
            var e = h.value();
            line("enchantment", id, s(e.getWeight(), e.getAnvilCost(), e.getMaxLevel()));
            for (int level = 1; level <= e.getMaxLevel(); level++) line("enchantment_cost", s(id, level), s(e.getMinCost(level), e.getMaxCost(level)));
        });
    }

    private static void biomes(HolderLookup.Provider registries) {
        registries.lookupOrThrow(Registries.BIOME).listElements().forEach(h -> {
            String id = h.key().identifier().getPath();
            var biome = h.value();
            line("biome", id, s(biome.getBaseTemperature(), biome.hasPrecipitation()));
            for (int i = 0; i < 400; i++) {
                int x = INPUT.nextInt(20000) - 10000, y = INPUT.nextInt(320), z = INPUT.nextInt(20000) - 10000;
                line("biome_warm_enough_to_rain", s(id, x, y, z, 63), biome.warmEnoughToRain(new BlockPos(x, y, z), 63));
            }
        });
    }
}
