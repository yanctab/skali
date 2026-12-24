//! A website on 127.0.0.1 for the crawl tests, which notes what it is asked.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// The status of a page that is never answered.
pub const SILENT: u16 = 0;

#[derive(Default)]
struct State {
    /// The status and body by path; another path answers 404. A page with the
    /// status [`SILENT`] is never answered.
    pages: HashMap<String, (u16, String)>,
    /// The path and User-Agent of every request.
    requests: Vec<(String, String)>,
}

pub struct Site {
    pub address: String,
    state: Arc<Mutex<State>>,
}

impl Site {
    pub async fn start() -> Site {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        tokio::spawn(async move {
            // Kept open, so that who asked goes on waiting
            let mut unanswered = Vec::new();
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    match stream.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(read) => request.extend_from_slice(&buffer[..read]),
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default().to_string();
                let agent = request
                    .lines()
                    .find_map(|line| line.strip_prefix("user-agent: "))
                    .unwrap_or_default()
                    .to_string();
                let (status, body) = {
                    let mut state = shared.lock().unwrap();
                    state.requests.push((path.clone(), agent));
                    state
                        .pages
                        .get(&path)
                        .cloned()
                        .unwrap_or((404, String::new()))
                };
                if status == SILENT {
                    unanswered.push(stream);
                    continue;
                }
                // The body of a redirect is where it leads
                let (location, body) = match status {
                    300..400 => (format!("Location: {body}\r\n"), String::new()),
                    _ => (String::new(), body),
                };
                let answer = format!(
                    "HTTP/1.1 {status} X\r\n{location}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(answer.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        Site { address, state }
    }

    pub fn serve(&self, path: &str, status: u16, body: &str) {
        let page = (status, body.to_string());
        self.state
            .lock()
            .unwrap()
            .pages
            .insert(path.to_string(), page);
    }

    /// The User-Agent of each request, in order.
    pub fn agents(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        state
            .requests
            .iter()
            .map(|(_, agent)| agent.clone())
            .collect()
    }

    /// The paths asked for, in order.
    pub fn requested(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        state
            .requests
            .iter()
            .map(|(path, _)| path.clone())
            .collect()
    }
}
