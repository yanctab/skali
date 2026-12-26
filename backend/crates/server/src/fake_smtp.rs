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
    /// The address whose `RCPT TO` is refused.
    refused: Option<String>,
    mails: Vec<Received>,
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

    async fn start(seen: Seen) -> FakeSmtp {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a free port");
        let port = listener.local_addr().expect("an address").port();
        let seen = Arc::new(Mutex::new(seen));
        let kept = seen.clone();
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                tokio::spawn(converse(socket, kept.clone()));
            }
        });
        FakeSmtp { port, seen }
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
