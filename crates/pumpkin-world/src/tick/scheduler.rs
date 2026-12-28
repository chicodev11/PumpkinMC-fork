use std::collections::BTreeMap;
use std::sync::{
    Mutex,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};

use pumpkin_util::math::position::BlockPos;
use rustc_hash::FxHashSet;

use crate::tick::{MAX_TICK_DELAY, OrderedTick, ScheduledTick};

pub struct ChunkTickScheduler<T> {
    inner: Mutex<Option<Box<ChunkTickSchedulerInner<T>>>>,
    offset: AtomicUsize,
    /// Steps run so far; ticks too far ahead for the wheel are keyed by the step they run on.
    step: AtomicU64,
}

struct ChunkTickSchedulerInner<T> {
    tick_queue: [Vec<OrderedTick<T>>; MAX_TICK_DELAY],
    /// Ticks that were due but left over by the per-tick cap; they run before the next
    /// step's ticks.
    overdue: Vec<OrderedTick<T>>,
    /// Ticks more than [`MAX_TICK_DELAY`] steps ahead (vanilla delays are `int`), by the step
    /// they run on.
    far: BTreeMap<u64, Vec<OrderedTick<T>>>,
    queued_ticks: FxHashSet<(BlockPos, T)>,
}

impl<T> ChunkTickSchedulerInner<T> {
    fn new() -> Self {
        Self {
            tick_queue: std::array::from_fn(|_| Vec::new()),
            overdue: Vec::new(),
            far: BTreeMap::new(),
            queued_ticks: FxHashSet::default(),
        }
    }
}

impl<'a, T: std::hash::Hash + Eq> ChunkTickScheduler<&'a T> {
    pub fn step_tick(&self) -> Vec<OrderedTick<&'a T>> {
        // Atomic update for the offset
        let current_offset = self.offset.fetch_add(1, Ordering::SeqCst) % MAX_TICK_DELAY;
        let next_offset = (current_offset + 1) % MAX_TICK_DELAY;
        self.offset.store(next_offset, Ordering::SeqCst);
        let current_step = self.step.fetch_add(1, Ordering::SeqCst) + 1;

        let mut inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(inner) = inner_guard.as_mut() else {
            return Vec::new();
        };

        let mut res = std::mem::take(&mut inner.tick_queue[current_offset]);
        while let Some(entry) = inner.far.first_entry() {
            if *entry.key() > current_step {
                break;
            }
            res.extend(entry.remove());
        }

