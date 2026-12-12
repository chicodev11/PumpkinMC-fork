//! Vanilla command execution (`ExecutionContext`, `Frame`, `Frame.FrameControl`, `CallFunction`,
//! `ContinuationTask`, `FallthroughTask`, `IsolatedCall`).
//!
//! A command typed by a player, the console, a command block, ... opens an execution context on
//! this thread (`Commands.executeCommandInContext`). Function lines and function calls are tasks
//! in its queue, each running in a frame: `return` hands a value to the frame's return value
//! consumer and discards the frame, which drops the queued tasks at its depth or deeper. A
//! command started while the context runs (a plugin, an advancement reward, ...) is queued
//! behind the running one instead of running inside it. The context stops once
//! `max_command_sequence_length` commands ran (`commandQuota`) or the queue overflowed.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use crate::command::context::command_source::{CommandSource, ResultValueTaker, ReturnValue};
use crate::server::Server;

/// Vanilla `ExecutionContext.MAX_QUEUE_DEPTH`.
const MAX_QUEUE_DEPTH: usize = 10_000_000;

/// Vanilla `Frame.FrameControl`.
#[derive(Clone, Copy)]
enum FrameControl {
    /// The top frame of a new context: `commandQueue::clear`.
    ClearQueue,
    /// `ExecutionContext.frameControlForDepth`.
    DiscardAtDepth(usize),
}

/// Vanilla `Frame`.
pub struct Frame {
    depth: usize,
    /// Vanilla `Frame.returnValueConsumer`.
    callback: ResultValueTaker,
    control: FrameControl,
}

impl Frame {
    /// Vanilla `Frame.returnValueConsumer`.
    #[must_use]
    pub fn return_value_consumer(&self) -> ResultValueTaker {
        self.callback.clone()
    }

    fn return_success(&self, value: i32) {
        self.callback.call(ReturnValue::Success(value));
    }

    fn return_failure(&self) {
        self.callback.call(ReturnValue::Failure);
    }

    fn discard(&self) {
        with_context(|context| match self.control {
            FrameControl::ClearQueue => context.queue.clear(),
            FrameControl::DiscardAtDepth(depth) => context.discard_at_depth_or_higher(depth),
        });
    }
}

type Action = Box<dyn FnOnce()>;

/// Vanilla `CommandQueueEntry`.
struct Entry {
    frame: Rc<Frame>,
    action: Action,
}

struct Context {
    command_limit: usize,
    command_quota: i64,
    queue_overflow: bool,
    queue: VecDeque<Entry>,
    new_top_commands: Vec<Entry>,
    current_frame_depth: usize,
    /// The commands run so far (spent quota), for callers that report it.
    executed: usize,
}

impl Context {
    fn queue_next(&mut self, entry: Entry) {
        if self.new_top_commands.len() + self.queue.len() > MAX_QUEUE_DEPTH {
            // `handleQueueOverflow`
            self.queue_overflow = true;
            self.new_top_commands.clear();
            self.queue.clear();
        }
        if !self.queue_overflow {
            self.new_top_commands.push(entry);
        }
    }

    fn discard_at_depth_or_higher(&mut self, depth: usize) {
        while self
            .queue
            .front()
            .is_some_and(|entry| entry.frame.depth >= depth)
        {
            self.queue.pop_front();
        }
    }

    fn push_new_commands(&mut self) {
        for entry in self.new_top_commands.drain(..).rev() {
            self.queue.push_front(entry);
        }
    }
}

thread_local! {
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
    /// The frames of the running tasks (a task may drain an isolated call inside it).
    static FRAMES: RefCell<Vec<Rc<Frame>>> = const { RefCell::new(Vec::new()) };
}

fn with_context<R>(run: impl FnOnce(&mut Context) -> R) -> Option<R> {
    CONTEXT.with(|context| context.borrow_mut().as_mut().map(run))
}

fn current_frame() -> Option<Rc<Frame>> {
    FRAMES.with(|frames| frames.borrow().last().cloned())
}

/// Runs `run` with `frame` as the current frame.
fn in_frame<R>(frame: Rc<Frame>, run: impl FnOnce() -> R) -> R {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            FRAMES.with(|frames| frames.borrow_mut().pop());
        }
    }
    FRAMES.with(|frames| frames.borrow_mut().push(frame));
    let _pop = Pop;
    run()
}

/// Ends the context when the outermost command returns (or panics).
struct ContextGuard;

impl Drop for ContextGuard {
    fn drop(&mut self) {
        CONTEXT.with(|context| context.borrow_mut().take());
    }
}

/// Vanilla `max(1, max_command_sequence_length)` of the source's level.
fn command_limit(source: &CommandSource) -> usize {
    let limit = source.world.as_ref().map_or_else(
        || {
            source.server.as_ref().map_or(65_536, |server| {
                server
                    .level_info
                    .load()
                    .game_rules
                    .max_command_sequence_length
            })
        },
        |world| {
            world
                .level_info
                .load()
                .game_rules
                .max_command_sequence_length
        },
    );
    usize::try_from(limit.max(1)).unwrap_or(1)
}

