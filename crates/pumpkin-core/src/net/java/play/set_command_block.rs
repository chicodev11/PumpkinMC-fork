#[allow(clippy::wildcard_imports)]
use super::*;
use crate::block::blocks::command::CommandBlock;

impl JavaClient {
    /// Vanilla `handleSetCommandBlock`
    pub fn handle_set_command_block(&self, player: &Arc<Player>, command: &SSetCommandBlock<'_>) {
        if !player.can_use_game_master_blocks() {
            player.send_system_message(&TextComponent::translate(
                translation::java::ADVMODE_NOTALLOWED,
                [],
            ));
            return;
        }
        let pos = command.pos;
        let world = player.world();
        let Some(block_entity) = world.get_block_entity(&pos) else {
            return;
        };
        let Some(command_block) = block_entity.as_any().downcast_ref::<CommandBlockEntity>() else {
            return;
        };
        let Ok(mode) = CommandBlockMode::try_from(command.mode) else {
            self.try_kick(&TextComponent::text("Invalid Command block mode"));
            return;
        };
        let block = match mode {
            CommandBlockMode::Chain => &Block::CHAIN_COMMAND_BLOCK,
            CommandBlockMode::Repeating => &Block::REPEATING_COMMAND_BLOCK,
            CommandBlockMode::Impulse => &Block::COMMAND_BLOCK,
        };
        let (old_block, old_state_id) = world.get_block_and_state_id(&pos);
        let mode_changed = old_block != block;
        let mut props = CommandBlockLikeProperties::from_state_id(old_state_id);
        props.conditional = command.is_conditional();
        let state_id = props.to_state_id(block);
        if state_id != old_state_id {
            // The block entity lives on in the new block.
            world.set_block_state(
                &pos,
                state_id,
                BlockFlags::NOTIFY_LISTENERS | BlockFlags::SKIP_BLOCK_ADDED_CALLBACK,
            );
            world.add_block_entity(block_entity.clone());
        }

        // `BaseCommandBlock.setCommand`
        *command_block
            .command
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = command.command.to_string();
        command_block.success_count.store(0, Ordering::SeqCst);
        command_block
            .track_output
            .store(command.track_output(), Ordering::SeqCst);
        if !command.track_output() {
            command_block
                .last_output
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
        }
        let previous_auto = command_block
            .auto
            .swap(command.is_automatic(), Ordering::SeqCst);
        CommandBlock::schedule_auto_if_needed(&world, command_block, &pos, previous_auto);
        // `CommandBlockEntity.onModeSwitch`
        if mode_changed
            && block == &Block::REPEATING_COMMAND_BLOCK
            && (command.is_automatic() || command_block.powered.load(Ordering::SeqCst))
        {
            CommandBlock::schedule(&world, command_block, &pos);
        }
        command_block.dirty.store(true, Ordering::Relaxed);

        let enabled = world.level_info.load().game_rules.command_blocks_work;
        if enabled {
            world.update_block_entity(&block_entity);
        }
        if !command.command.is_empty() {
            let key = if enabled {
                translation::java::ADVMODE_SETCOMMAND_SUCCESS
            } else {
                translation::java::ADVMODE_SETCOMMAND_DISABLED
            };
            player.send_system_message(&TextComponent::translate(
                key,
                [TextComponent::text(command.command.to_string())],
            ));
        }
    }
}
