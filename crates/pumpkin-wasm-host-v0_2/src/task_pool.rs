//! Task worker instances of a plugin (`workers` interface).
//!
//! Extra instances of the plugin's component, each in its own store, that run the plugin's
//! `handle-worker-task` export. Each call runs on Tokio's blocking pool, so tasks on different
//! workers run on different cores and never hold up the server's async threads.

use std::sync::{Arc, Mutex, OnceLock};

use pumpkin_wasm_host_common::concurrent_store::LegacySyncReentry;
use pumpkin_wasm_host_common::state::PluginHostState;
use wasmtime::component::{Accessor, HasSelf, InstancePre, TypedFunc};
use wasmtime::{Engine, Store};

use crate::Plugin;
use crate::generation_pool::PrepareWorkerState;
use crate::pumpkin::plugin::workers;

/// Name of the task export (`plugin-with-generation-workers` world).
const HANDLE_WORKER_TASK: &str = "handle-worker-task";

type TaskFunc = TypedFunc<(String, Vec<u8>), (Result<Vec<u8>, String>,)>;

struct TaskWorker {
    store: Store<PluginHostState>,
    function: TaskFunc,
}

/// The pool of a plugin's task workers, created on demand up to `max_workers`.
pub struct TaskPool {
    engine: Engine,
    instance_pre: InstancePre<PluginHostState>,
    reentry: LegacySyncReentry,
    max_workers: usize,
    prepare: OnceLock<PrepareWorkerState>,
    idle: Mutex<Vec<TaskWorker>>,
    permits: Arc<tokio::sync::Semaphore>,
}

impl TaskPool {
    /// A pool with one worker per available core at most.
    #[must_use]
    pub fn new(
        engine: Engine,
        instance_pre: InstancePre<PluginHostState>,
        reentry: LegacySyncReentry,
    ) -> Self {
        let max_workers = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
        Self {
            engine,
            instance_pre,
            reentry,
            max_workers,
            prepare: OnceLock::new(),
            idle: Mutex::new(Vec::new()),
            permits: Arc::new(tokio::sync::Semaphore::new(max_workers)),
        }
    }

    /// Enables the pool once the plugin is loaded, with the setup of each worker's store.
    pub fn enable(&self, prepare: PrepareWorkerState) {
        let _ = self.prepare.set(prepare);
    }

    /// The most workers this pool runs at once.
    #[must_use]
    pub const fn max_workers(&self) -> usize {
        self.max_workers
    }

    /// Runs one task on a worker, on the blocking pool.
    pub async fn run(self: Arc<Self>, task: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let Ok(permit) = Arc::clone(&self.permits).acquire_owned().await else {
            return Err("the worker pool is closed".to_string());
        };
        let handle = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            handle.block_on(self.run_here(task, input))
        })
        .await
        .unwrap_or_else(|error| Err(format!("worker task panicked: {error}")))
    }

    async fn run_here(&self, task: String, input: Vec<u8>) -> Result<Vec<u8>, String> {
        let Some(prepare) = self.prepare.get() else {
            return Err("the plugin is not loaded yet".to_string());
        };
        let idle = self
            .idle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop();
        let mut worker = match idle {
            Some(worker) => worker,
            None => match self.instantiate(prepare).await {
                Ok(Some(worker)) => worker,
                Ok(None) => {
                    return Err(format!(
                        "the plugin has no `{HANDLE_WORKER_TASK}` export (build it with a newer SDK)"
                    ));
                }
                Err(error) => return Err(format!("worker failed to start: {error:#}")),
            },
        };
        let function = worker.function;
        let result = worker
            .store
            .run_concurrent(async |accessor| {
                function.call_concurrent(accessor, (task, input)).await
            })
            .await;
        match result {
            Ok(Ok((output,))) => {
                self.idle
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(worker);
                output
            }
            // A trapped worker may be in any state: drop it, the next call starts a fresh one.
            Ok(Err(error)) | Err(error) => Err(format!("worker trapped: {error:#}")),
        }
    }

    async fn instantiate(
        &self,
        prepare: &PrepareWorkerState,
    ) -> wasmtime::Result<Option<TaskWorker>> {
        let mut store = Store::new(&self.engine, PluginHostState::new());
        store.limiter(|state| &mut state.limits);
        prepare(store.data_mut());
        let instance = self
            .reentry
            .scope_bootstrap(self.instance_pre.instantiate_async(&mut store))
            .await?;
        let Ok(function) = instance
            .get_typed_func::<(String, Vec<u8>), (Result<Vec<u8>, String>,)>(
                &mut store,
                HANDLE_WORKER_TASK,
            )
        else {
            return Ok(None);
        };
        let plugin = Plugin::new(&mut store, &instance)?;
        let reentry = &self.reentry;
        store
            .run_concurrent(async |accessor| {
                reentry
                    .scope_bootstrap(plugin.call_init_plugin(accessor))
                    .await
            })
            .await??;
        Ok(Some(TaskWorker { store, function }))
    }
}

fn task_pool(
    accessor: &Accessor<PluginHostState, HasSelf<PluginHostState>>,
) -> wasmtime::Result<Arc<TaskPool>> {
    let plugin = crate::active_plugin(accessor)?;
    plugin
        .task_pool
        .clone()
        .and_then(|pool| pool.downcast::<TaskPool>().ok())
        .ok_or_else(|| wasmtime::Error::msg("This plugin has no worker pool"))
}

impl workers::Host for PluginHostState {
    fn max_workers(&mut self) -> wasmtime::Result<u32> {
        let workers = self
            .plugin
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .and_then(|plugin| plugin.task_pool.clone())
            .and_then(|pool| pool.downcast::<TaskPool>().ok())
            .map_or(1, |pool| pool.max_workers());
        Ok(u32::try_from(workers).unwrap_or(u32::MAX))
    }
}

impl workers::HostWithStore<PluginHostState> for HasSelf<PluginHostState> {
    async fn run(
        accessor: &Accessor<PluginHostState, Self>,
        task: String,
        input: Vec<u8>,
    ) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let pool = task_pool(accessor)?;
        Ok(pool.run(task, input).await)
    }

    async fn run_all(
        accessor: &Accessor<PluginHostState, Self>,
        jobs: Vec<(String, Vec<u8>)>,
    ) -> wasmtime::Result<Vec<Result<Vec<u8>, String>>> {
        let pool = task_pool(accessor)?;
        let handles: Vec<_> = jobs
            .into_iter()
            .map(|(task, input)| tokio::spawn(Arc::clone(&pool).run(task, input)))
            .collect();
        let mut outputs = Vec::with_capacity(handles.len());
        for handle in handles {
            outputs.push(
                handle
                    .await
                    .unwrap_or_else(|error| Err(format!("worker task panicked: {error}"))),
            );
        }
        Ok(outputs)
    }
}
