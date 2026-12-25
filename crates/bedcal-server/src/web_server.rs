//! Loopback-only Axum HTTP + WebSocket host with DNS-rebinding protection and session auth.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HOST, ORIGIN, REFERRER_POLICY,
    X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use thiserror::Error;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use bedcal_core::bambu::discovery::DiscoveredPrinter;
use bedcal_core::config::{DEFAULT_MQTT_PORT, PrinterSaveRequest, PrinterView};
use bedcal_core::session::{CalibratorEngine, EngineError};
use bedcal_core::types::StartRunRequest;

const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_WS_CLIENTS: usize = 8;
const WS_AUTH_TIMEOUT: Duration = Duration::from_secs(3);
const HEADER_BOOTSTRAP: &str = "x-slime-cal-bootstrap";
const HEADER_TOKEN: &str = "x-slime-cal-token";

#[cfg(feature = "embed-web")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../../web-dist"]
struct EmbeddedWebAssets;

#[derive(Debug, Error)]
pub enum WebServerError {
    #[error("failed to bind loopback listener on 127.0.0.1:{port}: {source}")]
    Bind {
        port: u16,
        #[source]
        source: std::io::Error,
    },
    #[error("web server stopped with error: {0}")]
    Serve(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct WebServerConfig {
    pub port: u16,
    pub web_dir: Option<PathBuf>,
}

impl Default for WebServerConfig {
    fn default() -> Self {
        Self {
            port: 8765,
            web_dir: None,
        }
    }
}

#[derive(Debug, Clone)]
struct ServerState {
    engine: Arc<CalibratorEngine>,
    bound_port: u16,
    token: String,
    web_dir: Option<PathBuf>,
    ws_slots: Arc<Semaphore>,
}

impl ServerState {
    fn expected_host(&self) -> String {
        format!("127.0.0.1:{}", self.bound_port)
    }

    fn expected_origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.bound_port)
    }

    fn token_matches(&self, candidate: &str) -> bool {
        let a = self.token.as_bytes();
        let b = candidate.as_bytes();
        a.len() == b.len() && bool::from(a.ct_eq(b))
    }

    fn csp_header(&self) -> HeaderValue {
        let value = format!(
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' blob: data:; connect-src 'self' ws://127.0.0.1:{}; object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
            self.bound_port
        );
        HeaderValue::from_str(&value).expect("valid ASCII CSP header")
    }
}

/// Handle to a running loopback server bound on a concrete port.
#[derive(Debug)]
pub struct BoundWebServer {
    pub addr: SocketAddr,
    listener: TcpListener,
    router: Router,
    engine: Arc<CalibratorEngine>,
}

impl BoundWebServer {
    #[must_use]
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    /// Runs the Axum server until `shutdown` triggers, then cleanly shuts down the engine.
    pub async fn serve_until(self, shutdown: CancellationToken) -> Result<(), WebServerError> {
        let engine = Arc::clone(&self.engine);
        let res = axum::serve(self.listener, self.router)
            .with_graceful_shutdown(async move {
                shutdown.cancelled().await;
            })
            .await
            .map_err(WebServerError::Serve);
        engine.shutdown(Duration::from_secs(12)).await;
        res
    }
}

/// Binds a loopback-only HTTP + WebSocket server on `127.0.0.1:<config.port>`.
pub async fn bind_loopback_server(
    engine: Arc<CalibratorEngine>,
    config: WebServerConfig,
) -> Result<BoundWebServer, WebServerError> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, config.port));
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|source| WebServerError::Bind {
            port: config.port,
            source,
        })?;
    let actual_addr = listener.local_addr().map_err(WebServerError::Serve)?;
    let web_dir = resolve_web_dir(config.web_dir);
    let state = Arc::new(ServerState {
        engine: Arc::clone(&engine),
        bound_port: actual_addr.port(),
        token: generate_session_token(),
        web_dir,
        ws_slots: Arc::new(Semaphore::new(MAX_WS_CLIENTS)),
    });
    let router = build_router(state);
    Ok(BoundWebServer {
        addr: actual_addr,
        listener,
        router,
        engine,
    })
}

fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn resolve_web_root_in(dir: &Path) -> Option<PathBuf> {
    if dir.join("index.html").is_file() {
        return Some(dir.to_path_buf());
    }
    let packaged = dir.join("SlimeNRF Bed Calibrator");
    if packaged.join("index.html").is_file() {
        return Some(packaged);
    }
    None
}

fn resolve_web_dir(explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return resolve_web_root_in(&dir).or(Some(dir));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
        && let Some(found) = resolve_web_root_in(&parent.join("web-dist"))
    {
        return Some(found);
    }
    resolve_web_root_in(Path::new("web-dist"))
}

fn build_router(state: Arc<ServerState>) -> Router {
    let api_protected = Router::new()
        .route("/bootstrap", get(api_bootstrap))
        .route("/state", get(api_state))
        .route("/devices", get(api_devices))
        .route("/printers", get(api_list_printers).post(api_save_printer))
        .route("/printers/{selector}", delete(api_delete_printer))
        .route("/printers/discover", post(api_discover_printers))
        .route("/run/start", post(api_start_run))
        .route("/run/stop", post(api_stop_run))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            require_session_token,
        ));

    Router::new()
        .route("/api/session", post(api_create_session))
        .route("/api/ws", get(api_ws))
        .nest("/api", api_protected)
        .route("/", get(serve_index))
        .route("/{*path}", get(serve_asset))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            host_and_security_headers,
        ))
        .with_state(state)
}

async fn host_and_security_headers(
    State(state): State<Arc<ServerState>>,
    req: Request,
    next: Next,
) -> Response {
    let expected_host = state.expected_host();
    let host_ok = req
        .headers()
        .get(HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| h.eq_ignore_ascii_case(&expected_host));
    if !host_ok {
        return json_error(StatusCode::FORBIDDEN, "forbidden host header");
    }

    let is_api = req.uri().path().starts_with("/api/");
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(CONTENT_SECURITY_POLICY, state.csp_header());
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    if is_api {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

async fn require_session_token(
    State(state): State<Arc<ServerState>>,
    req: Request,
    next: Next,
) -> Response {
    if matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    ) && !validate_same_origin(req.headers(), &state.expected_origin())
    {
        return json_error(StatusCode::FORBIDDEN, "cross-origin request blocked");
    }

    let token_ok = req
        .headers()
        .get(HEADER_TOKEN)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|tok| state.token_matches(tok));
    if !token_ok {
        return json_error(StatusCode::FORBIDDEN, "missing or invalid session token");
    }

    next.run(req).await
}

fn validate_same_origin(headers: &HeaderMap, expected_origin: &str) -> bool {
    if let Some(origin) = headers.get(ORIGIN) {
        let Some(origin_str) = origin.to_str().ok() else {
            return false;
        };
        if origin_str != expected_origin {
            return false;
        }
    }
    if let Some(site) = headers.get("sec-fetch-site") {
        let Some(site_str) = site.to_str().ok() else {
            return false;
        };
        if site_str != "same-origin" && site_str != "none" {
            return false;
        }
    }
    true
}

#[derive(Serialize)]
struct SessionTokenResponse {
    token: String,
}

async fn api_create_session(State(state): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    let bootstrap_ok = headers
        .get(HEADER_BOOTSTRAP)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == "1");
    if !bootstrap_ok {
        return json_error(StatusCode::FORBIDDEN, "missing bootstrap header");
    }
    if !validate_same_origin(&headers, &state.expected_origin()) {
        return json_error(StatusCode::FORBIDDEN, "cross-origin bootstrap blocked");
    }
    (
        StatusCode::OK,
        Json(SessionTokenResponse {
            token: state.token.clone(),
        }),
    )
        .into_response()
}

