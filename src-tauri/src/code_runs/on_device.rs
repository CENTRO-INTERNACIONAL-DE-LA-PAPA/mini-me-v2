//! Runs each job as a fresh process of the bundled Python, in its own `sandboxes/<run-id>/`
//! folder, under the guard in `runner/run_code.py`. Not a sandbox: the guard limits careless
//! code only.

use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::code_runs::{CodeError, CodeRunner, Dropped, Job, Outcome, SavedFile, Stop};
use crate::error::{AppError, AppResult};
use crate::projects::assets;
use crate::projects::paths::ProjectPaths;
use crate::protocol::new_id;
use crate::sidecar::{Launch, hide_console};
use crate::sync::locked;

pub(crate) const POLL: Duration = Duration::from_millis(100);
const STDERR_FILE: &str = "stderr.txt";

pub struct OnDevice {
    python: PathBuf,
    runner: PathBuf,
    packages: Option<PathBuf>,
    home: PathBuf,
    data_root: PathBuf,
    turns: Turns,
}

#[derive(Default)]
struct Turns {
    next: AtomicU64,
    queue: Mutex<VecDeque<u64>>,
    changed: Condvar,
}

#[derive(Deserialize)]
struct RunnerResult {
    printed: String,
    error: Option<CodeError>,
}

impl OnDevice {
    pub fn new(launch: &Launch, runner: PathBuf, home: PathBuf, data_root: PathBuf) -> Self {
        Self {
            python: launch.python(),
            runner,
            packages: launch.packages(),
            home,
            data_root,
            turns: Turns::default(),
        }
    }

    fn command(&self, folder: &Path) -> AppResult<Command> {
        let mut command = Command::new(&self.python);
        command
            .args(["-I", "-X", "utf8"])
            .arg(&self.runner)
            .arg(&self.home)
            .arg(&self.data_root);
        if let Some(packages) = &self.packages {
            command.arg(packages);
        }
        isolate(&mut command, folder);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(File::create(folder.join(STDERR_FILE))?);
        hide_console(&mut command);
        Ok(command)
    }
}

impl CodeRunner for OnDevice {
    fn run(&self, project: &ProjectPaths, job: Job, stop: Stop) -> AppResult<Outcome> {
        let folder = prepare_folder(project, &job)?;
        let _turn = self.turns.wait(stop)?;
        let child = self.command(&folder)?.spawn().map_err(|e| {
            AppError::new("runner_unavailable", format!("Python did not start: {e}"))
        })?;
        let status = finish(child, job.time_limit, stop)?;
        read_outcome(&folder, status)
    }
}

impl Turns {
    fn wait(&self, stop: Stop) -> AppResult<Turn<'_>> {
        let mut queue = locked(&self.queue);
        let ticket = self.next.fetch_add(1, Ordering::Relaxed);
        queue.push_back(ticket);
        while queue.front() != Some(&ticket) {
            if stop() {
                queue.retain(|t| *t != ticket);
                return Err(call_ended());
            }
            queue = self
                .changed
                .wait_timeout(queue, POLL)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
        Ok(Turn { turns: self })
    }
}

struct Turn<'a> {
    turns: &'a Turns,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        locked(&self.turns.queue).pop_front();
        self.turns.changed.notify_all();
    }
}

fn finish(mut child: Child, time_limit: Duration, stop: Stop) -> AppResult<ExitStatus> {
    let deadline = Instant::now() + time_limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let ended = if stop() {
            call_ended()
        } else if Instant::now() >= deadline {
            AppError::new(
                "timed_out",
                format!("The code ran longer than {} seconds.", time_limit.as_secs()),
            )
        } else {
            std::thread::sleep(POLL);
            continue;
        };
        let _ = child.kill();
        let _ = child.wait();
        return Err(ended);
    }
}

/// Runs in `folder` with none of the app's environment: no secrets, and home, temporary and
/// matplotlib folders inside the run's folder.
fn isolate(command: &mut Command, folder: &Path) {
    command.current_dir(folder).env_clear();
    if let Some(system_root) = std::env::var_os("SYSTEMROOT") {
        command.env("SYSTEMROOT", system_root);
    }
    for name in ["HOME", "TMP", "TEMP", "TMPDIR", "MPLCONFIGDIR"] {
        command.env(name, folder);
    }
    command.env("LOKY_MAX_CPU_COUNT", "1");
    command.env("MPLBACKEND", "Agg");
}

fn call_ended() -> AppError {
    AppError::new("call_not_active", "This Trait call has ended.")
}

fn prepare_folder(project: &ProjectPaths, job: &Job) -> AppResult<PathBuf> {
    let folder = project.resolve(&format!("sandboxes/{}", new_id()))?;
    std::fs::create_dir_all(folder.join("input"))?;
    std::fs::create_dir_all(folder.join("output"))?;
    std::fs::write(folder.join("run.py"), &job.code)?;
    for input in &job.inputs {
        assets::names::check_name(&input.name)?;
        std::fs::write(folder.join("input").join(&input.name), &input.bytes)?;
    }
    Ok(folder)
}

fn read_outcome(folder: &Path, status: ExitStatus) -> AppResult<Outcome> {
    let result = std::fs::read_to_string(folder.join("result.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<RunnerResult>(&text).ok())
        .unwrap_or_else(|| RunnerResult {
            printed: String::new(),
            error: Some(CodeError {
                kind: "ProcessEnded".to_string(),
                message: format!("The code's process ended without a result ({status})."),
                traceback: std::fs::read_to_string(folder.join(STDERR_FILE)).unwrap_or_default(),
            }),
        });
    let (saved, dropped) = saved_files(&folder.join("output"))?;
    Ok(Outcome {
        printed: result.printed,
        error: result.error,
        saved,
        dropped,
    })
}

fn saved_files(output: &Path) -> AppResult<(Vec<SavedFile>, Vec<Dropped>)> {
    let mut saved = Vec::new();
    let mut dropped = Vec::new();
    let mut folders = vec![output.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            let name = path
                .strip_prefix(output)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            if file_type.is_dir() {
                folders.push(path);
            } else if folder != output {
                let reason = "files in a subfolder of output/ are not saved".to_string();
                dropped.push(Dropped { name, reason });
            } else if file_type.is_file() {
                let size = entry.metadata()?.len();
                saved.push(SavedFile { name, path, size });
            }
        }
    }
    saved.sort_by(|a, b| a.name.cmp(&b.name));
    dropped.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((saved, dropped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_gets_none_of_the_apps_environment() {
        let dir = tempfile::tempdir().unwrap();
        let mut command = if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.args(["/C", "set"]);
            command
        } else {
            Command::new("env")
        };
        isolate(&mut command, dir.path());
        let output = command.output().unwrap();
        let names: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.split_once('=').map(|(name, _)| name.to_uppercase()))
            .collect();
        let allowed = [
            "SYSTEMROOT",
            "HOME",
            "TMP",
            "TEMP",
            "TMPDIR",
            "MPLCONFIGDIR",
            "LOKY_MAX_CPU_COUNT",
            "MPLBACKEND",
        ];
        let set_by_cmd_itself = ["COMSPEC", "PATHEXT", "PROMPT"];
        let inherited: Vec<_> = names
            .iter()
            .filter(|n| !allowed.contains(&n.as_str()) && !set_by_cmd_itself.contains(&n.as_str()))
            .collect();
        assert!(inherited.is_empty(), "inherited {inherited:?}");
        assert!(names.contains(&"HOME".to_string()));
    }
}
