//! Vanilla command execution frames (`ExecutionContext`, `Frame`, `Frame.FrameControl`).
//!
//! Vanilla queues every command and function line and keeps a frame per function call; `return`
//! hands a value to the frame's return value consumer and discards the rest of the frame. Pumpkin
//! runs commands recursively on one thread, so the frames live on a thread-local stack: a
//! function call pushes one, `return` reports through the top one, and a discarded frame stops
//! its function after the current line.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::command::context::command_source::{ResultValueTaker, ReturnValue};

/// Vanilla `Frame.FrameControl`: discarding a frame stops every function sharing it.
#[derive(Clone, Default)]
pub struct FrameControl(Rc<Cell<bool>>);

impl FrameControl {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn discard(&self) {
        self.0.set(true);
    }

    #[must_use]
    pub fn is_discarded(&self) -> bool {
        self.0.get()
    }
}

struct Frame {
    /// Vanilla `Frame.returnValueConsumer`.
    callback: ResultValueTaker,
    control: FrameControl,
    /// Set once a `return run function` of this frame ran for its first source: vanilla's
    /// queued calls for the other sources are dropped by the return or the fallthrough.
    return_call_done: Cell<bool>,
}

thread_local! {
    static FRAMES: RefCell<Vec<Rc<Frame>>> = const { RefCell::new(Vec::new()) };
}

struct FrameGuard;

impl Drop for FrameGuard {
    fn drop(&mut self) {
        FRAMES.with(|frames| frames.borrow_mut().pop());
    }
}

/// Runs `run` inside a new frame (vanilla `CallFunction` / `IsolatedCall`).
pub fn with_frame<R>(
    callback: ResultValueTaker,
    control: FrameControl,
    run: impl FnOnce() -> R,
) -> R {
    FRAMES.with(|frames| {
        frames.borrow_mut().push(Rc::new(Frame {
            callback,
            control,
            return_call_done: Cell::new(false),
        }));
    });
    let _guard = FrameGuard;
    run()
}

fn current() -> Option<Rc<Frame>> {
    FRAMES.with(|frames| frames.borrow().last().cloned())
}

/// Vanilla `Frame.returnSuccess` on the current frame.
pub fn return_success(value: i32) {
    if let Some(frame) = current() {
        frame.callback.call(ReturnValue::Success(value));
    }
}

/// Vanilla `Frame.returnFailure` on the current frame.
pub fn return_failure() {
    if let Some(frame) = current() {
        frame.callback.call(ReturnValue::Failure);
    }
}

/// Vanilla `Frame.discard` on the current frame.
pub fn discard() {
    if let Some(frame) = current() {
        frame.control.discard();
    }
}

/// The current frame's return value consumer (empty outside a function).
#[must_use]
pub fn return_value_consumer() -> ResultValueTaker {
    current().map_or_else(ResultValueTaker::new, |frame| frame.callback.clone())
}

/// Marks the current frame's `return run function` as run; false if it already ran.
#[must_use]
pub fn begin_return_call() -> bool {
    current().is_none_or(|frame| !frame.return_call_done.replace(true))
}
