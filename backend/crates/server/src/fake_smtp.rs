//! An SMTP server for tests, on this machine: it speaks enough SMTP for a
//! mail to be handed over, and keeps what it was told.

use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::TlsAcceptor;

static CERTIFICATE: LazyLock<rcgen::CertifiedKey<rcgen::KeyPair>> = LazyLock::new(|| {
    rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).expect("a certificate")
});

/// The server's own certificate, which a client of it has to trust.
pub(crate) fn certificate() -> Vec<u8> {
    CERTIFICATE.cert.der().to_vec()
}

fn acceptor() -> TlsAcceptor {
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        CERTIFICATE.signing_key.serialize_der(),
    ));
    // ring, as everywhere else in skali's build
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the protocol versions")
        .with_no_client_auth()
        .with_single_cert(vec![CERTIFICATE.cert.der().clone()], key)
        .expect("the certificate fits its key");
    TlsAcceptor::from(Arc::new(config))
}

/// When a connection is encrypted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Encryption {
    #[default]
    Never,
    /// When the client asks with `STARTTLS`.
    OnRequest,
    FromTheStart,
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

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
    encryption: Encryption,
    /// The verb of each command, with `(TLS)` where encryption began.
    commands: Vec<String>,
    connections: usize,
    /// What it does with a connection instead of conversing.
    broken: Option<Broken>,
    /// The address whose `RCPT TO` is refused.
    refused: Option<String>,
    refuses_login: bool,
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

    /// Takes every login for a wrong one, over TLS.
    pub async fn refusing_login() -> FakeSmtp {
        Self::start(Seen {
            encryption: Encryption::OnRequest,
            refuses_login: true,
            ..Seen::default()
        })
        .await
    }

    /// Takes every mail, over TLS, and offers a login.
    pub async fn encrypted(encryption: Encryption) -> FakeSmtp {
        Self::start(Seen {
            encryption,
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
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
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
                        tokio::spawn(connection(socket, kept.clone()));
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

    pub fn commands(&self) -> Vec<String> {
        self.seen.lock().unwrap().commands.clone()
    }

    pub fn mails(&self) -> Vec<Received> {
        self.seen.lock().unwrap().mails.clone()
    }
}

/// One connection, from the greeting until the client leaves.
async fn connection(socket: TcpStream, seen: Arc<Mutex<Seen>>) {
    let encryption = seen.lock().unwrap().encryption;
    let mut socket: Pin<Box<dyn Stream>> = Box::pin(socket);
    let mut encrypted = false;
    let mut greet = true;
    loop {
        if encryption == Encryption::FromTheStart && !encrypted {
            socket = match upgrade(socket, &seen).await {
                Some(socket) => socket,
                None => return,
            };
            encrypted = true;
        }
        let offers = match encryption {
            Encryption::Never => "250-fake\r\n250 AUTH PLAIN LOGIN",
            Encryption::OnRequest if !encrypted => "250-fake\r\n250 STARTTLS",
            _ => "250-fake\r\n250 AUTH PLAIN LOGIN",
        };
        // The connection again when the client asked to encrypt it
        let Some(plain) = converse(socket, greet, offers, &seen).await else {
            return;
        };
        socket = match upgrade(plain, &seen).await {
            Some(socket) => socket,
            None => return,
        };
        encrypted = true;
        greet = false;
    }
}

async fn upgrade(socket: Pin<Box<dyn Stream>>, seen: &Mutex<Seen>) -> Option<Pin<Box<dyn Stream>>> {
    let socket = acceptor().accept(socket).await.ok()?;
    seen.lock().unwrap().commands.push("(TLS)".to_string());
    Some(Box::pin(socket))
}

async fn converse(
    socket: Pin<Box<dyn Stream>>,
    greet: bool,
    offers: &str,
    seen: &Mutex<Seen>,
) -> Option<Pin<Box<dyn Stream>>> {
    let mut socket = BufReader::new(socket);
    let mut mail = Received::default();
    let mut reply = greet.then(|| "220 fake ready".to_string());
    loop {
        if let Some(reply) = &reply {
            let line = format!("{reply}\r\n");
            socket.write_all(line.as_bytes()).await.ok()?;
            socket.flush().await.ok()?;
        }
        let command = read_line(&mut socket).await?;
        let verb = command
            .split([' ', ':'])
            .next()
            .unwrap_or("")
            .to_uppercase();
        seen.lock().unwrap().commands.push(verb.clone());
        reply = Some(match verb.as_str() {
            "EHLO" => offers.to_string(),
            "STARTTLS" => {
                socket.write_all(b"220 go on\r\n").await.ok()?;
                socket.flush().await.ok()?;
                return Some(socket.into_inner());
            }
            "AUTH" if seen.lock().unwrap().refuses_login => {
                "535 the password of panel@club.example is wrong".to_string()
            }
            "AUTH" => "235 welcome".to_string(),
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
                socket.write_all(b"354 go on\r\n").await.ok()?;
                socket.flush().await.ok()?;
                loop {
                    match read_line(&mut socket).await {
                        Some(line) if line == "." => break,
                        Some(line) => {
                            mail.data.push_str(&line);
                            mail.data.push('\n');
                        }
                        None => return None,
                    }
                }
                seen.lock().unwrap().mails.push(std::mem::take(&mut mail));
                "250 taken".to_string()
            }
            "QUIT" => {
                let _ = socket.write_all(b"221 bye\r\n").await;
                return None;
            }
            _ => "502 not known".to_string(),
        });
    }
}

async fn read_line(socket: &mut BufReader<impl AsyncRead + Unpin>) -> Option<String> {
    let mut line = String::new();
    match socket.read_line(&mut line).await {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
    }
}
