use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};

use crate::data::datapack::DatapackManager;
use crate::server::Server;

/// Vanilla `FunctionCallback` / `FunctionTagCallback`: `function`, or `#tag`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ScheduledFunction {
    /// What `/schedule clear` looks for.
    id: String,
    function_name: String,
}

#[derive(Default)]
struct Events {
    /// By trigger time, then by the order they were scheduled in.
    queue: BTreeMap<(i64, u64), ScheduledFunction>,
    sequential_id: u64,
}

/// Vanilla `TimerQueue`, kept in `scheduled_events.dat`.
#[derive(Default)]
pub struct ScheduledFunctionQueue {
    events: Mutex<Events>,
}

impl ScheduledFunctionQueue {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Vanilla `TimerQueue.schedule`: an id is only queued once per trigger time.
    pub fn schedule(&self, id: String, trigger_time: i64, function_name: String) {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        if events
            .queue
            .range((trigger_time, 0)..=(trigger_time, u64::MAX))
            .any(|(_, event)| event.id == id)
        {
            return;
        }
        events.sequential_id += 1;
        let key = (trigger_time, events.sequential_id);
        events
            .queue
            .insert(key, ScheduledFunction { id, function_name });
    }

    /// Vanilla `TimerQueue.remove`: how many events had this id.
    pub fn remove(&self, id: &str) -> usize {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let before = events.queue.len();
        events.queue.retain(|_, event| event.id != id);
        before - events.queue.len()
    }

    #[must_use]
    pub fn get_event_ids(&self) -> Vec<String> {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let mut ids: Vec<String> = events.queue.values().map(|e| e.id.clone()).collect();
        ids.sort();
        ids.dedup();
        ids
    }

    fn pop_due(&self, current_time: i64) -> Option<ScheduledFunction> {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = events.queue.first_entry()?;
        (entry.key().0 <= current_time).then(|| entry.remove())
    }

    /// Vanilla `TimerQueue.tick`: one at a time, as a function can clear or schedule others.
    pub fn tick(&self, server: &Arc<Server>, current_time: i64) {
        while let Some(event) = self.pop_due(current_time) {
            let _ = DatapackManager::execute_function_from_console(server, &event.function_name);
        }
    }

    /// Vanilla `TimerQueue.Packed`.
    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let list = events
            .queue
            .iter()
            .map(|((trigger_time, _), event)| {
                let (kind, function) = event.function_name.strip_prefix('#').map_or(
                    ("minecraft:function", event.function_name.as_str()),
                    |tag| ("minecraft:function_tag", tag),
                );
                let mut callback = NbtCompound::new();
                callback.put_string("type", kind.to_string());
                callback.put_string("id", function.to_string());
                let mut nbt = NbtCompound::new();
                nbt.put_long("trigger_time", *trigger_time);
                nbt.put_string("id", event.id.clone());
                nbt.put_compound("callback", callback);
                NbtTag::Compound(nbt)
            })
            .collect();
        let mut data = NbtCompound::new();
        data.put("events", NbtTag::List(list));
        data
    }

    #[must_use]
    pub fn from_nbt(data: &NbtCompound) -> Self {
        let queue = Self::new();
        for event in data
            .get_list("events")
            .into_iter()
            .flatten()
            .filter_map(NbtTag::extract_compound)
        {
            let (Some(trigger_time), Some(id), Some(callback)) = (
                event.get_long("trigger_time"),
                event.get_string("id"),
                event.get_compound("callback"),
            ) else {
                continue;
            };
            let Some(function) = callback.get_string("id") else {
                continue;
            };
            let kind = callback.get_string("type").unwrap_or_default();
            let function_name = match kind.strip_prefix("minecraft:").unwrap_or(kind) {
                "function" => function.to_string(),
                "function_tag" => format!("#{function}"),
                _ => continue,
            };
            queue.schedule(id.to_string(), trigger_time, function_name);
        }
        queue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule(queue: &ScheduledFunctionQueue, name: &str, time: i64) {
        queue.schedule(name.to_string(), time, name.to_string());
    }

    fn drain(queue: &ScheduledFunctionQueue, time: i64) -> Vec<String> {
        std::iter::from_fn(|| queue.pop_due(time))
            .map(|event| event.function_name)
            .collect()
    }

    #[test]
    fn events_run_by_time_then_in_the_order_they_were_scheduled() {
        let queue = ScheduledFunctionQueue::new();
        for name in ["test:e", "test:b", "test:d", "test:a"] {
            schedule(&queue, name, 5);
        }
        schedule(&queue, "test:first", 3);
        schedule(&queue, "test:later", 6);
        // Once per time, but again at another time.
        schedule(&queue, "test:e", 5);
        schedule(&queue, "test:e", 6);
        assert_eq!(
            drain(&queue, 5),
            ["test:first", "test:e", "test:b", "test:d", "test:a"]
        );
        assert_eq!(queue.get_event_ids(), ["test:e", "test:later"]);
        assert_eq!(queue.remove("test:e"), 1);
        assert_eq!(queue.remove("test:e"), 0);
    }

    #[test]
    fn events_survive_a_save() {
        let queue = ScheduledFunctionQueue::new();
        schedule(&queue, "test:b", 9);
        schedule(&queue, "#test:tag", 9);
        schedule(&queue, "test:a", 4);
        let loaded = ScheduledFunctionQueue::from_nbt(&queue.to_nbt());
        assert_eq!(drain(&loaded, 4), ["test:a"]);
        assert_eq!(drain(&loaded, 9), ["test:b", "#test:tag"]);
    }
}