/// Whether an execution context runs on this thread.
#[must_use]
pub fn in_context() -> bool {
    CONTEXT.with(|context| context.borrow().is_some())
}

/// Vanilla `Commands.executeCommandInContext` with `queueInitial*`.
///
/// `queue` puts the first tasks into the frame it is given. Without a running context a new one is opened and run to
/// the end; inside one the tasks wait behind the running task (`createTopFrame`). Returns the
/// commands run, 0 when queued.
pub fn execute_in_context(
    source: &CommandSource,
    callback: ResultValueTaker,
    queue: impl FnOnce(&Rc<Frame>),
) -> usize {
    let reentrant = with_context(|context| context.current_frame_depth + 1);
    if let Some(depth) = reentrant {
        let frame = Rc::new(Frame {
            depth,
            callback,
            control: FrameControl::DiscardAtDepth(depth),
        });
        queue(&frame);
        return 0;
    }
    let _guard = open_context(source);
    let frame = Rc::new(Frame {
        depth: 0,
        callback,
        control: FrameControl::ClearQueue,
    });
    queue(&frame);
    run_command_queue(None);
    with_context(|context| context.executed).unwrap_or(0)
}

fn open_context(source: &CommandSource) -> ContextGuard {
    let command_limit = command_limit(source);
    CONTEXT.with(|context| {
        *context.borrow_mut() = Some(Context {
            command_limit,
            command_quota: i64::try_from(command_limit).unwrap_or(i64::MAX),
            queue_overflow: false,
            queue: VecDeque::new(),
            new_top_commands: Vec::new(),
            current_frame_depth: 0,
            executed: 0,
        });
    });
    ContextGuard
}

/// [`pumpkin_command::source::CommandSource::perform_command`].
///
/// A command started outside a context runs now as the context's first task; inside one it is queued with its own top
/// frame and parsed when its turn comes.
pub fn perform_command(source: &CommandSource, input: &str, run: &mut dyn FnMut()) {
    if in_context() {
        let Some(server) = source.server.clone() else {
            run();
            return;
        };
        let source = source.clone();
        let input = input.to_owned();
        execute_in_context(&source.clone(), ResultValueTaker::new(), move |frame| {
            queue_next(
                frame,
                Box::new(move || {
                    server
                        .command_dispatcher
                        .load()
                        .run_command(&source, &input);
                }),
            );
        });
        return;
    }
    let _guard = open_context(source);
    let frame = Rc::new(Frame {
        depth: 0,
        callback: ResultValueTaker::new(),
        control: FrameControl::ClearQueue,
    });
    // The command is the context's first task (`BuildContexts.TopLevel`).
    in_frame(frame, run);
    run_command_queue(None);
}

/// Vanilla `ExecutionContext.runCommandQueue`; with `min_depth`, only the tasks at that depth or
/// deeper (an isolated call drained inside the running task).
fn run_command_queue(min_depth: Option<usize>) {
    let outer_depth = with_context(|context| {
        context.push_new_commands();
        context.current_frame_depth
    });
    let Some(outer_depth) = outer_depth else {
        return;
    };
    loop {
        let next = with_context(|context| {
            if context.command_quota <= 0 {
                if min_depth.is_none() {
                    tracing::info!(
                        "Command execution stopped due to limit (executed {} commands)",
                        context.command_limit
                    );
                }
                return None;
            }
            if min_depth.is_some_and(|depth| {
                context
                    .queue
                    .front()
                    .is_none_or(|entry| entry.frame.depth < depth)
            }) {
                return None;
            }
            let entry = context.queue.pop_front()?;
            context.current_frame_depth = entry.frame.depth;
            Some(entry)
        })
        .flatten();
        let Some(entry) = next else {
            break;
        };
        in_frame(entry.frame, entry.action);
        let overflow = with_context(|context| {
            if context.queue_overflow {
                return true;
            }
            context.push_new_commands();
            false
        })
        .unwrap_or(true);
        if overflow {
            tracing::error!(
                "Command execution stopped due to command queue overflow (max {MAX_QUEUE_DEPTH})"
            );
            break;
        }
    }
    with_context(|context| {
        context.current_frame_depth = if min_depth.is_some() { outer_depth } else { 0 };
    });
}

/// Vanilla `ExecutionContext.queueNext`: runs `action` in `frame` after the running task.
pub fn queue_next(frame: &Rc<Frame>, action: Action) {
    let entry = Entry {
        frame: frame.clone(),
        action,
    };
    if with_context(|context| context.queue_next(entry)).is_none() {
        tracing::warn!("A command task was queued outside of an execution context");
    }
}

/// Vanilla `ExecutionContext.incrementCost`.
pub fn increment_cost() {
    with_context(|context| {
        context.command_quota -= 1;
        context.executed += 1;
    });
}

/// Whether the running context spent its command quota.
#[must_use]
pub fn quota_exhausted() -> bool {
    with_context(|context| context.command_quota <= 0).unwrap_or(false)
}

/// The frame of the running task (vanilla `ExecutionControl.currentFrame`).
#[must_use]
pub fn current() -> Option<Rc<Frame>> {
    current_frame()
}

