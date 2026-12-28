use std::sync::Arc;

use pumpkin_data::configured_feature::ConfiguredFeature;
use pumpkin_data::placed_feature::PlacedFeature;
use pumpkin_data::structures::{Structure, StructureKeys, StructureType};
use pumpkin_data::translation;
use pumpkin_data::{Mirror, Rotation};
use pumpkin_util::PermissionLvl;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::random::RandomGenerator;
use pumpkin_util::random::legacy_rand::LegacyRand;
use pumpkin_util::random::xoroshiro128::Xoroshiro;
use pumpkin_util::text::TextComponent;
use pumpkin_world::generation::feature::configured_features::CONFIGURED_FEATURES;
use pumpkin_world::generation::height_limit::HeightLimitView;
use pumpkin_world::generation::proto_chunk::ProtoChunk;
use pumpkin_world::generation::structure::structures::jigsaw::{
    PoolElementStructurePiece, place_pool_element_templates,
};
use pumpkin_world::generation::structure::template::{
    RegionPlacer, StructurePlaceSettings, StructureProcessor, TemplatePlacement,
    place_template_with_options,
};
use pumpkin_world::generation::structure::{generate_jigsaw_at, generate_structure_at};

use crate::block::entities::structure_block::{
    create_structure_seed, load_or_cache_structure_template,
};
use crate::command::argument_builder::{ArgumentBuilder, argument, command, literal};
use crate::command::argument_types::argument_type::JavaClientArgumentType;
use crate::command::argument_types::coordinates::block_pos::{
    BlockPosArgumentType, NOT_LOADED_ERROR_TYPE,
};
use crate::command::argument_types::core::float::FloatArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::identifier::IdentifierArgumentType;
use crate::command::argument_types::registry_id::RegistryIdArgumentType;
use crate::command::argument_types::resource_or_tag::ERROR_UNKNOWN_RESOURCE;
use crate::command::argument_types::template::TemplateNameArgumentType;
use crate::command::argument_types::template_transform::{
    TemplateMirrorArgumentType, TemplateRotationArgumentType,
};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::world::World;
use crate::world::generation_cache::WorldGenerationCache;

const DESCRIPTION: &str = "Places a feature, jigsaw, structure or template in the world.";
const PERMISSION: &str = "minecraft:command.place";

static FEATURE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_PLACE_FEATURE_FAILED,
    "commands.place.feature.failed",
);
static JIGSAW_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_PLACE_JIGSAW_FAILED,
    "commands.place.jigsaw.failed",
);
static STRUCTURE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_PLACE_STRUCTURE_FAILED,
    "commands.place.structure.failed",
);
static TEMPLATE_NOT_FOUND: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_PLACE_TEMPLATE_INVALID,
    "commands.place.template.invalid",
);
static TEMPLATE_FAILED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_PLACE_TEMPLATE_FAILED,
    "commands.place.template.failed",
);

fn unknown_resource(name: &str, registry: &'static str) -> CommandSyntaxError {
    ERROR_UNKNOWN_RESOURCE.create_without_context(
        TextComponent::text(name.to_string()),
        TextComponent::text(registry),
    )
}

/// The position argument, or the source's position for the form without one.
fn position(
    context: &CommandContext,
    argument: Option<&str>,
) -> Result<BlockPos, CommandSyntaxError> {
    argument.map_or_else(
        || Ok(BlockPos::floored_v(context.source.position)),
        |name| BlockPosArgumentType::get_loaded_block_pos(context, name),
    )
}

/// Vanilla's `checkLoaded`: every chunk between the two must be loaded.
fn check_loaded(
    world: &World,
    min: Vector2<i32>,
    max: Vector2<i32>,
) -> Result<(), CommandSyntaxError> {
    for z in min.y..=max.y {
        for x in min.x..=max.x {
            if world
                .level
                .read_chunk_sync(&Vector2::new(x, z), |_| ())
                .is_none()
            {
                return Err(NOT_LOADED_ERROR_TYPE.create_without_context());
            }
        }
    }
    Ok(())
}

