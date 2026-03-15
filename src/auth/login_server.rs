use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow};
use chrono::{DateTime, Utc};
use tiny_http::{Response, Server, StatusCode};
use tokio::sync::{oneshot, watch};
use url::Url;

use super::auth_json::AuthDotJson;
use super::login_flow::{auth_with_timestamp, exchange_code_for_tokens};
use super::pkce::PkceCodes;

pub(crate) struct CallbackServerConfig {
    pub auth_base_url: String,
    pub client_id: String,
    pub callback_port: u16,
    pub expected_state: String,
    pub pkce: PkceCodes,
    pub clock: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
}

pub(crate) struct StartedLoginServer {
    pub callback_port: u16,
    pub cancel_handle: LoginCancelHandle,
    pub result_rx: oneshot::Receiver<Result<AuthDotJson>>,
}

#[derive(Clone)]
pub struct LoginCancelHandle {
    cancel_tx: watch::Sender<bool>,
    server: Arc<Server>,
}

impl LoginCancelHandle {
    pub fn cancel(&self) {
        let _ = self.cancel_tx.send(true);
        self.server.unblock();
    }
}

pub(crate) fn spawn_callback_server(config: CallbackServerConfig) -> Result<StartedLoginServer> {
    let server = Arc::new(bind_server(config.callback_port)?);
    let callback_port = server
        .server_addr()
        .to_ip()
        .ok_or_else(|| anyhow!("unable to determine callback port"))?
        .port();
    let (cancel_tx, cancel_rx) = watch::channel(false);
    let cancel_handle = LoginCancelHandle {
        cancel_tx,
        server: server.clone(),
    };
    let (result_tx, result_rx) = oneshot::channel();

    tokio::spawn(run_callback_server(
        server,
        cancel_rx,
        config,
        callback_port,
        result_tx,
    ));

    Ok(StartedLoginServer {
        callback_port,
        cancel_handle,
        result_rx,
    })
}

async fn run_callback_server(
    server: Arc<Server>,
    cancel_rx: watch::Receiver<bool>,
    config: CallbackServerConfig,
    callback_port: u16,
    result_tx: oneshot::Sender<Result<AuthDotJson>>,
) {
    let redirect_uri = format!("http://localhost:{callback_port}/auth/callback");
    let mut result_tx = Some(result_tx);

    loop {
        if *cancel_rx.borrow() {
            let _ = send_result(&mut result_tx, Err(anyhow!("login cancelled")));
            break;
        }

        let next_request = match tokio::task::spawn_blocking({
            let server = server.clone();
            move || server.recv_timeout(Duration::from_millis(100))
        })
        .await
        {
            Ok(Ok(request)) => request,
            Ok(Err(error)) => {
                let _ = send_result(
                    &mut result_tx,
                    Err(anyhow!("login server failed to receive callback: {error}")),
                );
                break;
            }
            Err(error) => {
                let _ = send_result(
                    &mut result_tx,
                    Err(anyhow!("login server task failed: {error}")),
                );
                break;
            }
        };

        let Some(request) = next_request else {
            continue;
        };

        let outcome = handle_request(request, &config, &redirect_uri, cancel_rx.clone()).await;
        if let Some(result) = outcome {
            let _ = send_result(&mut result_tx, result);
            break;
        }
    }

    server.unblock();
}