        if !res.is_empty() {
            for next_tick in &res {
                inner
                    .queued_ticks
                    .remove(&(next_tick.position, next_tick.value));
            }
            if inner.queued_ticks.is_empty() {
                *inner_guard = None;
            }
        }
        res
    }

    /// Takes the ticks the per-tick cap left over (see [`Self::requeue_overdue`]).
    pub fn take_overdue(&self) -> Vec<OrderedTick<&'a T>> {
        let mut inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(inner) = inner_guard.as_mut() else {
            return Vec::new();
        };
        let res = std::mem::take(&mut inner.overdue);
        if !res.is_empty() {
            for tick in &res {
                inner.queued_ticks.remove(&(tick.position, tick.value));
            }
            if inner.queued_ticks.is_empty() {
                *inner_guard = None;
            }
        }
        res
    }

    /// Puts due ticks that did not fit in this tick's budget back; they stay scheduled and run
    /// first on the next step, like vanilla's overdue ticks.
    pub fn requeue_overdue(&self, ticks: Vec<OrderedTick<&'a T>>) {
        let mut inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let inner = inner_guard.get_or_insert_with(|| Box::new(ChunkTickSchedulerInner::new()));
        for tick in ticks {
            if inner.queued_ticks.insert((tick.position, tick.value)) {
                inner.overdue.push(tick);
            }
        }
    }

    pub fn schedule_tick(&self, tick: &ScheduledTick<&'a T>, sub_tick_order: u64) {
        self.schedule_ordered(tick, i64::try_from(sub_tick_order).unwrap_or(i64::MAX));
    }

    fn schedule_ordered(&self, tick: &ScheduledTick<&'a T>, sub_tick_order: i64) {
        let offset = self.offset.load(Ordering::SeqCst);
        let mut inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let inner = inner_guard.get_or_insert_with(|| Box::new(ChunkTickSchedulerInner::new()));

        if inner.queued_ticks.insert((tick.position, tick.value)) {
            // `offset` is the slot the next `step_tick` runs. Vanilla schedules for
            // `gameTime + delay` and advances the time before running ticks, so a tick with
            // delay `d` runs on the `d`-th step from now (delay 0 runs on the next one).
            let delay = tick.delay.max(1) as usize;
            let ordered = OrderedTick {
                priority: tick.priority,
                sub_tick_order,
                position: tick.position,
                value: tick.value,
            };
            if delay <= MAX_TICK_DELAY {
                let index = (offset + delay - 1) % MAX_TICK_DELAY;
                inner.tick_queue[index].push(ordered);
            } else {
                let run_step = self.step.load(Ordering::SeqCst) + delay as u64;
                inner.far.entry(run_step).or_default().push(ordered);
            }
        }
    }

    pub fn is_scheduled(&self, pos: BlockPos, value: &T) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|inner| inner.queued_ticks.contains(&(pos, value)))
    }

    pub fn clear_area(&self, min: &BlockPos, max: &BlockPos) {
        let mut inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(inner) = inner_guard.as_mut() else {
            return;
        };

        let contains = |position: &BlockPos| {
            position.0.x >= min.0.x
                && position.0.x < max.0.x
                && position.0.y >= min.0.y
                && position.0.y < max.0.y
                && position.0.z >= min.0.z
                && position.0.z < max.0.z
        };

        for queue in &mut inner.tick_queue {
            queue.retain(|tick| !contains(&tick.position));
        }
        inner.overdue.retain(|tick| !contains(&tick.position));
        for queue in inner.far.values_mut() {
            queue.retain(|tick| !contains(&tick.position));
        }
        inner.far.retain(|_, queue| !queue.is_empty());
        inner
            .queued_ticks
            .retain(|(position, _)| !contains(position));
        let became_empty = inner.queued_ticks.is_empty();

        if became_empty {
            *inner_guard = None;
        }
    }

    pub fn has_ticks(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(|inner| !inner.queued_ticks.is_empty())
    }

    #[must_use]
    pub fn to_vec(&self) -> Vec<ScheduledTick<&'a T>> {
        let offset = self.offset.load(Ordering::SeqCst);
        let inner_guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(inner) = inner_guard.as_ref() else {
            return Vec::new();
        };

        let mut res = Vec::with_capacity(inner.queued_ticks.len());
        // Overdue ticks run on the next tick: vanilla saves them with `t <= 0`.
        res.extend(inner.overdue.iter().map(|tick| (0, tick)));
        for i in 0..MAX_TICK_DELAY {
            // Slot `offset + i` runs on step `i + 1`: vanilla's saved `t`.
            let delay = i32::try_from(i + 1).unwrap_or(i32::MAX);
            let queue = &inner.tick_queue[(offset + i) % MAX_TICK_DELAY];
            res.extend(queue.iter().map(|tick| (delay, tick)));
        }
        let step = self.step.load(Ordering::SeqCst);
        for (run_step, queue) in &inner.far {
            let delay = i32::try_from(run_step.saturating_sub(step)).unwrap_or(i32::MAX);
            res.extend(queue.iter().map(|tick| (delay, tick)));
        }
        // Vanilla `LevelChunkTicks.pack` saves them in the order they were scheduled.
        res.sort_by_key(|(_, tick)| tick.sub_tick_order);
        res.into_iter()
            .map(|(delay, tick)| ScheduledTick {
                delay,
                priority: tick.priority,
                position: tick.position,
                value: tick.value,
            })
            .collect()
    }
}

impl<'a, T: std::hash::Hash + Eq + 'static> FromIterator<ScheduledTick<&'a T>>
    for ChunkTickScheduler<&'a T>
{
    fn from_iter<I: IntoIterator<Item = ScheduledTick<&'a T>>>(iter: I) -> Self {
        let scheduler = Self::default();
        let ticks: Vec<_> = iter.into_iter().collect();
        if !ticks.is_empty() {
            let mut inner_guard = scheduler
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let inner = inner_guard.get_or_insert_with(|| Box::new(ChunkTickSchedulerInner::new()));
            inner.queued_ticks.reserve(ticks.len());
        }

        // Vanilla `LevelChunkTicks.unpack`: in their saved order, before anything new.
        let first_order = -i64::try_from(ticks.len()).unwrap_or(i64::MAX);
        for (tick, order) in ticks.iter().zip(first_order..) {
            scheduler.schedule_ordered(tick, order);
        }
        scheduler
    }
}

