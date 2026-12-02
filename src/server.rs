use axum::Json;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, Query, State, WebSocketUpgrade};
use axum::http::{HeaderValue, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;
use tracing::debug;

use crate::model::{HealthStatus, filter_courts};
use crate::poller::AppState;

const COURT_OVERLAY_HTML: &str = include_str!("../assets/court.html");

/// Query parameters for `/data` and `/ws`.
#[derive(Debug, Deserialize, Default)]
pub struct CourtQuery {
    #[serde(default)]
    pub court: Option<String>,
}

/// `GET /data?court=<id|all>` — returns flat JSON array for vMix Data Sources.
pub async fn get_data(State(state): State<AppState>, Query(query): Query<CourtQuery>) -> Response {
    let filter = query.court.as_deref().unwrap_or("all");
    let snapshot = state.courts_rx.borrow().clone();
    let payload = filter_courts(&snapshot, filter);

    let mut resp = Json(payload).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `GET /court/{court_id}` — serves the BWF-style transparent HTML overlay.
pub async fn get_court_page(Path(_court_id): Path<String>) -> Html<&'static str> {
    Html(COURT_OVERLAY_HTML)
}

/// `GET /health` — returns scoreboard connection and court summary.
pub async fn get_health(State(state): State<AppState>) -> Json<HealthStatus> {
    Json(state.health_rx.borrow().clone())
}

/// `GET /ws?court=<id|all>` — upgrades to passive WebSocket broadcast listener.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Query(query): Query<CourtQuery>,
) -> impl IntoResponse {
    let filter = query.court.unwrap_or_else(|| "all".to_owned());
    ws.on_upgrade(move |socket| handle_ws_client(socket, state, filter))
}

async fn handle_ws_client(mut socket: WebSocket, state: AppState, court_filter: String) {
    let initial = {
        let current = state.courts_rx.borrow();
        filter_courts(&current, &court_filter)
    };

    let mut last_sent = match serde_json::to_string(&initial) {
        Ok(json) => {
            if socket
                .send(Message::Text(json.clone().into()))
                .await
                .is_err()
            {
                return;
            }
            json
        }
        Err(_) => return,
    };

    let mut rx = state.courts_tx.subscribe();

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(courts) => {
                        let filtered = filter_courts(&courts, &court_filter);
                        if let Ok(json) = serde_json::to_string(&filtered)
                            && json != last_sent
                        {
                            if socket.send(Message::Text(json.clone().into())).await.is_err() {
                                break;
                            }
                            last_sent = json;
                        }
                    }
                    Err(RecvError::Lagged(skipped)) => {
                        debug!(skipped, "WebSocket client lagged; resyncing from latest snapshot");
                        let latest = {
                            let current = state.courts_rx.borrow();
                            filter_courts(&current, &court_filter)
                        };
                        if let Ok(json) = serde_json::to_string(&latest)
                            && json != last_sent
                        {
                            if socket.send(Message::Text(json.clone().into())).await.is_err() {
                                break;
                            }
                            last_sent = json;
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}
