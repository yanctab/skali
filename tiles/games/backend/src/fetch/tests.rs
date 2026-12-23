//! A calendar server on 127.0.0.1, with a certificate that only the tests
//! trust: no test fetches from the internet.

use std::sync::{Arc, LazyLock, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::TlsAcceptor;

static CERTIFICATE: LazyLock<rcgen::CertifiedKey> = LazyLock::new(|| {
    rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()])
        .expect("a certificate is made")
});

pub fn trusting_the_test_server(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    let der = CERTIFICATE.cert.der();
    let root = reqwest::Certificate::from_der(der).expect("the certificate is read");
    // No proxy of the environment stands between the test and its server
    builder.add_root_certificate(root).no_proxy()
}

/// An HTTP answer with a body and any further header lines.
pub fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

pub fn calendar_answer(calendar: &[u8]) -> Vec<u8> {
    answer("200 OK", "Content-Type: text/calendar\r\n", calendar)
}

pub struct Server {
    /// Such as `https://127.0.0.1:40001`.
    pub address: String,
    /// The head of every request, in the order they came.
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Answers each request with what `respond` makes of its path.
    pub async fn start(respond: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> Server {
        let key = PrivatePkcs8KeyDer::from(CERTIFICATE.key_pair.serialize_der());
        // Ring, as reqwest uses; rustls marks it as without post-quantum keys
        #[allow(deprecated)]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("the versions are supported")
            .with_no_client_auth()
            .with_single_cert(vec![CERTIFICATE.cert.der().clone()], PrivateKeyDer::from(key))
            .expect("the certificate is usable");
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (seen, respond) = (requests.clone(), Arc::new(respond));
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (acceptor, seen, respond) = (acceptor.clone(), seen.clone(), respond.clone());
                tokio::spawn(async move {
                    let Ok(mut stream) = acceptor.accept(stream).await else {
                        return;
                    };
                    let mut head = Vec::new();
                    let mut byte = [0];
                    while !head.ends_with(b"\r\n\r\n") {
                        if stream.read(&mut byte).await.unwrap_or(0) == 0 {
                            return;
                        }
                        head.push(byte[0]);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split(' ').nth(1).unwrap_or_default().to_string();
                    seen.lock().unwrap().push(head);
                    // The client may hang up before all of it is written
                    let _ = stream.write_all(&respond(&path)).await;
                    let _ = stream.shutdown().await;
                });
            }
        });
        Server {
            address: format!("https://127.0.0.1:{port}"),
            requests,
        }
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}
