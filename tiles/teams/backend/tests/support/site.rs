//! A website on 127.0.0.1 for the sync tests, which notes what it is asked.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The status of a page that is never answered.
pub const SILENT: u16 = 0;

#[derive(Default)]
struct State {
    /// The status and body by path; another path answers 404. A page with the
    /// status [`SILENT`] is never answered.
    pages: HashMap<String, (u16, String)>,
    /// The path of every request.
    requests: Vec<String>,
    /// The requests waiting for [`Site::release`], by held path.
    held: HashMap<String, Vec<TcpStream>>,
}

impl State {
    fn page(&self, path: &str) -> (u16, String) {
        self.pages
            .get(path)
            .cloned()
            .unwrap_or((404, String::new()))
    }
}

async fn answer(mut stream: TcpStream, status: u16, body: String) {
    // The body of a redirect is where it leads
    let (location, body) = match status {
        300..400 => (format!("Location: {body}\r\n"), String::new()),
        _ => (String::new(), body),
    };
    let answer = format!(
        "HTTP/1.1 {status} X\r\n{location}Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(answer.as_bytes()).await;
    let _ = stream.shutdown().await;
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
                let (status, body) = {
                    let mut state = shared.lock().unwrap();
                    state.requests.push(path.clone());
                    if let Some(waiting) = state.held.get_mut(&path) {
                        waiting.push(stream);
                        continue;
                    }
                    state.page(&path)
                };
                if status == SILENT {
                    unanswered.push(stream);
                    continue;
                }
                answer(stream, status, body).await;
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

    /// Keeps who asks for `path` from now on waiting, until
    /// [`Site::release`].
    pub fn hold(&self, path: &str) {
        let mut state = self.state.lock().unwrap();
        state.held.entry(path.to_string()).or_default();
    }

    /// Answers who is waiting for `path`, and holds it no longer.
    pub async fn release(&self, path: &str) {
        let (waiting, (status, body)) = {
            let mut state = self.state.lock().unwrap();
            let waiting = state.held.remove(path).unwrap_or_default();
            (waiting, state.page(path))
        };
        for stream in waiting {
            answer(stream, status, body.clone()).await;
        }
    }

    /// The paths asked for, in order.
    pub fn requested(&self) -> Vec<String> {
        self.state.lock().unwrap().requests.clone()
    }
}