/// The world around the chunk for generation code to write to.
fn generation_cache(
    world: &Arc<World>,
    chunk: Vector2<i32>,
) -> Result<WorldGenerationCache, CommandSyntaxError> {
    WorldGenerationCache::with_chunk(world.clone(), chunk)
        .ok_or_else(|| NOT_LOADED_ERROR_TYPE.create_without_context())
}

/// Stands in for the level's random, which no seed decides in vanilla either.
fn level_random() -> RandomGenerator {
    RandomGenerator::Xoroshiro(Xoroshiro::from_seed(rand::random()))
}

struct PlaceFeatureExecutor(Option<&'static str>);

impl CommandExecutor for PlaceFeatureExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name = context.get_argument::<Identifier>("feature")?.to_string();
        let feature = ConfiguredFeature::from_name(&name)
            .and_then(|key| CONFIGURED_FEATURES.get(&key))
            .or_else(|| pumpkin_world::generation::datapack::feature::new_configured_feature(&name))
            .ok_or_else(|| unknown_resource(&name, "minecraft:worldgen/feature"))?;
        let pos = position(context, self.0)?;

        let world = context.world();
        let chunk = pos.chunk_position();
        check_loaded(
            world,
            Vector2::new(chunk.x - 1, chunk.y - 1),
            Vector2::new(chunk.x + 1, chunk.y + 1),
        )?;

        let portal = world.level.world_portal.load_full();
        let Some(portal) = portal.as_ref() else {
            return Err(FEATURE_FAILED.create_without_context());
        };
        let mut cache = generation_cache(world, chunk)?;
        let (min_y, height) = (cache.bottom_y(), cache.height());
        // Only a biome filter of a nested placement asks for the placed feature.
        let placed = PlacedFeature::from_name(&name).unwrap_or(PlacedFeature::Acacia);
        if !feature.generate(
            &mut cache,
            &**portal,
            min_y,
            height,
            placed,
            &mut level_random(),
            pos,
        ) {
            return Err(FEATURE_FAILED.create_without_context());
        }
        cache.apply();

        context.source.send_feedback(
            pumpkin_macros::translate_cross!(
                translation::java::COMMANDS_PLACE_FEATURE_SUCCESS,
                translation::bedrock::COMMANDS_PLACE_SUCCESS,
                TextComponent::text(name),
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string())
            ),
            true,
        );
        Ok(1)
    }
}

/// Vanilla `JigsawPlacement.generateJigsaw`, for `/place jigsaw` and the jigsaw block's button:
/// whether a structure started at `pos`.
pub fn generate_jigsaw(
    world: &Arc<World>,
    pool: &str,
    target: &str,
    max_depth: i32,
    pos: BlockPos,
    keep_jigsaws: bool,
) -> Result<bool, CommandSyntaxError> {
    let seed = world.level.seed.0 as i64;
    let Some(start) = generate_jigsaw_at(
        &world.level.world_gen.load(),
        seed,
        pool,
        target,
        max_depth,
        pos,
    ) else {
        return Ok(false);
    };

    let portal = world.level.world_portal.load_full();
    let mut random = level_random();
    let mut cache = generation_cache(world, pos.chunk_position())?;
    {
        let collector = start
            .collector
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for piece in collector
            .pieces
            .iter()
            .filter_map(|piece| piece.as_any().downcast_ref::<PoolElementStructurePiece>())
        {
            place_pool_element_templates(
                piece,
                &mut RegionPlacer(&mut cache),
                None,
                keep_jigsaws,
                seed,
            );
            if let Some(portal) = portal.as_ref() {
                piece.place_feature(&mut cache, &**portal, &mut random);
            }
        }
    }
    cache.apply_structure(true, false);
    Ok(true)
}

struct PlaceJigsawExecutor(Option<&'static str>);

impl CommandExecutor for PlaceJigsawExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let pool = context.get_argument::<Identifier>("pool")?.to_string();
        let target = context.get_argument::<Identifier>("target")?.to_string();
        let max_depth = *context.get_argument::<i32>("max_depth")?;
        let pos = position(context, self.0)?;

        let world = context.world();
        let chunk = pos.chunk_position();
        check_loaded(world, chunk, chunk)?;

        if !generate_jigsaw(world, &pool, &target, max_depth, pos, false)? {
            return Err(JIGSAW_FAILED.create_without_context());
        }

        context.source.send_feedback(
            pumpkin_macros::translate_cross!(
                translation::java::COMMANDS_PLACE_JIGSAW_SUCCESS,
                translation::bedrock::COMMANDS_PLACE_SUCCESS,
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string())
            ),
            true,
        );
        Ok(1)
    }
}

