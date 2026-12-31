//! A calendar server on 127.0.0.1, with a certificate that only the tests
//! trust: no test fetches from the internet.

use crate::why::Why;
use std::sync::{Arc, LazyLock, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::TlsAcceptor;

use super::calendar;

static CERTIFICATE: LazyLock<rcgen::CertifiedKey<rcgen::KeyPair>> = LazyLock::new(|| {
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

/// Takes TLS connections with the certificate the tests trust.
fn acceptor() -> TlsAcceptor {
    let key = PrivatePkcs8KeyDer::from(CERTIFICATE.signing_key.serialize_der());
    // Ring, as reqwest uses; rustls marks it as without post-quantum keys
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the versions are supported")
        .with_no_client_auth()
        .with_single_cert(
            vec![CERTIFICATE.cert.der().clone()],
            PrivateKeyDer::from(key),
        )
        .expect("the certificate is usable");
    TlsAcceptor::from(Arc::new(config))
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
        let acceptor = acceptor();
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

/// Runs on one thread, so that the clock can be paused and every log line
/// is written where the test reads it.
fn on_one_thread<F: std::future::Future>(test: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime is built")
        .block_on(test)
}

fn redirect(to: &str) -> Vec<u8> {
    answer("302 Found", &format!("Location: {to}\r\n"), b"")
}

/// A server that redirects `times` times before it gives the calendar.
async fn redirecting(times: usize) -> Server {
    Server::start(move |path| {
        let at: usize = path.trim_start_matches('/').parse().unwrap_or(0);
        if at < times {
            redirect(&format!("/{}", at + 1))
        } else {
            calendar_answer(b"the calendar")
        }
    })
    .await
}

#[test]
fn the_fetch_gives_the_answer_and_says_who_asks_but_not_from_where() {
    on_one_thread(async {
        let server = redirecting(1).await;
        let got = calendar(&format!("{}/0?key=k3y", server.address)).await;
        let requests = server.requests().concat().to_lowercase();
        let agent = format!(
            "user-agent: skali-calendar/{}\r\n",
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(
            (
                got,
                requests.matches(&agent).count(),
                requests.contains("referer")
            ),
            (Ok(b"the calendar".to_vec()), 2, false)
        );
    });
}

#[test]
fn only_https_is_fetched_after_a_redirect_too_and_at_most_five_redirects() {
    on_one_thread(async {
        let plain = Server::start(|_| redirect("http://127.0.0.1:1/calendar")).await;
        let five = redirecting(5).await;
        let six = redirecting(6).await;
        let leads_elsewhere = "the calendar address redirects to one that is not https, \
                               or more than 5 times";
        assert_eq!(
            (
                said(calendar("http://127.0.0.1:1/calendar").await),
                said(calendar(&plain.address).await),
                calendar(&five.address).await.is_ok(),
                said(calendar(&six.address).await),
            ),
            (
                Err("the calendar address is not an https address".to_string()),
                Err(leads_elsewhere.to_string()),
                true,
                Err(leads_elsewhere.to_string()),
            )
        );
    });
}

#[test]
fn an_answer_that_is_not_2xx_is_a_failed_fetch() {
    on_one_thread(async {
        let server = Server::start(|_| answer("404 Not Found", "", b"the calendar")).await;
        assert_eq!(
            said(calendar(&server.address).await),
            Err("the calendar server answered 404".to_string())
        );
    });
}

/// The cap is counted while reading: these answers do not say their length.
#[test]
fn an_answer_of_more_than_20_mb_is_refused() {
    on_one_thread(async {
        const CAP: usize = 20 * 1024 * 1024;
        let server = Server::start(|path| {
            let length = CAP + usize::from(path == "/more");
            let head = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
            [head, vec![b'x'; length]].concat()
        })
        .await;
        assert_eq!(
            (
                calendar(&server.address).await.map(|body| body.len()),
                said(calendar(&format!("{}/more", server.address)).await),
            ),
            (
                Ok(CAP),
                Err("the calendar is larger than 20 MB".to_string())
            )
        );
    });
}

#[test]
fn a_connection_that_is_not_made_is_given_up_on_after_30_seconds() {
    on_one_thread(async {
        // Taken by the system, and the TLS handshake is never answered
        let silent = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = format!("https://{}/", silent.local_addr().expect("an address"));
        // The clock jumps to the next timer when there is nothing to do
        tokio::time::pause();
        let start = tokio::time::Instant::now();
        let got = calendar(&address).await;
        assert_eq!(
            (said(got), start.elapsed().as_secs()),
            (
                Err("could not connect to the calendar server within 30 seconds".to_string()),
                30
            )
        );
    });
}

#[test]
fn a_server_that_does_not_answer_is_given_up_on_after_60_seconds() {
    on_one_thread(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = format!("https://{}/", listener.local_addr().expect("an address"));
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("a connection");
            let mut stream = acceptor().accept(stream).await.expect("a handshake");
            // Only now, so that the clock does not jump past the handshake
            tokio::time::pause();
            let mut request = Vec::new();
            // Ends when the client gives up
            let _ = stream.read_to_end(&mut request).await;
        });
        let start = tokio::time::Instant::now();
        let got = calendar(&address).await;
        assert_eq!(
            (said(got), start.elapsed().as_secs()),
            (
                Err("the calendar server did not answer within 60 seconds".to_string()),
                60
            )
        );
    });
}

/// What was fetched, with why not as the sentence it is logged as.
fn said<T>(fetched: Result<T, Why>) -> Result<T, String> {
    fetched.map_err(|why| why.to_string())
}
