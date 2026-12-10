use std::sync::Arc;

use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::translation;
use pumpkin_inventory::Inventory;
use pumpkin_util::PermissionLvl;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::permission::{Permission, PermissionDefault, PermissionRegistry};
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::hover::HoverEvent;

use crate::command::argument_builder::{
    ArgumentBuilder, LiteralArgumentBuilder, RequiredArgumentBuilder, argument, command, literal,
};
use crate::command::argument_types::coordinates::block_pos::BlockPosArgumentType;
use crate::command::argument_types::core::integer::IntegerArgumentType;
use crate::command::argument_types::entity::EntityArgumentType;
use crate::command::argument_types::item::ItemStackArgumentType;
use crate::command::argument_types::resource_or_id::{ResourceOrIdArgumentType, ResourceOrInline};
use crate::command::context::command_context::CommandContext;
use crate::command::errors::command_syntax_error::CommandSyntaxError;
use crate::command::errors::error_types::CommandErrorType;
use crate::command::node::dispatcher::CommandDispatcher;
use crate::command::node::{CommandExecutor, CommandExecutorResult};
use crate::entity::EntityBase;
use crate::world::loot::slots::{
    ItemProvider, ItemProviderEnd, SlotCollection, SlotProvider, provide_slots,
};
use crate::world::loot::{LootContextParameters, LootRng, with_session};

const DESCRIPTION: &str = "Modifies items in block or entity inventories.";
const PERMISSION: &str = "minecraft:command.item";

const ERROR_TARGET_NOT_CONTAINER: CommandErrorType<3> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
    translation::java::COMMANDS_ITEM_TARGET_NOT_A_CONTAINER,
);

const ERROR_SOURCE_NOT_CONTAINER: CommandErrorType<3> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_SOURCE_NOT_A_CONTAINER,
    translation::java::COMMANDS_ITEM_SOURCE_NOT_A_CONTAINER,
);

const ERROR_TARGET_NO_SUCH_SLOT: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT,
);

const ERROR_TARGET_NO_SUCH_SLOT_UNNAMED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT_UNNAMED,
    translation::java::COMMANDS_ITEM_TARGET_NO_SUCH_SLOT_UNNAMED,
);

const ERROR_SOURCE_NO_SUCH_SLOT: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_SOURCE_NO_SUCH_SLOT,
    translation::java::COMMANDS_ITEM_SOURCE_NO_SUCH_SLOT,
);

const ERROR_SOURCE_NO_SUCH_SLOT_UNNAMED: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_SOURCE_NO_SUCH_SLOT_UNNAMED,
    translation::java::COMMANDS_ITEM_SOURCE_NO_SUCH_SLOT_UNNAMED,
);

const ERROR_NO_CHANGES: CommandErrorType<0> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_FAILED,
    translation::java::COMMANDS_ITEM_TARGET_FAILED,
);

const ERROR_NO_CHANGES_KNOWN_ITEM: CommandErrorType<1> = CommandErrorType::new(
    translation::java::COMMANDS_ITEM_TARGET_FAILED_KNOWN_ITEM,
    translation::java::COMMANDS_ITEM_TARGET_FAILED_KNOWN_ITEM,
);

/// Which argument an [`ItemAccessor`] is read from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArgSide {
    Target,
    Source,
}

impl ArgSide {
    const fn name(self) -> &'static str {
        match self {
            Self::Target => "target",
            Self::Source => "source",
        }
    }
}

/// How `target` or `source` names the holder of the slots.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HolderKind {
    Entity,
    Block,
}

impl HolderKind {
    pub const ALL: [Self; 2] = [Self::Entity, Self::Block];

    /// `entity <side> …` or `block <side> …`, with `build` adding what follows.
    pub fn wrap(
        self,
        side: ArgSide,
        build: impl FnOnce(RequiredArgumentBuilder) -> RequiredArgumentBuilder,
    ) -> LiteralArgumentBuilder {
        match self {
            Self::Entity => {
                literal("entity").then(build(argument(side.name(), EntityArgumentType::Entities)))
            }
            Self::Block => {
                literal("block").then(build(argument(side.name(), BlockPosArgumentType)))
            }
        }
    }