struct PlaceStructureExecutor(Option<&'static str>);

impl CommandExecutor for PlaceStructureExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name = context.get_argument::<Identifier>("structure")?.to_string();
        let key = StructureKeys::from_name(&name)
            .ok_or_else(|| unknown_resource(&name, "minecraft:worldgen/structure"))?;
        let pos = position(context, self.0)?;

        let world = context.world();
        let seed = world.level.seed.0 as i64;
        let chunk = pos.chunk_position();
        let start =
            generate_structure_at(&world.level.world_gen.load(), key, seed, chunk.x, chunk.y)
                .ok_or_else(|| STRUCTURE_FAILED.create_without_context())?;

        let bounds = start.get_bounding_box();
        let min = Vector2::new(bounds.min.x >> 4, bounds.min.z >> 4);
        let max = Vector2::new(bounds.max.x >> 4, bounds.max.z >> 4);
        check_loaded(world, min, max)?;

        let portal = world.level.world_portal.load_full();
        let Some(portal) = portal.as_ref() else {
            return Err(STRUCTURE_FAILED.create_without_context());
        };
        // Jigsaw pieces are placed with `UPDATE_KNOWN_SHAPE`, the others are not.
        let known_shape = Structure::get(&key).structure_type == StructureType::Jigsaw;
        let mut random = level_random();
        for z in min.y..=max.y {
            for x in min.x..=max.x {
                let mut cache = generation_cache(world, Vector2::new(x, z))?;
                ProtoChunk::share_region_heights(&mut cache);
                start
                    .collector
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .generate_in_chunk(&mut cache, &**portal, &mut random, seed);
                cache.apply_structure(known_shape, false);
            }
        }

        context.source.send_feedback(
            pumpkin_macros::translate_cross!(
                translation::java::COMMANDS_PLACE_STRUCTURE_SUCCESS,
                translation::bedrock::COMMANDS_PLACE_SUCCESS,
                TextComponent::text(name),
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string())
            ),
            true,
        );
        Ok(1)
    }
}

/// The optional arguments of `/place template` the executed form has; each needs those before it.
#[derive(Clone, Copy, Default)]
struct PlaceTemplateExecutor {
    pos: bool,
    rotation: bool,
    mirror: bool,
    integrity: bool,
    seed: bool,
    strict: bool,
}

impl CommandExecutor for PlaceTemplateExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let name = context.get_argument::<String>("template")?.clone();
        let pos = position(context, self.pos.then_some("pos"))?;
        let rotation = if self.rotation {
            TemplateRotationArgumentType::get(context, "rotation")?
        } else {
            Rotation::None
        };
        let mirror = if self.mirror {
            TemplateMirrorArgumentType::get(context, "mirror")?
        } else {
            Mirror::None
        };
        let integrity = if self.integrity {
            FloatArgumentType::get(context, "integrity")?
        } else {
            1.0
        };
        let seed = if self.seed {
            IntegerArgumentType::get(context, "seed")?
        } else {
            0
        };

        let world = context.world();
        let template = load_or_cache_structure_template(world, &name).ok_or_else(|| {
            TEMPLATE_NOT_FOUND.create_without_context(TextComponent::text(name.clone()))
        })?;
        let chunk = pos.chunk_position();
        check_loaded(
            world,
            chunk,
            Vector2::new(
                (pos.0.x + template.size.x) >> 4,
                (pos.0.z + template.size.z) >> 4,
            ),
        )?;

        let mut settings = StructurePlaceSettings::new()
            .set_mirror(mirror)
            .set_rotation(rotation)
            .set_known_shape(self.strict);
        if integrity < 1.0 {
            settings = settings
                .add_processor(StructureProcessor::BlockRot {
                    integrity,
                    rottable_blocks: None,
                })
                .set_shared_random(true);
        }
        let mut random = RandomGenerator::Legacy(LegacyRand::from_seed(create_structure_seed(
            i64::from(seed),
        )));
        let mut cache = generation_cache(world, chunk)?;
        if !place_template_with_options(
            &mut RegionPlacer(&mut cache),
            &template,
            pos.0,
            &settings,
            &mut random,
            TemplatePlacement {
                reference: pos.0,
                level_seed: world.level.seed.0 as i64,
                skip_air: false,
                // Only pool elements turn jigsaw blocks into their final state.
                keep_jigsaws: true,
            },
        ) {
            return Err(TEMPLATE_FAILED.create_without_context());
        }
        cache.apply_structure(self.strict, self.strict);

        context.source.send_feedback(
            pumpkin_macros::translate_cross!(
                translation::java::COMMANDS_PLACE_TEMPLATE_SUCCESS,
                translation::bedrock::COMMANDS_PLACE_SUCCESS,
                TextComponent::text(name),
                TextComponent::text(pos.0.x.to_string()),
                TextComponent::text(pos.0.y.to_string()),
                TextComponent::text(pos.0.z.to_string())
            ),
            true,
        );
        Ok(1)
    }
}

