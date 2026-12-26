//! An SMTP server for tests, on this machine: it speaks enough SMTP for a
//! mail to be handed over, and keeps what it was told.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// One mail the server took.
#[derive(Debug, Clone, Default)]
pub(crate) struct Received {
    /// The addresses of its `RCPT TO` commands.
    pub recipients: Vec<String>,
    /// Headers and body.
    pub data: String,
}

/// What the server was told, over all its connections.
#[derive(Debug, Default)]
struct Seen {
    connections: usize,
    /// What it does with a connection instead of conversing.
    broken: Option<Broken>,
    /// The address whose `RCPT TO` is refused.
    refused: Option<String>,
    mails: Vec<Received>,
}

#[derive(Debug, Clone, Copy)]
enum Broken {
    /// Keeps the connection open and never says anything.
    Silent,
    /// Closes the connection at once.
    Closing,
}

pub(crate) struct FakeSmtp {
    pub port: u16,
    seen: Arc<Mutex<Seen>>,
}

impl FakeSmtp {
    /// Takes every mail.
    pub async fn accepting() -> FakeSmtp {
        Self::start(Seen::default()).await
    }

    /// Takes every mail but those to this address.
    pub async fn refusing(address: &str) -> FakeSmtp {
        Self::start(Seen {
            refused: Some(address.to_string()),
            ..Seen::default()
        })
        .await
    }

    /// Takes connections and never answers them.
    pub async fn silent() -> FakeSmtp {
        Self::start(Seen {
            broken: Some(Broken::Silent),
            ..Seen::default()
        })
        .await
    }

    /// Takes connections and closes them.
    pub async fn closing() -> FakeSmtp {
        Self::start(Seen {
            broken: Some(Broken::Closing),
            ..Seen::default()
        })
        .await
    }

    async fn start(seen: Seen) -> FakeSmtp {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a free port");
        let port = listener.local_addr().expect("an address").port();
        let seen = Arc::new(Mutex::new(seen));
        let kept = seen.clone();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                let broken = {
                    let mut seen = kept.lock().unwrap();
                    seen.connections += 1;
                    seen.broken
                };
                match broken {
                    None => {
                        tokio::spawn(converse(socket, kept.clone()));
                    }
                    Some(Broken::Silent) => held.push(socket),
                    Some(Broken::Closing) => drop(socket),
                }
            }
        });
        FakeSmtp { port, seen }
    }

    /// How many times it has been connected to.
    pub fn connections(&self) -> usize {
        self.seen.lock().unwrap().connections
    }

    pub fn mails(&self) -> Vec<Received> {
        self.seen.lock().unwrap().mails.clone()
    }
}

/// One connection, from the greeting until the client leaves.
async fn converse(socket: impl AsyncRead + AsyncWrite + Unpin, seen: Arc<Mutex<Seen>>) {
    let mut socket = BufReader::new(socket);
    let mut mail = Received::default();
    let mut reply = "220 fake ready".to_string();
    loop {
        let line = format!("{reply}\r\n");
        if socket.write_all(line.as_bytes()).await.is_err() {
            return;
        }
        let Some(command) = read_line(&mut socket).await else {
            return;
        };
        let verb = command.split([' ', ':']).next().unwrap_or("").to_uppercase();
        reply = match verb.as_str() {
            "EHLO" => "250 fake".to_string(),
            "MAIL" => "250 ok".to_string(),
            "RCPT" => {
                let address = command
                    .split_once('<')
                    .and_then(|(_, rest)| rest.split_once('>'))
                    .map_or("", |(address, _)| address);
                if seen.lock().unwrap().refused.as_deref() == Some(address) {
                    format!("550 <{address}> is not known here")
                } else {
                    mail.recipients.push(address.to_string());
                    "250 ok".to_string()
                }
            }
            "DATA" => {
                if socket.write_all(b"354 go on\r\n").await.is_err() {
                    return;
                }
                loop {
                    match read_line(&mut socket).await {
                        Some(line) if line == "." => break,
                        Some(line) => {
                            mail.data.push_str(&line);
                            mail.data.push('\n');
                        }
                        None => return,
                    }
                }
                seen.lock().unwrap().mails.push(std::mem::take(&mut mail));
                "250 taken".to_string()
            }
            "QUIT" => {
                let _ = socket.write_all(b"221 bye\r\n").await;
                return;
            }
            _ => "502 not known".to_string(),
        };
    }
}

async fn read_line(socket: &mut BufReader<impl AsyncRead + Unpin>) -> Option<String> {
    let mut line = String::new();
    match socket.read_line(&mut line).await {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
    }
}
