use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, sleep};
use tracing::{info, warn};

use crate::config::ScoreboardConfig;
use crate::model::{HealthStatus, VmixCourtRow};
use crate::xml_parser::{build_register_xml, build_update_scoreboard_xml, parse_visual_xml};

const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024; // 4 MiB safety cap

/// Shared reactive state produced by the poller and consumed by HTTP/WS handlers.
#[derive(Clone)]
pub struct AppState {
    pub courts_rx: watch::Receiver<Vec<VmixCourtRow>>,
    pub courts_tx: broadcast::Sender<Vec<VmixCourtRow>>,
    pub health_rx: watch::Receiver<HealthStatus>,
}

/// Internal writer handles owned by the background poller task.
pub struct PollerHandles {
    courts_watch: watch::Sender<Vec<VmixCourtRow>>,
    courts_broadcast: broadcast::Sender<Vec<VmixCourtRow>>,
    health_watch: watch::Sender<HealthStatus>,
}

/// Creates linked `AppState` (readers) and `PollerHandles` (single writer).
pub fn create_state_channels(initial_poll_interval_ms: u64) -> (AppState, PollerHandles) {
    let (courts_watch, courts_rx) = watch::channel(Vec::new());
    let (courts_tx, _) = broadcast::channel(32);
    let (health_watch, health_rx) = watch::channel(HealthStatus {
        status: "starting".to_owned(),
        scoreboard_connected: false,
        consecutive_failures: 0,
        current_poll_interval_ms: initial_poll_interval_ms,
        court_count: 0,
        active_court_count: 0,
    });

    let state = AppState {
        courts_rx,
        courts_tx: courts_tx.clone(),
        health_rx,
    };
    let handles = PollerHandles {
        courts_watch,
        courts_broadcast: courts_tx,
        health_watch,
    };
    (state, handles)
}

#[derive(Debug, Error)]
pub enum PollError {
    #[error("connection or I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("request timed out after {0}ms")]
    Timeout(u64),
    #[error("invalid VISUALXML frame length: {0}")]
    InvalidFrameLength(i32),
    #[error("invalid UTF-8 payload: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),
    #[error("XML parse error: {0}")]
    Xml(#[from] crate::xml_parser::XmlParseError),
}

/// Sends a single 4-byte big-endian framed `VISUALXML` request and reads the framed reply.
pub async fn send_tcp_visual_xml(
    host: &str,
    port: u16,
    xml: &str,
    timeout_ms: u64,
) -> Result<String, PollError> {
    let timeout = Duration::from_millis(timeout_ms);
    let addr = format!("{host}:{port}");

    tokio::time::timeout(timeout, async {
        let mut stream = TcpStream::connect(&addr).await?;
        let payload = xml.as_bytes();
        let len_u32 = u32::try_from(payload.len()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "XML payload too large")
        })?;
        let header = len_u32.to_be_bytes();

        stream.write_all(&header).await?;
        stream.write_all(payload).await?;
        stream.flush().await?;

        let mut reply_len_buf = [0_u8; 4];
        stream.read_exact(&mut reply_len_buf).await?;
        let reply_len_i32 = i32::from_be_bytes(reply_len_buf);
        let reply_len = usize::try_from(reply_len_i32)
            .ok()
            .filter(|&n| n > 0 && n <= MAX_FRAME_BYTES)
            .ok_or(PollError::InvalidFrameLength(reply_len_i32))?;

        let mut body = vec![0_u8; reply_len];
        stream.read_exact(&mut body).await?;
        Ok(String::from_utf8(body)?)
    })
    .await
    .map_err(|_| PollError::Timeout(timeout_ms))?
}

/// Runs the periodic `VISUALXML` poller until `shutdown` resolves.
pub async fn run_poller(
    cfg: ScoreboardConfig,
    handles: PollerHandles,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut client_code = String::new();
    let mut registered = cfg.skip_register;
    let mut current_interval_ms = cfg.poll_interval_ms;
    let mut consecutive_failures: u32 = 0;
    let mut consecutive_successes: u32 = 0;
    let mut connection_disrupted = false;

    loop {
        let tick_start = Instant::now();

        match poll_once(&cfg, &mut registered, &mut client_code).await {
            Ok(courts) => {
                consecutive_failures = 0;
                consecutive_successes = consecutive_successes.saturating_add(1);

                if connection_disrupted {
                    connection_disrupted = false;
                    info!(
                        host = %cfg.host,
                        port = cfg.port,
                        "Scoreboard connection restored"
                    );
                }

                if consecutive_successes >= 5 && current_interval_ms != cfg.poll_interval_ms {
                    current_interval_ms = cfg.poll_interval_ms;
                }

                let active_count = courts.iter().filter(|c| c.is_active()).count();
                let total_count = courts.len();

                let changed = {
                    let current = handles.courts_watch.borrow();
                    *current != courts
                };

                if changed {
                    let _ = handles.courts_watch.send(courts.clone());
                    let _ = handles.courts_broadcast.send(courts);
                }

                let _ = handles.health_watch.send(HealthStatus {
                    status: "ok".to_owned(),
                    scoreboard_connected: true,
                    consecutive_failures,
                    current_poll_interval_ms: current_interval_ms,
                    court_count: total_count,
                    active_court_count: active_count,
                });
            }
            Err(err) => {
                consecutive_successes = 0;
                consecutive_failures = consecutive_failures.saturating_add(1);
                if !cfg.skip_register {
                    registered = false;
                }

                if consecutive_failures > 3 && !connection_disrupted {
                    connection_disrupted = true;
                    warn!(
                        host = %cfg.host,
                        port = cfg.port,
                        failures = consecutive_failures,
                        interval_ms = current_interval_ms,
                        error = %err,
                        "Scoreboard connection disrupted"
                    );
                }

                if consecutive_failures % 5 == 0 {
                    current_interval_ms = cfg
                        .max_poll_interval_ms
                        .min(current_interval_ms.saturating_add(cfg.backoff_step_ms));
                }

                let (total_count, active_count) = {
                    let current = handles.courts_watch.borrow();
                    (
                        current.len(),
                        current.iter().filter(|c| c.is_active()).count(),
                    )
                };

                let _ = handles.health_watch.send(HealthStatus {
                    status: "degraded".to_owned(),
                    scoreboard_connected: false,
                    consecutive_failures,
                    current_poll_interval_ms: current_interval_ms,
                    court_count: total_count,
                    active_court_count: active_count,
                });
            }
        }

        let elapsed = tick_start.elapsed();
        let wait = Duration::from_millis(current_interval_ms).saturating_sub(elapsed);

        tokio::select! {
            () = sleep(wait) => {}
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    info!("Poller shutting down");
                    break;
                }
            }
        }
    }
}

async fn poll_once(
    cfg: &ScoreboardConfig,
    registered: &mut bool,
    client_code: &mut String,
) -> Result<Vec<VmixCourtRow>, PollError> {
    if !*registered {
        let reg_xml = build_register_xml(&cfg.client_name, cfg.client_port);
        let reg_reply =
            send_tcp_visual_xml(&cfg.host, cfg.port, &reg_xml, cfg.request_timeout_ms).await?;
        let reg_parsed = parse_visual_xml(&reg_reply)?;
        *client_code = reg_parsed.code;
        *registered = true;
    }

    let req_xml = build_update_scoreboard_xml(client_code);
    let reply = send_tcp_visual_xml(&cfg.host, cfg.port, &req_xml, cfg.request_timeout_ms).await?;
    let parsed = parse_visual_xml(&reply)?;
    Ok(parsed.courts)
}