fn template_pool_argument() -> RegistryIdArgumentType {
    RegistryIdArgumentType::with_names(
        JavaClientArgumentType::ResourceKey {
            identifier: Identifier::vanilla_static("worldgen/template_pool"),
        },
        || {
            pumpkin_world::generation::structure::template::all_pool_names()
                .iter()
                .map(|name| format!("minecraft:{name}"))
                .collect()
        },
        &["minecraft:village/plains/houses"],
    )
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let template = PlaceTemplateExecutor::default();
    let at_pos = PlaceTemplateExecutor {
        pos: true,
        ..template
    };
    let rotated = PlaceTemplateExecutor {
        rotation: true,
        ..at_pos
    };
    let mirrored = PlaceTemplateExecutor {
        mirror: true,
        ..rotated
    };
    let with_integrity = PlaceTemplateExecutor {
        integrity: true,
        ..mirrored
    };
    let seeded = PlaceTemplateExecutor {
        seed: true,
        ..with_integrity
    };
    let strict = PlaceTemplateExecutor {
        strict: true,
        ..seeded
    };

    let seed_argument = argument("seed", IntegerArgumentType::any())
        .executes(seeded)
        .then(literal("strict").executes(strict));
    let integrity_argument = argument("integrity", FloatArgumentType::new(0.0, 1.0))
        .executes(with_integrity)
        .then(seed_argument);
    let mirror_argument = argument("mirror", TemplateMirrorArgumentType)
        .executes(mirrored)
        .then(integrity_argument);
    let rotation_argument = argument("rotation", TemplateRotationArgumentType)
        .executes(rotated)
        .then(mirror_argument);

    dispatcher.register(
        command("place", DESCRIPTION)
            .requires(PERMISSION)
            .then(
                literal("feature").then(
                    argument("feature", RegistryIdArgumentType::feature())
                        .executes(PlaceFeatureExecutor(None))
                        .then(
                            argument("pos", BlockPosArgumentType)
                                .executes(PlaceFeatureExecutor(Some("pos"))),
                        ),
                ),
            )
            .then(
                literal("jigsaw").then(
                    argument("pool", template_pool_argument()).then(
                        argument("target", IdentifierArgumentType).then(
                            argument("max_depth", IntegerArgumentType::new(1, 20))
                                .executes(PlaceJigsawExecutor(None))
                                .then(
                                    argument("position", BlockPosArgumentType)
                                        .executes(PlaceJigsawExecutor(Some("position"))),
                                ),
                        ),
                    ),
                ),
            )
            .then(
                literal("structure").then(
                    argument("structure", RegistryIdArgumentType::structure())
                        .executes(PlaceStructureExecutor(None))
                        .then(
                            argument("pos", BlockPosArgumentType)
                                .executes(PlaceStructureExecutor(Some("pos"))),
                        ),
                ),
            )
            .then(
                literal("template").then(
                    argument("template", TemplateNameArgumentType)
                        .executes(template)
                        .then(
                            argument("pos", BlockPosArgumentType)
                                .executes(at_pos)
                                .then(rotation_argument),
                        ),
                ),
            ),
    );
}
