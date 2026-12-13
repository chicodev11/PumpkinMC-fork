//! `process`: external programs started by plugins with the `sys.process` permission.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pumpkin_core::plugin::permissions;
use pumpkin_wasm_host_common::state::PluginHostState;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child as TokioChild, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::sync::{Mutex, Notify};
use wasmtime::component::{Accessor, HasSelf, Resource};

use crate::AccessorExt;
use crate::pumpkin::plugin::process::{self, Child, SpawnOptions};

/// The largest single read a plugin may ask for (64 MiB), so a bad length cannot allocate
/// without bound.
const MAX_READ: u32 = 64 * 1024 * 1024;

/// A program a plugin started. Dropping the last handle kills it (`kill_on_drop`).
pub struct PluginChild {
    id: Option<u32>,
    child: Mutex<TokioChild>,
    stdin: Mutex<Option<ChildStdin>>,
    stdout: Mutex<Option<ChildStdout>>,
    stderr: Mutex<Option<ChildStderr>>,
    kill_requested: AtomicBool,
    kill_notify: Notify,
}

fn exit_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(-1)
}

impl process::Host for PluginHostState {
    fn spawn(
        &mut self,
        options: SpawnOptions,
    ) -> wasmtime::Result<Result<Resource<Child>, String>> {
        if !self
            .permissions
            .iter()
            .any(|permission| permission == permissions::SYS_PROCESS)
        {
            return Ok(Err(format!(
                "starting programs needs the `{}` permission",
                permissions::SYS_PROCESS
            )));
        }

        let working_dir = options.working_dir.map_or_else(
            || {
                let name = self.name.clone().unwrap_or_default();
                PathBuf::from("plugins").join("data").join(name)
            },
            PathBuf::from,
        );
        if !working_dir.is_dir() {
            let _ = std::fs::create_dir_all(&working_dir);
        }

        let mut command = Command::new(&options.program);
        command
            .args(&options.args)
            .current_dir(&working_dir)
            .kill_on_drop(true)
            .stdin(if options.pipe_stdin {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(if options.pipe_stdout {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(if options.pipe_stderr {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        if options.clear_env {
            command.env_clear();
        }
        command.envs(options.env);

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                return Ok(Err(format!(
                    "could not start `{}`: {error}",
                    options.program
                )));
            }
        };
        tracing::info!(
            "Plugin \"{}\" started `{}` (pid {:?})",
            self.name.as_deref().unwrap_or("?"),
            options.program,
            child.id()
        );

        let plugin_child = PluginChild {
            id: child.id(),
            stdin: Mutex::new(child.stdin.take()),
            stdout: Mutex::new(child.stdout.take()),
            stderr: Mutex::new(child.stderr.take()),
            child: Mutex::new(child),
            kill_requested: AtomicBool::new(false),
            kill_notify: Notify::new(),
        };
        self.add(Arc::new(plugin_child)).map(Ok)
    }
}

impl process::HostChild for PluginHostState {
    fn id(&mut self, res: Resource<Child>) -> wasmtime::Result<Option<u32>> {
        Ok(self.get(&res)?.id)
    }

    fn drop(&mut self, res: Resource<Child>) -> wasmtime::Result<()> {
        self.drop(res)
    }
}

async fn read_some<R: AsyncReadExt + Unpin>(
    stream: &Mutex<Option<R>>,
    max_bytes: u32,
    name: &str,
) -> Result<Vec<u8>, String> {
    let mut stream = stream.lock().await;
    let Some(stream) = stream.as_mut() else {
        return Err(format!("{name} is not piped"));
    };
    let mut buf = vec![0; max_bytes.clamp(1, MAX_READ) as usize];
    let read = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
    buf.truncate(read);
    Ok(buf)
}

impl process::HostChildWithStore<PluginHostState> for HasSelf<PluginHostState> {
    async fn write_stdin(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
        data: Vec<u8>,
    ) -> wasmtime::Result<Result<(), String>> {
        let child = accessor.get_res(&res)?;
        let mut stdin = child.stdin.lock().await;
        let Some(stdin) = stdin.as_mut() else {
            return Ok(Err("stdin is not piped or was closed".to_string()));
        };
        Ok(stdin.write_all(&data).await.map_err(|e| e.to_string()))
    }

    async fn close_stdin(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
    ) -> wasmtime::Result<()> {
        let child = accessor.get_res(&res)?;
        child.stdin.lock().await.take();
        Ok(())
    }

    async fn read_stdout(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
        max_bytes: u32,
    ) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let child = accessor.get_res(&res)?;
        Ok(read_some(&child.stdout, max_bytes, "stdout").await)
    }

    async fn read_stdout_exact(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
        len: u32,
    ) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let child = accessor.get_res(&res)?;
        let mut stdout = child.stdout.lock().await;
        let Some(stdout) = stdout.as_mut() else {
            return Ok(Err("stdout is not piped".to_string()));
        };
        let mut buf = vec![0; len.min(MAX_READ) as usize];
        let mut filled = 0;
        while filled < buf.len() {
            match stdout.read(&mut buf[filled..]).await {
                Ok(0) => break,
                Ok(read) => filled += read,
                Err(error) => return Ok(Err(error.to_string())),
            }
        }
        buf.truncate(filled);
        Ok(Ok(buf))
    }

    async fn read_stderr(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
        max_bytes: u32,
    ) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let child = accessor.get_res(&res)?;
        Ok(read_some(&child.stderr, max_bytes, "stderr").await)
    }

    async fn try_wait(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
    ) -> wasmtime::Result<Result<Option<i32>, String>> {
        let child = accessor.get_res(&res)?;
        // Someone is in `wait`, so the program has not been seen exiting yet.
        let Ok(mut process) = child.child.try_lock() else {
            return Ok(Ok(None));
        };
        Ok(process
            .try_wait()
            .map(|status| status.map(exit_code))
            .map_err(|e| e.to_string()))
    }

    async fn wait(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
    ) -> wasmtime::Result<Result<i32, String>> {
        let child = accessor.get_res(&res)?;
        let mut process = child.child.lock().await;
        loop {
            let notified = child.kill_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if child.kill_requested.swap(false, Ordering::AcqRel) {
                let _ = process.start_kill();
            }
            tokio::select! {
                status = process.wait() => {
                    return Ok(status.map(exit_code).map_err(|e| e.to_string()));
                }
                () = &mut notified => {}
            }
        }
    }

    async fn kill(
        accessor: &Accessor<PluginHostState, Self>,
        res: Resource<Child>,
    ) -> wasmtime::Result<Result<(), String>> {
        let child = accessor.get_res(&res)?;
        if let Ok(mut process) = child.child.try_lock() {
            return Ok(process.start_kill().map_err(|e| e.to_string()));
        }
        // `wait` holds the process: it kills it when woken.
        child.kill_requested.store(true, Ordering::Release);
        child.kill_notify.notify_waiters();
        Ok(Ok(()))
    }
}
