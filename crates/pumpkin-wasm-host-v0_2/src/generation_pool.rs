//! Generation worker instances of a plugin.
//!
//! Extra instances that only run the plugin's chunk generator phases, so a plugin generator can
//! work on many chunks at once and never waits for the plugin's main instance (events,
//! commands, tasks).
//!
//! A worker is a fresh instance of the plugin's component in its own store. It runs
//! `init-plugin` and the `plugin-with-generation-workers` world's `init-generation-worker`
//! export (instead of `on-load`), which registers the plugin's worker generators and returns
//! their ids. Plugins without that export keep running every phase on the main instance.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, OnceLock};

use pumpkin_wasm_host_common::concurrent_store::LegacySyncReentry;
use pumpkin_wasm_host_common::state::{ChunkBuffer, PluginHostState};
use wasmtime::component::{InstancePre, Resource};
use wasmtime::{Engine, Store};

use crate::Plugin;
use crate::pumpkin::plugin::world::GenerationPhase;

/// Name of the worker export (`plugin-with-generation-workers` world).
const INIT_GENERATION_WORKER: &str = "init-generation-worker";

/// Prepares a worker store's host state (WASI, limits, server, permissions, name) like the main
/// store's after `on-load`. Built by the runtime, which owns the WASI setup.
pub type PrepareWorkerState = Arc<dyn Fn(&mut PluginHostState) + Send + Sync>;

/// One generation worker: its own store and instance of the plugin.
struct GenerationWorker {
    store: Store<PluginHostState>,
    plugin: Plugin,
    generators: Arc<BTreeSet<u32>>,
}

/// The pool of a plugin's generation workers, created on demand up to `max_workers`.
pub struct GenerationPool {
    engine: Engine,
    instance_pre: InstancePre<PluginHostState>,
    reentry: LegacySyncReentry,
    max_workers: usize,
    /// Set once the plugin is loaded; no worker starts before.
    prepare: OnceLock<PrepareWorkerState>,
    /// The generator ids the first worker registered, or `None` when the plugin has no
    /// worker export (or its first worker failed to start).
    generators: OnceLock<Option<Arc<BTreeSet<u32>>>>,
    idle: Mutex<Vec<GenerationWorker>>,
    /// One permit per worker in use; bounds the number of workers.
    permits: tokio::sync::Semaphore,
    /// Serializes starting the first worker, which decides whether the pool is used.
    first_start: tokio::sync::Mutex<()>,
}

impl GenerationPool {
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
            generators: OnceLock::new(),
            idle: Mutex::new(Vec::new()),
            permits: tokio::sync::Semaphore::new(max_workers),
            first_start: tokio::sync::Mutex::new(()),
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

    /// Runs one generation phase on a worker. Returns the buffer back (`Err`) when the pool
    /// does not handle `generator_id`: not enabled, no worker export, or a generator the
    /// plugin registered on its main instance only.
    pub async fn run(
        &self,
        generator_id: u32,
        phase: GenerationPhase,
        buffer: ChunkBuffer,
    ) -> Result<wasmtime::Result<()>, ChunkBuffer> {
        let Some(prepare) = self.prepare.get() else {
            return Err(buffer);
        };
        if let Some(generators) = self.generators.get()
            && !generators
                .as_ref()
                .is_some_and(|generators| generators.contains(&generator_id))
        {
            return Err(buffer);
        }
        let Ok(_permit) = self.permits.acquire().await else {
            return Err(buffer);
        };
        let idle = self
            .idle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop();
        let mut worker = match idle {
            Some(worker) => worker,
            None => match self.start_worker(prepare).await {
                Some(worker) => worker,
                None => return Err(buffer),
            },
        };
        if !worker.generators.contains(&generator_id) {
            self.release(worker);
            return Err(buffer);
        }

        let result = Self::call(&mut worker, generator_id, phase, buffer).await;
        // A worker whose call failed (a trap) may be left in any state: drop it, the next
        // call starts a fresh one.
        if result.is_ok() {
            self.release(worker);
        }
        Ok(result)
    }

    fn release(&self, worker: GenerationWorker) {
        self.idle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(worker);
    }

    /// Starts a worker. The first start decides whether the pool is used at all.
    async fn start_worker(&self, prepare: &PrepareWorkerState) -> Option<GenerationWorker> {
        if self.generators.get().is_none() {
            let _first = self.first_start.lock().await;
            if self.generators.get().is_none() {
                let worker = match self.instantiate(prepare).await {
                    Ok(worker) => worker,
                    Err(error) => {
                        tracing::warn!(
                            "Plugin generation worker failed to start; generators run on the plugin's main instance: {error:#}"
                        );
                        None
                    }
                };
                let _ = self
                    .generators
                    .set(worker.as_ref().map(|worker| Arc::clone(&worker.generators)));
                return worker;
            }
        }
        if self.generators.get()?.is_none() {
            return None;
        }
        match self.instantiate(prepare).await {
            Ok(worker) => worker,
            Err(error) => {
                tracing::warn!("Plugin generation worker failed to start: {error:#}");
                None
            }
        }
    }

    /// Instantiates the plugin in a new store and initializes it as a worker. `Ok(None)` when
    /// the plugin has no worker export.
    async fn instantiate(
        &self,
        prepare: &PrepareWorkerState,
    ) -> wasmtime::Result<Option<GenerationWorker>> {
        let mut store = Store::new(&self.engine, PluginHostState::new());
        store.limiter(|state| &mut state.limits);
        prepare(store.data_mut());
        let instance = self
            .reentry
            .scope_bootstrap(self.instance_pre.instantiate_async(&mut store))
            .await?;
        let Ok(init_worker) =
            instance.get_typed_func::<(), (Vec<u32>,)>(&mut store, INIT_GENERATION_WORKER)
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
        let (generators,) = store
            .run_concurrent(async |accessor| init_worker.call_concurrent(accessor, ()).await)
            .await??;
        let generators = Arc::new(generators.into_iter().collect::<BTreeSet<_>>());
        if let Some(Some(first)) = self.generators.get()
            && *first != generators
        {
            tracing::warn!(
                "Plugin generation worker registered generators {generators:?}, the first one {first:?}; only the shared ones run on it"
            );
        }
        Ok(Some(GenerationWorker {
            store,
            plugin,
            generators,
        }))
    }

    /// Calls `handle-generate-phase` on the worker and takes the buffer out of its table again.
    async fn call(
        worker: &mut GenerationWorker,
        generator_id: u32,
        phase: GenerationPhase,
        buffer: ChunkBuffer,
    ) -> wasmtime::Result<()> {
        let function = worker.plugin.func_handle_generate_phase();
        let buffer_chunk = Arc::clone(&buffer.proto_chunk);
        worker
            .store
            .run_concurrent(async |accessor| {
                let (resource, rep) = accessor.with(|mut access| {
                    let resource = access.data_mut().add(buffer)?;
                    let rep = resource.rep();
                    Ok::<_, wasmtime::Error>((resource, rep))
                })?;
                let result = function
                    .call_concurrent(accessor, (generator_id, phase, resource))
                    .await;
                // The guest normally drops the buffer itself.
                accessor.with(|mut access| {
                    let table = &mut access.data_mut().resource_table;
                    let still_ours = table
                        .get::<ChunkBuffer>(&Resource::new_borrow(rep))
                        .is_ok_and(|buffer| Arc::ptr_eq(&buffer.proto_chunk, &buffer_chunk));
                    if still_ours {
                        let _ = table.delete::<ChunkBuffer>(Resource::new_own(rep));
                    }
                });
                result
            })
            .await?
    }
}
