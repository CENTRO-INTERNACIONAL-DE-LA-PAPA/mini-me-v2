//! Running Python code an AI model wrote. Callers use only `CodeRunner`, so a sandboxed backend
//! can replace the on-device one.

pub mod on_device;

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::projects::assets::MAX_WRITE_BYTES;
use crate::projects::paths::ProjectPaths;

pub const TIME_LIMIT: Duration = Duration::from_secs(120);
const MAX_CODE_BYTES: usize = 64 * 1024;
const MAX_INPUT_BYTES: usize = 200 * 1024 * 1024;
const MAX_SAVED_FILES: usize = 20;

pub struct Job {
    pub code: String,
    pub inputs: Vec<InputFile>,
    pub time_limit: Duration,
}

pub struct InputFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct Outcome {
    pub printed: String,
    pub error: Option<CodeError>,
    pub saved: Vec<SavedFile>,
    pub dropped: Vec<Dropped>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeError {
    #[serde(rename = "type")]
    pub kind: String,
    pub message: String,
    pub traceback: String,
}

#[derive(Debug)]
pub struct SavedFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dropped {
    pub name: String,
    pub reason: String,
}

pub type Stop<'a> = &'a dyn Fn() -> bool;

pub trait CodeRunner: Send + Sync {
    fn run(&self, project: &ProjectPaths, job: Job, stop: Stop) -> AppResult<Outcome>;
}

/// Every caller runs code through here, so the limits hold whichever backend serves it.
pub fn run(
    runner: &dyn CodeRunner,
    project: &ProjectPaths,
    job: Job,
    stop: Stop,
) -> AppResult<Outcome> {
    check_sizes(&job)?;
    let mut outcome = runner.run(project, job, stop)?;
    keep_within_limits(&mut outcome);
    Ok(outcome)
}

fn check_sizes(job: &Job) -> AppResult<()> {
    if job.code.len() > MAX_CODE_BYTES {
        return Err(AppError::invalid_input("The code may be at most 64 KiB."));
    }
    let inputs: usize = job.inputs.iter().map(|input| input.bytes.len()).sum();
    if inputs > MAX_INPUT_BYTES {
        return Err(AppError::invalid_input(
            "The input files may total at most 200 MiB.",
        ));
    }
    Ok(())
}

fn keep_within_limits(outcome: &mut Outcome) {
    let mut kept = Vec::new();
    for file in std::mem::take(&mut outcome.saved) {
        let reason = if file.size > MAX_WRITE_BYTES as u64 {
            "it is larger than 32 MiB"
        } else if kept.len() == MAX_SAVED_FILES {
            "a run may save at most 20 files"
        } else {
            kept.push(file);
            continue;
        };
        outcome.dropped.push(Dropped {
            name: file.name,
            reason: reason.to_string(),
        });
    }
    outcome.saved = kept;
}