impl<T> Default for ChunkTickScheduler<T> {
    fn default() -> Self {
        Self {
            inner: Mutex::new(None),
            offset: AtomicUsize::new(0),
            step: AtomicU64::new(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChunkTickScheduler;
    use crate::tick::{ScheduledTick, TickPriority};
    use pumpkin_util::math::position::BlockPos;

    static VALUE: u8 = 0;

    fn schedule(scheduler: &ChunkTickScheduler<&'static u8>, x: i32, delay: i32) {
        scheduler.schedule_tick(
            &ScheduledTick {
                delay,
                priority: TickPriority::Normal,
                position: BlockPos::new(x, 0, 0),
                value: &VALUE,
            },
            0,
        );
    }

    /// Vanilla runs a tick scheduled with delay `d` on the `d`-th tick from now (a repeater
    /// with delay 1 turns on 2 ticks after its input).
    #[test]
    fn delay_counts_steps_from_now() {
        let scheduler = ChunkTickScheduler::default();
        schedule(&scheduler, 0, 0);
        schedule(&scheduler, 1, 1);
        schedule(&scheduler, 2, 2);
        let ran = |s: &ChunkTickScheduler<&'static u8>| {
            s.step_tick()
                .iter()
                .map(|t| t.position.0.x)
                .collect::<Vec<_>>()
        };
        assert_eq!(ran(&scheduler), [0, 1]);
        // Scheduled while the next step is pending, like a tick scheduled during a tick
        schedule(&scheduler, 3, 1);
        assert_eq!(ran(&scheduler), [2, 3]);
        assert!(ran(&scheduler).is_empty());
    }

    #[test]
    fn requeued_ticks_stay_scheduled_and_run_first() {
        let scheduler = ChunkTickScheduler::default();
        schedule(&scheduler, 0, 1);
        schedule(&scheduler, 1, 1);
        let ran = scheduler.step_tick();
        assert_eq!(ran.len(), 2);
        // Only the first fits the budget; the second is put back as overdue.
        let mut ran = ran;
        let leftover = ran.split_off(1);
        scheduler.requeue_overdue(leftover);
        assert!(scheduler.is_scheduled(BlockPos::new(1, 0, 0), &VALUE));
        assert_eq!(scheduler.to_vec()[0].delay, 0);
        let overdue = scheduler.take_overdue();
        assert_eq!(overdue.len(), 1);
        assert_eq!(overdue[0].position.0.x, 1);
        assert!(!scheduler.has_ticks());
    }

    /// Vanilla tick delays are `int`: a sniffer egg waits thousands of ticks.
    #[test]
    fn delays_beyond_the_wheel_run_on_time() {
        let scheduler = ChunkTickScheduler::default();
        schedule(&scheduler, 0, 300);
        for _ in 0..299 {
            assert!(scheduler.step_tick().is_empty());
        }
        assert_eq!(scheduler.to_vec()[0].delay, 1);
        assert_eq!(scheduler.step_tick().len(), 1);
        assert!(!scheduler.has_ticks());
    }

    #[test]
    fn loaded_ticks_keep_their_saved_order() {
        let saved = [3, 1, 2].map(|x| ScheduledTick {
            delay: 1,
            priority: TickPriority::Normal,
            position: BlockPos::new(x, 0, 0),
            value: &VALUE,
        });
        let loaded: ChunkTickScheduler<&'static u8> = saved.into_iter().collect();
        schedule(&loaded, 4, 1);
        let mut ran = loaded.step_tick();
        ran.sort();
        assert_eq!(
            ran.iter().map(|t| t.position.0.x).collect::<Vec<_>>(),
            [3, 1, 2, 4]
        );
    }

    #[test]
    fn saved_delay_round_trips() {
        let scheduler = ChunkTickScheduler::default();
        schedule(&scheduler, 0, 3);
        let saved = scheduler.to_vec();
        assert_eq!(saved[0].delay, 3);
        let loaded: ChunkTickScheduler<&'static u8> = saved.into_iter().collect();
        assert!(loaded.step_tick().is_empty());
        assert!(loaded.step_tick().is_empty());
        assert_eq!(loaded.step_tick().len(), 1);
    }
}