async fn api_bootstrap(State(state): State<Arc<ServerState>>) -> Response {
    match state.engine.bootstrap() {
        Ok(data) => Json(data).into_response(),
        Err(err) => json_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn api_state(State(state): State<Arc<ServerState>>) -> Response {
    Json(state.engine.snapshot()).into_response()
}

async fn api_devices(State(state): State<Arc<ServerState>>) -> Response {
    let engine = Arc::clone(&state.engine);
    match tokio::task::spawn_blocking(move || engine.scan_local_devices()).await {
        Ok(devices) => Json(devices).into_response(),
        Err(err) => json_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

#[derive(Serialize)]
struct PrintersResponse {
    printers: Vec<PrinterView>,
}

async fn api_list_printers(State(state): State<Arc<ServerState>>) -> Response {
    match state.engine.list_printers() {
        Ok(printers) => Json(PrintersResponse { printers }).into_response(),
        Err(err) => json_error(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

async fn api_save_printer(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<PrinterSaveRequest>,
) -> Response {
    match state.engine.save_printer(&req) {
        Ok(printers) => Json(PrintersResponse { printers }).into_response(),
        Err(err) => json_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn api_delete_printer(
    State(state): State<Arc<ServerState>>,
    AxumPath(selector): AxumPath<String>,
) -> Response {
    match state.engine.delete_printer(&selector) {
        Ok(printers) => Json(PrintersResponse { printers }).into_response(),
        Err(err) => json_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

#[derive(Deserialize, Default)]
struct DiscoverRequest {
    #[serde(default)]
    port: Option<u16>,
}

#[derive(Serialize)]
struct DiscoverResponse {
    printers: Vec<DiscoveredPrinter>,
}

async fn api_discover_printers(
    State(state): State<Arc<ServerState>>,
    payload: Option<Json<DiscoverRequest>>,
) -> Response {
    let port = payload
        .and_then(|Json(req)| req.port)
        .filter(|&p| p > 0)
        .unwrap_or(DEFAULT_MQTT_PORT);
    let printers = state.engine.discover_lan_printers(port).await;
    Json(DiscoverResponse { printers }).into_response()
}

async fn api_start_run(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<StartRunRequest>,
) -> Response {
    match state.engine.start(req) {
        Ok(snap) => (StatusCode::ACCEPTED, Json(snap)).into_response(),
        Err(EngineError::Busy) => json_error(StatusCode::CONFLICT, EngineError::Busy.to_string()),
        Err(err) => json_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

async fn api_stop_run(State(state): State<Arc<ServerState>>) -> Response {
    match state.engine.stop() {
        Ok(snap) => (StatusCode::ACCEPTED, Json(snap)).into_response(),
        Err(EngineError::NotActive) => {
            json_error(StatusCode::CONFLICT, EngineError::NotActive.to_string())
        }
        Err(err) => json_error(StatusCode::BAD_REQUEST, err.to_string()),
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WsClientMessage {
    Auth { token: String },
    Ping,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WsServerMessage<'a> {
    Snapshot {
        snapshot: &'a bedcal_core::types::RunSnapshot,
    },
    Pong,
}

async fn api_ws(
    State(state): State<Arc<ServerState>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let expected_origin = state.expected_origin();
    let origin_ok = headers
        .get(ORIGIN)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|o| o == expected_origin);
    if !origin_ok {
        return json_error(StatusCode::FORBIDDEN, "invalid websocket origin");
    }

    let Ok(permit) = Arc::clone(&state.ws_slots).try_acquire_owned() else {
        return json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "maximum websocket client count reached",
        );
    };

    ws.max_message_size(MAX_BODY_BYTES)
        .max_frame_size(MAX_BODY_BYTES)
        .on_upgrade(move |socket| handle_ws(socket, state, permit))
}

async fn handle_ws(
    mut socket: WebSocket,
    state: Arc<ServerState>,
    _permit: tokio::sync::OwnedSemaphorePermit,
) {
    let auth_frame = tokio::time::timeout(WS_AUTH_TIMEOUT, socket.recv()).await;
    let authenticated = match auth_frame {
        Ok(Some(Ok(Message::Text(text)))) => match serde_json::from_str::<WsClientMessage>(&text) {
            Ok(WsClientMessage::Auth { token }) => state.token_matches(&token),
            _ => false,
        },
        _ => false,
    };

    if !authenticated {
        let _ = socket
            .send(Message::Close(Some(CloseFrame {
                code: 1008,
                reason: "unauthorized".into(),
            })))
            .await;
        return;
    }

    let mut rx = state.engine.subscribe();
    let initial = rx.borrow_and_update().clone();
    if send_ws_snapshot(&mut socket, &initial).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            changed = rx.changed() => {
                if changed.is_err() {
                    break;
                }
                let snap = rx.borrow_and_update().clone();
                if send_ws_snapshot(&mut socket, &snap).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(WsClientMessage::Ping) = serde_json::from_str::<WsClientMessage>(&text) {
                            let Ok(payload) = serde_json::to_string(&WsServerMessage::Pong) else {
                                break;
                            };
                            if socket.send(Message::Text(payload.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        if socket.send(Message::Pong(data)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn send_ws_snapshot(
    socket: &mut WebSocket,
    snapshot: &bedcal_core::types::RunSnapshot,
) -> Result<(), axum::Error> {
    let payload = serde_json::to_string(&WsServerMessage::Snapshot { snapshot })
        .unwrap_or_else(|_| "{}".to_owned());
    socket.send(Message::Text(payload.into())).await
}

async fn serve_index(State(state): State<Arc<ServerState>>) -> Response {
    serve_relative_asset(&state, "index.html").await
}

async fn serve_asset(
    State(state): State<Arc<ServerState>>,
    AxumPath(path): AxumPath<String>,
) -> Response {
    serve_relative_asset(&state, &path).await
}

async fn serve_relative_asset(state: &ServerState, raw_path: &str) -> Response {
    let Some(rel) = sanitize_asset_path(raw_path) else {
        return (StatusCode::BAD_REQUEST, "invalid asset path").into_response();
    };

    if rel == Path::new("favicon.ico") {
        return StatusCode::NO_CONTENT.into_response();
    }

    if let Some(dir) = &state.web_dir {
        let full = dir.join(&rel);
        if let Ok(bytes) = tokio::fs::read(&full).await {
            return asset_response_with_params(state, &rel, bytes);
        }
    }

    #[cfg(feature = "embed-web")]
    {
        let key = rel.to_string_lossy().replace('\\', "/");
        if let Some(file) = EmbeddedWebAssets::get(&key)
            .or_else(|| EmbeddedWebAssets::get(&format!("SlimeNRF Bed Calibrator/{key}")))
        {
            return asset_response_with_params(state, &rel, file.data.into_owned());
        }
    }

    if rel == Path::new("index.html") {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Web assets not found. Run `nsh package --target web -o web-dist` or pass --web-dir.",
        )
            .into_response();
    }

    (StatusCode::NOT_FOUND, "not found").into_response()
}

fn asset_response_with_params(state: &ServerState, path: &Path, body: Vec<u8>) -> Response {
    if path == Path::new("index.html")
        && let Ok(html) = String::from_utf8(body.clone())
    {
        let params_tag = format!(
            "<script type=\"application/json\" id=\"nsh-params\">{{\"apiOrigin\":\"{}\"}}</script>",
            state.expected_origin()
        );
        let injected = if let Some(idx) = html.find("</head>") {
            format!("{}{params_tag}{}", &html[..idx], &html[idx..])
        } else {
            format!("{params_tag}{html}")
        };
        return asset_response(path, injected.into_bytes());
    }
    asset_response(path, body)
}

fn sanitize_asset_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim_start_matches('/');
    let rel_str = if trimmed.is_empty() {
        "index.html"
    } else {
        trimmed
    };
    if rel_str.contains('\0') || rel_str.contains('\\') {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in Path::new(rel_str).components() {
        match component {
            Component::Normal(seg) => clean.push(seg),
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    Some(clean)
}

fn asset_response(path: &Path, body: Vec<u8>) -> Response {
    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("wasm") => "application/wasm",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("webmanifest") => "application/manifest+json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => mime_guess::from_path(path)
            .first_raw()
            .unwrap_or("application/octet-stream"),
    };
    let mut res = (StatusCode::OK, body).into_response();
    if let Ok(val) = HeaderValue::from_str(mime) {
        res.headers_mut().insert(CONTENT_TYPE, val);
    }
    res
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ErrorBody { error: msg.into() })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedcal_core::types::{CalibrationProfile, RunAction};
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message as TungMessage;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    async fn spawn_test_server() -> (SocketAddr, CancellationToken, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg_path = dir.path().join("slime-bed-cal.toml");
        let web_dir = dir.path().join("web");
        std::fs::create_dir_all(&web_dir).expect("mkdir");
        std::fs::write(web_dir.join("index.html"), "<!doctype html><html>ok</html>")
            .expect("write html");
        std::fs::write(web_dir.join("runtime.wasm"), [0x00, 0x61, 0x73, 0x6d]).expect("write wasm");

        let engine = CalibratorEngine::new(cfg_path);
        let server = bind_loopback_server(
            engine,
            WebServerConfig {
                port: 0,
                web_dir: Some(web_dir),
            },
        )
        .await
        .expect("bind");
        let addr = server.addr;
        let cancel = CancellationToken::new();
        let cancel_bg = cancel.clone();
        tokio::spawn(async move {
            let _ = server.serve_until(cancel_bg).await;
        });
        (addr, cancel, dir)
    }

    #[tokio::test]
    async fn rejects_dns_rebinding_host_and_requires_token_on_reads_and_writes() {
        let (addr, cancel, _dir) = spawn_test_server().await;
        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{}", addr.port());

        let spoofed = client
            .get(format!("{base}/"))
            .header(HOST, "evil.example.com")
            .send()
            .await
            .expect("request");
        assert_eq!(spoofed.status(), StatusCode::FORBIDDEN);

        let unauth_read = client
            .get(format!("{base}/api/bootstrap"))
            .send()
            .await
            .expect("request");
        assert_eq!(unauth_read.status(), StatusCode::FORBIDDEN);

        let bad_boot = client
            .post(format!("{base}/api/session"))
            .send()
            .await
            .expect("request");
        assert_eq!(bad_boot.status(), StatusCode::FORBIDDEN);

        let xorigin_boot = client
            .post(format!("{base}/api/session"))
            .header(HEADER_BOOTSTRAP, "1")
            .header(ORIGIN, "https://attacker.example")
            .send()
            .await
            .expect("request");
        assert_eq!(xorigin_boot.status(), StatusCode::FORBIDDEN);

        let boot = client
            .post(format!("{base}/api/session"))
            .header(HEADER_BOOTSTRAP, "1")
            .header(ORIGIN, &base)
            .send()
            .await
            .expect("request");
        assert_eq!(boot.status(), StatusCode::OK);
        assert!(boot.headers().get("access-control-allow-origin").is_none());
        let body: serde_json::Value = boot.json().await.expect("json");
        let token = body["token"].as_str().expect("token").to_owned();
        assert_eq!(token.len(), 64);

        let ok_read = client
            .get(format!("{base}/api/bootstrap"))
            .header(HEADER_TOKEN, &token)
            .send()
            .await
            .expect("request");
        assert_eq!(ok_read.status(), StatusCode::OK);

        let wasm = client
            .get(format!("{base}/runtime.wasm"))
            .send()
            .await
            .expect("request");
        assert_eq!(wasm.status(), StatusCode::OK);
        assert_eq!(
            wasm.headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/wasm")
        );

        cancel.cancel();
    }

    #[tokio::test]
    async fn printer_save_never_exposes_access_code_and_ws_requires_first_frame_auth() {
        let (addr, cancel, _dir) = spawn_test_server().await;
        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{}", addr.port());

        let token = client
            .post(format!("{base}/api/session"))
            .header(HEADER_BOOTSTRAP, "1")
            .header(ORIGIN, &base)
            .send()
            .await
            .expect("boot")
            .json::<serde_json::Value>()
            .await
            .expect("json")["token"]
            .as_str()
            .expect("token")
            .to_owned();

        let save_res = client
            .post(format!("{base}/api/printers"))
            .header(HEADER_TOKEN, &token)
            .header(ORIGIN, &base)
            .json(&PrinterSaveRequest {
                existing_selector: None,
                id: Some("p1".to_owned()),
                name: Some("Lab A1".to_owned()),
                host: Some("192.168.1.50".to_owned()),
                serial: Some("0309AA000009999".to_owned()),
                access_code: Some("TOP_SECRET_CODE_888".to_owned()),
                port: 8883,
                verify_tls: false,
                tls_fingerprint: None,
            })
            .send()
            .await
            .expect("save");
        assert_eq!(save_res.status(), StatusCode::OK);
        let save_text = save_res.text().await.expect("text");
        assert!(!save_text.contains("TOP_SECRET_CODE_888"));
        assert!(!save_text.contains("0309AA000009999"));
        assert!(save_text.contains("0309...9999"));

        let mut bad_ws_req = format!("ws://127.0.0.1:{}/api/ws", addr.port())
            .into_client_request()
            .expect("req");
        bad_ws_req
            .headers_mut()
            .insert(ORIGIN, HeaderValue::from_static("https://evil.example"));
        assert!(tokio_tungstenite::connect_async(bad_ws_req).await.is_err());

        let mut ws_req = format!("ws://127.0.0.1:{}/api/ws", addr.port())
            .into_client_request()
            .expect("req");
        ws_req
            .headers_mut()
            .insert(ORIGIN, HeaderValue::from_str(&base).expect("hdr"));
        let (mut ws, _) = tokio_tungstenite::connect_async(ws_req)
            .await
            .expect("ws connect");
        ws.send(TungMessage::Text(
            serde_json::json!({ "type": "auth", "token": token })
                .to_string()
                .into(),
        ))
        .await
        .expect("send auth");
        let first = ws.next().await.expect("msg").expect("ok");
        let TungMessage::Text(text) = first else {
            panic!("expected snapshot text frame");
        };
        assert!(text.contains("\"type\":\"snapshot\""));

        let start_res = client
            .post(format!("{base}/api/run/start"))
            .header(HEADER_TOKEN, &token)
            .header(ORIGIN, &base)
            .json(&StartRunRequest {
                action: RunAction::Calibrate,
                printer_selector: None,
                dry_run: true,
                read_seconds: 5.0,
                set_bed_temp_c: None,
                profile: CalibrationProfile::default(),
            })
            .send()
            .await
            .expect("start");
        assert_eq!(start_res.status(), StatusCode::ACCEPTED);

        let update = tokio::time::timeout(Duration::from_secs(3), ws.next())
            .await
            .expect("ws update timeout")
            .expect("msg")
            .expect("ok");
        let TungMessage::Text(update_text) = update else {
            panic!("expected running update text frame");
        };
        assert!(update_text.contains("\"status\":\"running\""));

        let stop_res = client
            .post(format!("{base}/api/run/stop"))
            .header(HEADER_TOKEN, &token)
            .header(ORIGIN, &base)
            .send()
            .await
            .expect("stop");
        assert_eq!(stop_res.status(), StatusCode::ACCEPTED);

        cancel.cancel();
    }
}