    /// Vanilla `ItemAccessor.getSlots` over the `slots` argument `slots_name`.
    pub fn with_source_slots<T>(
        self,
        context: &CommandContext,
        slots_name: &str,
        read: impl FnOnce(&SlotCollection<'_>) -> T,
    ) -> Result<T, CommandSyntaxError> {
        let accessor = ItemAccessor::get(context, self, ArgSide::Source)?;
        let slots = ResourceOrIdArgumentType::get(context, slots_name)?;
        let params = command_params(context);
        Ok(read(&SlotCollection::Concat(
            accessor
                .providers()
                .map(|provider| provide_slots(&slots.value, Some(provider), &params))
                .collect(),
        )))
    }
}

/// Vanilla `ItemAccessor`.
enum ItemAccessor {
    Entities(Vec<Arc<dyn EntityBase>>),
    Block(BlockPos, Arc<dyn Inventory>),
}

impl ItemAccessor {
    fn get(
        context: &CommandContext,
        kind: HolderKind,
        side: ArgSide,
    ) -> Result<Self, CommandSyntaxError> {
        if kind == HolderKind::Entity {
            return Ok(Self::Entities(EntityArgumentType::get_entities(
                context,
                side.name(),
            )?));
        }
        let pos = BlockPosArgumentType::get_loaded_block_pos(context, side.name())?;
        let inventory = context
            .source
            .world()
            .get_block_entity(&pos)
            .and_then(crate::block::entities::BlockEntity::get_inventory);
        inventory.map_or_else(
            || {
                let error = match side {
                    ArgSide::Target => &ERROR_TARGET_NOT_CONTAINER,
                    ArgSide::Source => &ERROR_SOURCE_NOT_CONTAINER,
                };
                let [x, y, z] = pos_args(pos);
                Err(error.create_without_context(x, y, z))
            },
            |inventory| Ok(Self::Block(pos, inventory)),
        )
    }

    fn providers(&self) -> impl Iterator<Item = SlotProvider<'_>> {
        let (entities, block) = match self {
            Self::Entities(entities) => (entities.as_slice(), None),
            Self::Block(_, inventory) => (&[][..], Some(inventory)),
        };
        entities
            .iter()
            .map(|entity| SlotProvider::Entity(entity.as_ref()))
            .chain(block.map(SlotProvider::Inventory))
    }

    /// Sends the feedback of a change with `counts` slots changed per target.
    fn send_success(
        &self,
        context: &CommandContext,
        counts: &[i32],
        modify: bool,
        known_item: Option<&ItemStack>,
    ) -> CommandExecutorResult {
        use translation::java as key;

        // Vanilla `CommandResponseTracker` with `NON_ZERO` elements.
        let total: i32 = counts.iter().sum();
        let changed = counts.iter().filter(|count| **count > 0).count();
        let item = known_item.map(item_display_name);
        if changed == 0 {
            return Err(item.map_or_else(
                || ERROR_NO_CHANGES.create_without_context(),
                |item| ERROR_NO_CHANGES_KNOWN_ITEM.create_without_context(item),
            ));
        }

        let (key, mut args) = match self {
            Self::Block(pos, _) => {
                let mut args = vec![TextComponent::text(total.to_string())];
                args.extend(pos_args(*pos));
                let key = match (modify, &item) {
                    (true, _) => key::COMMANDS_ITEM_BLOCK_MODIFY_SUCCESS,
                    (false, None) => key::COMMANDS_ITEM_BLOCK_REPLACE_SUCCESS,
                    (false, Some(_)) => key::COMMANDS_ITEM_BLOCK_REPLACE_SUCCESS_KNOWN_ITEM,
                };
                (key, args)
            }
            Self::Entities(entities) if changed == 1 => {
                let index = counts.iter().position(|count| *count > 0).unwrap_or(0);
                let key = match (modify, &item) {
                    (true, _) => key::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_SINGLE,
                    (false, None) => key::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_SINGLE,
                    (false, Some(_)) => key::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_SINGLE_KNOWN_ITEM,
                };
                let args = vec![
                    TextComponent::text(total.to_string()),
                    entities[index].get_display_name(),
                ];
                (key, args)
            }
            Self::Entities(_) => {
                let key = match (modify, &item) {
                    (true, _) => key::COMMANDS_ITEM_ENTITY_MODIFY_SUCCESS_MULTIPLE,
                    (false, None) => key::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_MULTIPLE,
                    (false, Some(_)) => {
                        key::COMMANDS_ITEM_ENTITY_REPLACE_SUCCESS_MULTIPLE_KNOWN_ITEM
                    }
                };
                (key, vec![TextComponent::text(changed.to_string())])
            }
        };
        args.extend(item);
        context
            .source
            .send_feedback(TextComponent::translate_cross(key, key, args), true);
        Ok(total)
    }
}

