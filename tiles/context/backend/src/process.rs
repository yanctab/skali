//! Running a converter on an uploaded file, which is not to be trusted.

use std::io::ErrorKind;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::{timeout_at, Instant};

/// The most a program may give, in bytes.
const MOST_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;

/// Who converts next: one at a time, for every converter together.
pub struct Queue(Semaphore);

impl Default for Queue {
    fn default() -> Queue {
        Queue(Semaphore::new(1))
    }
}

impl Queue {
    /// Waits for the turn, which lasts as long as what is given is held.
    /// Nothing, if it is not there within `wait`.
    pub async fn turn(&self, wait: Duration) -> Option<SemaphorePermit<'_>> {
        let acquired = tokio::time::timeout(wait, self.0.acquire()).await;
        Some(acquired.ok()?.expect("the queue is never closed"))
    }
}

/// Why a program gave nothing.
pub enum Failed {
    /// The server does not have it.
    Missing,
    /// It had not ended by the deadline.
    TooSlow,
    /// It gave more than is taken.
    TooMuch,
    /// It ended with this status, or with none: a signal killed it.
    Status(Option<i32>),
}

/// The time `limit` from now, which every program of one conversion is to be
/// done by.
pub fn deadline(limit: Duration) -> Instant {
    Instant::now() + limit
}

/// Runs `program` with `input` on its standard input and gives its standard
/// output. No shell reads the arguments, and no file is written: the file
/// goes in and the text comes out through pipes. What the program says of a
/// failure is thrown away, since it may quote the file.
pub async fn run(
    program: &Path,
    args: &[&str],
    input: &[u8],
    deadline: Instant,
) -> Result<Vec<u8>, Failed> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // A request that is dropped takes its program with it
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::PermissionDenied => Failed::Missing,
            _ => Failed::Status(None),
        })?;
    let mut stdin = child.stdin.take().expect("piped above");
    let stdout = child.stdout.take().expect("piped above");
    let work = async {
        // At the same time, so that neither side waits for the other
        let write = async move {
            // A program that stops reading says why by how it ends
            let _ = stdin.write_all(input).await;
        };
        let read = async move {
            let mut output = Vec::new();
            let mut limited = stdout.take(MOST_OUTPUT_BYTES + 1);
            limited.read_to_end(&mut output).await.map(|_| output)
        };
        let (_, output) = tokio::join!(write, read);
        let output = output.map_err(|_| Failed::Status(None))?;
        if output.len() as u64 > MOST_OUTPUT_BYTES {
            return Err(Failed::TooMuch);
        }
        let status = child.wait().await.map_err(|_| Failed::Status(None))?;
        match status.success() {
            true => Ok(output),
            false => Err(Failed::Status(status.code())),
        }
    };
    let done = timeout_at(deadline, work)
        .await
        .unwrap_or(Err(Failed::TooSlow));
    if done.is_err() {
        // Ends a program that still runs, and waits for it to be gone
        let _ = child.kill().await;
    }
    done
}