/// Vanilla `Frame.returnSuccess` on the current frame.
pub fn return_success(value: i32) {
    if let Some(frame) = current_frame() {
        frame.return_success(value);
    }
}

/// Vanilla `Frame.returnFailure` on the current frame.
pub fn return_failure() {
    if let Some(frame) = current_frame() {
        frame.return_failure();
    }
}

/// Vanilla `Frame.discard` on the current frame.
pub fn discard() {
    if let Some(frame) = current_frame() {
        frame.discard();
    }
}

/// The current frame's return value consumer (empty outside a function).
#[must_use]
pub fn return_value_consumer() -> ResultValueTaker {
    current_frame().map_or_else(ResultValueTaker::new, |frame| frame.callback.clone())
}

/// Vanilla `FallthroughTask`, queued in `frame`.
pub fn queue_fallthrough(frame: &Rc<Frame>) {
    queue_next(
        frame,
        Box::new(|| {
            return_failure();
            discard();
        }),
    );
}

/// Vanilla `CallFunction` bound to `source`, queued in `frame`.
///
/// Runs the instantiated `lines` in a new frame one deeper whose return value goes to `callback`. With `return_parent_frame`
/// discarding the new frame discards `frame` too (`return run function`).
pub fn queue_call_function(
    frame: &Rc<Frame>,
    server: Arc<Server>,
    source: CommandSource,
    lines: Arc<[String]>,
    callback: ResultValueTaker,
    return_parent_frame: bool,
) {
    queue_next(
        frame,
        Box::new(move || {
            increment_cost();
            let Some(parent) = current_frame() else {
                return;
            };
            let depth = parent.depth + 1;
            let control = if return_parent_frame {
                parent.control
            } else {
                FrameControl::DiscardAtDepth(depth)
            };
            let frame = Rc::new(Frame {
                depth,
                callback,
                control,
            });
            schedule_lines(&frame, server, source, lines, 0);
        }),
    );
}

/// Vanilla `ContinuationTask.schedule` for function lines: one or two lines are queued at once,
/// longer functions through a task that queues one line and then itself again.
fn schedule_lines(
    frame: &Rc<Frame>,
    server: Arc<Server>,
    source: CommandSource,
    lines: Arc<[String]>,
    index: usize,
) {
    let count = lines.len() - index.min(lines.len());
    let line_task = |server: Arc<Server>, source: CommandSource, line: String| -> Action {
        Box::new(move || {
            server.command_dispatcher.load().run_command(&source, &line);
        })
    };
    match count {
        0 => {}
        1 | 2 if index == 0 => {
            for line in lines.iter() {
                queue_next(
                    frame,
                    line_task(server.clone(), source.clone(), line.clone()),
                );
            }
        }
        _ => {
            let line = lines[index].clone();
            queue_next(frame, line_task(server.clone(), source.clone(), line));
            if index + 1 < lines.len() {
                let continuation = frame.clone();
                queue_next(
                    frame,
                    Box::new(move || {
                        schedule_lines(&continuation, server, source, lines, index + 1);
                    }),
                );
            }
        }
    }
}

/// Vanilla `IsolatedCall` run to its end inside the running task.
///
/// `queue` gets a frame one deeper than the running one whose return value goes to `callback`, and every task queued in
/// it (and below it) runs before this returns. False when the context stopped meanwhile (the
/// command quota is spent or the queue overflowed), so the caller must not go on.
pub fn run_isolated(callback: ResultValueTaker, queue: impl FnOnce(&Rc<Frame>)) -> bool {
    let Some(depth) = with_context(|context| context.current_frame_depth + 1) else {
        return false;
    };
    // Tasks the running task queued before this call are kept aside and put back in front of
    // the ones it queues later. (Vanilla runs them before the isolated call; only commands
    // started from inside an earlier stage of the same command can be there.)
    let saved =
        with_context(|context| std::mem::take(&mut context.new_top_commands)).unwrap_or_default();
    let frame = Rc::new(Frame {
        depth,
        callback,
        control: FrameControl::DiscardAtDepth(depth),
    });
    queue(&frame);
    // Nested `execute if function` conditions recurse here; grow the stack as needed.
    stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || {
        run_command_queue(Some(depth));
    });
    with_context(|context| {
        let later = std::mem::replace(&mut context.new_top_commands, saved);
        context.new_top_commands.extend(later);
        context.command_quota > 0 && !context.queue_overflow
    })
    .unwrap_or(false)
}

/// Runs the tasks the running task has queued so far, and everything they queue.
///
/// Vanilla runs them as the tasks after it, before the next source's command. Commands started
/// from inside a task get a frame deeper than it, so nothing of the running frame runs early.
pub fn run_queued_commands() {
    let Some((depth, pending)) = with_context(|context| {
        (
            context.current_frame_depth + 1,
            !context.new_top_commands.is_empty(),
        )
    }) else {
        return;
    };
    if !pending {
        return;
    }
    stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, || {
        run_command_queue(Some(depth));
    });
}