async fn handle_request(
    request: tiny_http::Request,
    config: &CallbackServerConfig,
    redirect_uri: &str,
    mut cancel_rx: watch::Receiver<bool>,
) -> Option<Result<AuthDotJson>> {
    let url = match Url::parse(&format!("http://localhost{}", request.url())) {
        Ok(url) => url,
        Err(error) => {
            respond(request, Response::from_string(format!("Bad Request: {error}")).with_status_code(400)).await;
            return None;
        }
    };

    if url.path() != "/auth/callback" {
        respond(
            request,
            Response::from_string("Not Found").with_status_code(StatusCode(404)),
        )
        .await;
        return None;
    }

    let query: std::collections::HashMap<String, String> = url.query_pairs().into_owned().collect();
    if query.get("state").map(String::as_str) != Some(config.expected_state.as_str()) {
        respond(
            request,
            Response::from_string("State mismatch").with_status_code(StatusCode(400)),
        )
        .await;
        return None;
    }

    if let Some(error_code) = query.get("error").filter(|error| !error.is_empty()) {
        let error = match query
            .get("error_description")
            .filter(|description| !description.is_empty())
        {
            Some(description) => anyhow!("{error_code}: {description}"),
            None => anyhow!(error_code.clone()),
        };
        respond(
            request,
            Response::from_string(error.to_string()).with_status_code(StatusCode(400)),
        )
        .await;
        return Some(Err(error));
    }

    let code = match query.get("code").filter(|code| !code.is_empty()) {
        Some(code) => code.clone(),
        None => {
            let error = anyhow!("missing authorization code");
            respond(
                request,
                Response::from_string(error.to_string()).with_status_code(StatusCode(400)),
            )
            .await;
            return Some(Err(error));
        }
    };

    let result = tokio::select! {
        result = exchange_code_for_tokens(
        &config.auth_base_url,
        &config.client_id,
        redirect_uri,
        &config.pkce,
        &code,
    ) => result,
        changed = cancel_rx.changed() => match changed {
            Ok(()) if *cancel_rx.borrow() => Err(anyhow!("login cancelled")),
            Ok(()) => Err(anyhow!("login cancelled")),
            Err(_) => Err(anyhow!("login cancelled")),
        }
    };

    match result {
        Ok(auth) => {
            let auth = auth_with_timestamp(auth, (config.clock)());
            respond(request, Response::from_string("Login complete")).await;
            Some(Ok(auth))
        }
        Err(error) => {
            respond(
                request,
                Response::from_string(error.to_string()).with_status_code(StatusCode(400)),
            )
            .await;
            Some(Err(error))
        }
    }
}

async fn respond(request: tiny_http::Request, response: Response<std::io::Cursor<Vec<u8>>>) {
    let _ = tokio::task::spawn_blocking(move || request.respond(response)).await;
}

fn send_result(
    result_tx: &mut Option<oneshot::Sender<Result<AuthDotJson>>>,
    result: Result<AuthDotJson>,
) -> std::result::Result<(), Result<AuthDotJson>> {
    if let Some(sender) = result_tx.take() {
        sender.send(result)
    } else {
        Ok(())
    }
}

/// Bind the callback server with retry logic matching the official codex CLI.
///
/// If the port is already in use (e.g. a previous login server is still running),
/// we send a `/cancel` request to the old server and retry up to 10 times.
fn bind_server(port: u16) -> Result<Server> {
    let bind_address = format!("127.0.0.1:{port}");
    let mut cancel_attempted = false;
    let mut attempts = 0u32;
    const MAX_ATTEMPTS: u32 = 10;
    const RETRY_DELAY: Duration = Duration::from_millis(200);

    loop {
        match Server::http(&bind_address) {
            Ok(server) => return Ok(server),
            Err(err) => {
                attempts += 1;
                let is_addr_in_use = err
                    .downcast_ref::<std::io::Error>()
                    .map(|io_err| io_err.kind() == std::io::ErrorKind::AddrInUse)
                    .unwrap_or(false);

                if is_addr_in_use {
                    if !cancel_attempted {
                        cancel_attempted = true;
                        let _ = send_cancel_request(port);
                    }
                    std::thread::sleep(RETRY_DELAY);
                    if attempts >= MAX_ATTEMPTS {
                        return Err(anyhow!("port {bind_address} is already in use"));
                    }
                    continue;
                }

                return Err(anyhow!("failed to start callback server: {err}"));
            }
        }
    }
}

/// Send a `/cancel` HTTP request to a previous login server on the same port.
fn send_cancel_request(port: u16) -> std::io::Result<()> {
    let addr: SocketAddr = format!("127.0.0.1:{port}")
        .parse()
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidInput, err))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"GET /cancel HTTP/1.1\r\n")?;
    stream.write_all(format!("Host: 127.0.0.1:{port}\r\n").as_bytes())?;
    stream.write_all(b"Connection: close\r\n\r\n")?;
    let mut buf = [0u8; 64];
    let _ = stream.read(&mut buf);
    Ok(())
}
