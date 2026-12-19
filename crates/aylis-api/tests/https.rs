//! O HTTPS direto na API: HTTP/1.1 e HTTP/2 na mesma porta, o que não conecta e a parada.
//!
//! O certificado (`localhost`, assinado por ele mesmo) é feito na hora e apagado no fim.
#![cfg(feature = "https")]

mod support;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aylis_api::{ApiResponse, ApiServer, register_route};
use aylis_core::Ui;
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::rt::{TokioExecutor, TokioIo};
use serde_json::{Value, json};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName};
use tokio_rustls::rustls::{ClientConfig, RootCertStore, crypto::ring::default_provider};

/// Um certificado numa pasta temporária.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aylis_api_https_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let made = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        std::fs::write(dir.join("localhost.crt"), made.cert.pem()).unwrap();
        std::fs::write(dir.join("localhost.key"), made.signing_key.serialize_pem()).unwrap();
        Self(dir)
    }

    fn cert(&self) -> String {
        self.0.join("localhost.crt").display().to_string()
    }

    fn key(&self) -> String {
        self.0.join("localhost.key").display().to_string()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(files: &Files, server: Value) -> Ui {
    let mut ui = support::new_ui();
    register_route(&mut ui, "dmApi.eco", |_, ctx| Ok(ApiResponse::bytes("application/octet-stream", ctx.body().to_vec())));
    register_route(&mut ui, "dmApi.lento", |_, _| {
        std::thread::sleep(Duration::from_millis(400));
        Ok(ApiResponse::text("ok"))
    });
    let mut api = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false, "tls_cert": files.cert(), "tls_key": files.key() });
    for (k, v) in server.as_object().unwrap() {
        api[k] = v.clone();
    }
    let form = json!({ "class": "DataModule", "name": "dmApi", "children": [api, { "class": "ApiModule", "name": "mod", "children": [
        { "class": "ApiRoute", "name": "rotEco", "methods": "post", "path": "/eco", "handler": "eco", "access": "public", "max_body": 5_000_000 },
        { "class": "ApiRoute", "name": "rotLento", "path": "/lento", "handler": "lento", "access": "public" } ] }] });
    aylis_json::load(&mut ui, &json!({ "aylis": 1, "root": form }).to_string(), None).unwrap();
    ui
}

/// Liga: a porta ou o erro.
fn start(ui: &mut Ui) -> Result<u16, String> {
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", true).unwrap();
    ui.set_time(ui.time() + 1.0);
    ui.run_timers();
    let server = ui.get::<ApiServer>(id).unwrap();
    if !server.running() {
        return Err(server.last_error());
    }
    let url = server.url();
    Ok(url.strip_prefix("https://127.0.0.1:").unwrap_or_else(|| panic!("{url}")).trim_end_matches("/api").parse().unwrap())
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
}

async fn connect(files: &Files, port: u16, protocols: &[&str]) -> std::io::Result<TlsStream<tokio::net::TcpStream>> {
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from_pem_file(files.cert()).unwrap()).unwrap();
    let mut config = ClientConfig::builder_with_provider(Arc::new(default_provider())).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth();
    config.alpn_protocols = protocols.iter().map(|p| p.as_bytes().to_vec()).collect();
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
    TlsConnector::from(Arc::new(config)).connect(ServerName::try_from("localhost").unwrap(), stream).await
}

fn request(method: &str, path: &str, body: Vec<u8>) -> hyper::Request<Full<Bytes>> {
    hyper::Request::builder().method(method).uri(format!("https://localhost{path}")).header("host", "localhost").body(Full::new(body.into())).unwrap()
}

#[test]
fn both_versions_of_http_answer_on_the_same_port() {
    let files = Files::new("versions");
    let mut ui = app(&files, json!({}));
    let port = start(&mut ui).unwrap();
    runtime().block_on(async {
        let body: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let stream = connect(&files, port, &["h2", "http/1.1"]).await.unwrap();
        assert_eq!(stream.get_ref().1.alpn_protocol(), Some(&b"h2"[..]));
        let (send, connection) = hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(stream)).await.unwrap();
        tokio::spawn(connection);
        let r = send.clone().send_request(request("POST", "/api/eco", body.clone())).await.unwrap();
        assert_eq!((r.status().as_u16(), r.version()), (200, hyper::Version::HTTP_2));
        assert!(r.into_body().collect().await.unwrap().to_bytes() == body, "os bytes inteiros nos dois sentidos");
        // Vários ao mesmo tempo na mesma conexão.
        let began = Instant::now();
        let all: Vec<_> = (0..6).map(|_| tokio::spawn(send.clone().send_request(request("GET", "/api/lento", vec![])))).collect();
        for r in all {
            assert_eq!(r.await.unwrap().unwrap().status().as_u16(), 200);
        }
        assert!(began.elapsed() < Duration::from_millis(1600), "um por vez levariam 2,4 s: {:?}", began.elapsed());

        let stream = connect(&files, port, &[]).await.unwrap();
        let (mut send, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.unwrap();
        tokio::spawn(connection);
        for _ in 0..2 {
            let r = send.send_request(request("POST", "/api/eco", body.clone())).await.unwrap();
            assert_eq!((r.status().as_u16(), r.version()), (200, hyper::Version::HTTP_11));
            assert!(r.into_body().collect().await.unwrap().to_bytes() == body);
        }
    });
}

#[test]
fn who_does_not_speak_https_is_dropped_and_the_rest_goes_on() {
    let files = Files::new("dropped");
    let mut ui = app(&files, json!({ "max_connections": 4 }));
    let port = start(&mut ui).unwrap();
    for _ in 0..8 {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(b"GET /api/lento HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut raw = Vec::new();
        let _ = s.read_to_end(&mut raw);
        assert!(!raw.starts_with(b"HTTP"), "nada em claro");
    }
    runtime().block_on(async { assert!(connect(&files, port, &["h2"]).await.is_ok(), "as vagas voltaram") });
}

#[test]
fn stopping_waits_for_the_request_in_progress() {
    let files = Files::new("stopping");
    let mut ui = app(&files, json!({}));
    let port = start(&mut ui).unwrap();
    let rt = runtime();
    let asking = rt.spawn(async move {
        let stream = connect(&files, port, &["h2"]).await.unwrap();
        let (mut send, connection) = hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(stream)).await.unwrap();
        tokio::spawn(connection);
        let r = send.send_request(request("GET", "/api/lento", vec![])).await.unwrap();
        (r.status().as_u16(), r.into_body().collect().await.unwrap().to_bytes())
    });
    std::thread::sleep(Duration::from_millis(200));
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", false).unwrap();
    assert_eq!(rt.block_on(asking).unwrap(), (200, Bytes::from_static(b"ok")));
}

#[test]
fn a_wrong_certificate_stops_the_start() {
    let files = Files::new("wrong");
    let error = |server: Value| start(&mut app(&files, server)).unwrap_err();
    assert!(error(json!({ "tls_key": "" })).contains("tls_key"));
    assert!(error(json!({ "tls_cert": "" })).contains("tls_cert"));
    assert!(error(json!({ "tls_cert": "nada.pem" })).contains("nada.pem"));
    assert!(error(json!({ "tls_cert": files.key() })).contains("nenhum certificado"));
    assert!(error(json!({ "tls_key": files.cert() })).contains("chave em PEM"));
}