fn pos_args(pos: BlockPos) -> [TextComponent; 3] {
    [pos.0.x, pos.0.y, pos.0.z].map(|value| TextComponent::text(value.to_string()))
}

/// Vanilla `ItemStack.getDisplayName`.
fn item_display_name(stack: &ItemStack) -> TextComponent {
    TextComponent::text("[")
        .add_child(stack.item.translated_name())
        .add_child(TextComponent::text("]"))
        .hover_event(HoverEvent::ShowItem {
            id: stack.item.registry_key.to_string().into(),
            count: Some(i32::from(stack.item_count)),
            components: None,
        })
}

/// The loot context of the command's source.
fn command_params<'a>(context: &'a CommandContext) -> LootContextParameters<'a> {
    LootContextParameters {
        world: Some(context.source.world().as_ref()),
        this_entity: context.source.entity.as_deref(),
        position: Some(context.source.position),
        ..Default::default()
    }
}

fn apply_modifier(
    context: &CommandContext,
    stack: ItemStack,
    modifier: &ResourceOrInline,
) -> ItemStack {
    let params = command_params(context);
    let mut stack = LootRng::new(None, 0, params.world).with(|rng| {
        with_session(rng, &params, |session| {
            session.modify(stack, &modifier.value)
        })
    });
    stack.item_count = stack.item_count.min(stack.get_max_stack_size());
    stack
}

fn no_such_slot(
    slots: &ResourceOrInline,
    named: &'static CommandErrorType<1>,
    unnamed: &'static CommandErrorType<0>,
) -> CommandSyntaxError {
    slots.name.as_ref().map_or_else(
        || unnamed.create_without_context(),
        |name| named.create_without_context(TextComponent::text(name.clone())),
    )
}

/// Runs `change` on the target slots of every holder. `change` counts the slots it looked at in
/// its last argument and returns how many it changed.
fn change_targets(
    context: &CommandContext,
    target: HolderKind,
    known_item: Option<&ItemStack>,
    modify: bool,
    mut change: impl FnMut(&SlotCollection<'_>, &mut usize) -> i32,
) -> CommandExecutorResult {
    let accessor = ItemAccessor::get(context, target, ArgSide::Target)?;
    let slots = ResourceOrIdArgumentType::get(context, "slots")?;
    let params = command_params(context);
    let mut selected = 0;
    let counts: Vec<i32> = accessor
        .providers()
        .map(|provider| {
            change(
                &provide_slots(&slots.value, Some(provider), &params),
                &mut selected,
            )
        })
        .collect();
    if selected == 0 {
        return Err(no_such_slot(
            slots,
            &ERROR_TARGET_NO_SUCH_SLOT,
            &ERROR_TARGET_NO_SUCH_SLOT_UNNAMED,
        ));
    }
    accessor.send_success(context, &counts, modify, known_item)
}

/// `replace`, `fill` and `override` only differ in what follows the last item.
fn set_items(
    context: &CommandContext,
    target: HolderKind,
    end: ItemProviderEnd,
    items: Vec<ItemStack>,
    known_item: Option<&ItemStack>,
) -> CommandExecutorResult {
    let mut items = ItemProvider::new(items, end);
    change_targets(context, target, known_item, false, |slots, selected| {
        items.restart();
        slots.replace_items(&mut items, &mut |_| {
            *selected += 1;
            true
        })
    })
}

struct WithExecutor {
    target: HolderKind,
    end: ItemProviderEnd,
    has_count: bool,
}

impl CommandExecutor for WithExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let count = if self.has_count {
            IntegerArgumentType::get(context, "count")? as u8
        } else {
            1
        };
        let stack = ItemStackArgumentType::create(context, "item", count)?;
        set_items(
            context,
            self.target,
            self.end,
            vec![stack.clone()],
            Some(&stack),
        )
    }
}

