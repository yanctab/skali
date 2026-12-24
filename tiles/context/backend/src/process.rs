//! Running a converter on an uploaded file, which is not to be trusted.

use std::process::Stdio;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Why a program gave nothing.
pub enum Failed {
    /// It ran and did not succeed.
    Status,
}

/// Runs `program` with `input` on its standard input and gives its standard
/// output. No shell reads the arguments, and no file is written: the file
/// goes in and the text comes out through pipes. What the program says of a
/// failure is thrown away, since it may quote the file.
pub async fn run(program: &str, args: &[&str], input: &[u8]) -> Result<Vec<u8>, Failed> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // A request that is dropped takes its program with it
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Failed::Status)?;
    let mut stdin = child.stdin.take().expect("piped above");
    // At the same time, so that neither side waits for the other
    let write = async move {
        // A program that stops reading says why by how it ends
        let _ = stdin.write_all(input).await;
    };
    let (_, output) = tokio::join!(write, child.wait_with_output());
    let output = output.map_err(|_| Failed::Status)?;
    if !output.status.success() {
        return Err(Failed::Status);
    }
    Ok(output.stdout)
}