struct FromExecutor {
    target: HolderKind,
    source: HolderKind,
    end: ItemProviderEnd,
    has_modifier: bool,
}

impl CommandExecutor for FromExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        // A method path is not general enough over the lifetime of `SlotCollection`.
        #[expect(clippy::redundant_closure_for_method_calls)]
        let mut items = self
            .source
            .with_source_slots(context, "sourceSlots", |slots| slots.item_copies())?;
        if self.has_modifier {
            let modifier = ResourceOrIdArgumentType::get(context, "modifier")?;
            items = items
                .into_iter()
                .map(|stack| apply_modifier(context, stack, modifier))
                .collect();
        }
        // `override` clears the target slots when there is no source slot.
        if items.is_empty() && self.end != ItemProviderEnd::Empty {
            return Err(no_such_slot(
                ResourceOrIdArgumentType::get(context, "sourceSlots")?,
                &ERROR_SOURCE_NO_SUCH_SLOT,
                &ERROR_SOURCE_NO_SUCH_SLOT_UNNAMED,
            ));
        }
        set_items(context, self.target, self.end, items, None)
    }
}

struct ModifyExecutor(HolderKind);

impl CommandExecutor for ModifyExecutor {
    fn execute(&self, context: &CommandContext) -> CommandExecutorResult {
        let modifier = ResourceOrIdArgumentType::get(context, "modifier")?;
        change_targets(context, self.0, None, true, |slots, selected| {
            let mut changed = 0;
            slots.modify(
                &mut |slot| {
                    if slot.set(apply_modifier(context, slot.get(), modifier)) {
                        changed += 1;
                    }
                },
                &mut |_| {
                    *selected += 1;
                    true
                },
            );
            changed
        })
    }
}

fn slots_argument(name: &'static str) -> RequiredArgumentBuilder {
    argument(name, ResourceOrIdArgumentType::SlotSource)
}

fn modifier_argument() -> RequiredArgumentBuilder {
    argument("modifier", ResourceOrIdArgumentType::ItemModifier)
}

fn set_items_node(
    name: &'static str,
    target: HolderKind,
    end: ItemProviderEnd,
) -> LiteralArgumentBuilder {
    literal(name).then(target.wrap(ArgSide::Target, |node| {
        let with = argument("item", ItemStackArgumentType)
            .executes(WithExecutor {
                target,
                end,
                has_count: false,
            })
            .then(
                argument("count", IntegerArgumentType::new(1, 99)).executes(WithExecutor {
                    target,
                    end,
                    has_count: true,
                }),
            );
        let mut from = literal("from");
        for source in HolderKind::ALL {
            let executor = |has_modifier| FromExecutor {
                target,
                source,
                end,
                has_modifier,
            };
            from = from.then(source.wrap(ArgSide::Source, |node| {
                node.then(
                    slots_argument("sourceSlots")
                        .executes(executor(false))
                        .then(modifier_argument().executes(executor(true))),
                )
            }));
        }
        node.then(
            slots_argument("slots")
                .then(literal("with").then(with))
                .then(from),
        )
    }))
}

pub fn register(dispatcher: &mut CommandDispatcher, registry: &PermissionRegistry) {
    registry.register_permission_or_panic(Permission::new(
        PERMISSION,
        DESCRIPTION,
        PermissionDefault::Op(PermissionLvl::Two),
    ));

    let mut root = command("item", DESCRIPTION).requires(PERMISSION);
    for target in HolderKind::ALL {
        for (name, end) in [
            ("replace", ItemProviderEnd::Stop),
            ("fill", ItemProviderEnd::Cycle),
            ("override", ItemProviderEnd::Empty),
        ] {
            root = root.then(set_items_node(name, target, end));
        }
        root = root.then(literal("modify").then(target.wrap(ArgSide::Target, |node| {
            node.then(
                slots_argument("slots").then(modifier_argument().executes(ModifyExecutor(target))),
            )
        })));
    }
    dispatcher.register(root);
}
