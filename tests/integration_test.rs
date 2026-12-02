use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_tungstenite::connect_async;
use tower::ServiceExt;

use vmix_tournament_software_bridge::build_router;
use vmix_tournament_software_bridge::config::ScoreboardConfig;
use vmix_tournament_software_bridge::poller::{create_state_channels, run_poller};

fn sample_scoreboard_xml(t1_score: u16) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <VISUALXML VERSION="1">
          <REPLY Result="OK" Code="TEST-CODE" />
          <COURT ID="1" MATCHID="101" MATCHNR="1">
            <MATCHSTATE>1</MATCHSTATE>
            <TOURNAMENTNAME><![CDATA[Jakarta Open]]></TOURNAMENTNAME>
            <NAME><![CDATA[Court 1]]></NAME>
            <EVENT DOUBLE="0"><![CDATA[Men's Singles]]></EVENT>
            <ROUND>Final</ROUND>
            <SERVICE>1</SERVICE>
            <WINNER>0</WINNER>
            <TEAM1>
              <COUNTRY>INA</COUNTRY>
              <NAME><![CDATA[Anthony Ginting]]></NAME>
            </TEAM1>
            <TEAM2>
              <COUNTRY>DEN</COUNTRY>
              <NAME><![CDATA[Viktor Axelsen]]></NAME>
            </TEAM2>
            <SETS>
              <SET ID="1"><GAMES><GAME ID="1"><SCORES><SCORE T1="{t1_score}" T2="18" /></SCORES></GAME></GAMES></SET>
            </SETS>
          </COURT>
          <COURT ID="2" MATCHID="0" MATCHNR="0">
            <MATCHSTATE>0</MATCHSTATE>
            <NAME><![CDATA[Court 2]]></NAME>
          </COURT>
        </VISUALXML>"#
    )
}

async fn spawn_mock_scoreboard(score: Arc<AtomicU16>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock scoreboard");
    let port = listener.local_addr().expect("local addr").port();

    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let score = Arc::clone(&score);
            tokio::spawn(async move {
                let mut len_buf = [0_u8; 4];
                if socket.read_exact(&mut len_buf).await.is_err() {
                    return;
                }
                let req_len = u32::from_be_bytes(len_buf) as usize;
                let mut req_buf = vec![0_u8; req_len];
                if socket.read_exact(&mut req_buf).await.is_err() {
                    return;
                }
                let req_xml = String::from_utf8_lossy(&req_buf);

                let reply = if req_xml.contains("<Action>REGISTER</Action>") {
                    r#"<?xml version="1.0"?><VISUALXML><REPLY Result="OK" Code="TEST-CODE" /></VISUALXML>"#.to_owned()
                } else {
                    sample_scoreboard_xml(score.load(Ordering::Relaxed))
                };

                let bytes = reply.as_bytes();
                let header = u32::try_from(bytes.len())
                    .expect("len fits u32")
                    .to_be_bytes();
                let _ = socket.write_all(&header).await;
                let _ = socket.write_all(bytes).await;
                let _ = socket.flush().await;
            });
        }
    });

    port
}

async fn get_json(app: &axum::Router, uri: &str) -> Value {
    let resp = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn end_to_end_http_and_websocket_bridge() {
    let score = Arc::new(AtomicU16::new(19));
    let sb_port = spawn_mock_scoreboard(Arc::clone(&score)).await;

    let cfg = ScoreboardConfig {
        host: "127.0.0.1".to_owned(),
        port: sb_port,
        poll_interval_ms: 50,
        request_timeout_ms: 1000,
        ..Default::default()
    };

    let (state, handles) = create_state_channels(cfg.poll_interval_ms);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let poller_task = tokio::spawn(run_poller(cfg, handles, shutdown_rx));

    // Wait until poller populates initial courts
    let mut rx = state.courts_rx.clone();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while rx.borrow().is_empty() {
            rx.changed().await.expect("watch channel open");
        }
    })
    .await
    .expect("poller should populate courts");

    let app = build_router(state.clone());

    // 1. /data?court=all must return ALL courts (including idle Court 2)
    let all_json = get_json(&app, "/data?court=all").await;
    assert_eq!(all_json.as_array().unwrap().len(), 2);

    // 2. /data?court=1 returns [court1]
    let c1_json = get_json(&app, "/data?court=1").await;
    assert_eq!(c1_json.as_array().unwrap().len(), 1);
    assert_eq!(c1_json[0]["current_set_t1"], 19);

    // 3. /data?court=2 (idle) returns []
    let c2_json = get_json(&app, "/data?court=2").await;
    assert_eq!(c2_json.as_array().unwrap().len(), 0);

    // 4. /court/1 returns HTML overlay
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/court/1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("score-bug"));

    // 5. Real HTTP + WebSocket listener for /ws?court=1 broadcast test
    let http_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_port = http_listener.local_addr().unwrap().port();
    let server_task = tokio::spawn(async move {
        axum::serve(http_listener, app).await.unwrap();
    });

    let ws_url = format!("ws://127.0.0.1:{http_port}/ws?court=1");
    let (mut ws_stream, _) = connect_async(&ws_url).await.expect("connect ws");

    // Initial snapshot
    let first_msg = ws_stream
        .next()
        .await
        .unwrap()
        .unwrap()
        .into_text()
        .unwrap();
    let first_val: Value = serde_json::from_str(&first_msg).unwrap();
    assert_eq!(first_val[0]["current_set_t1"], 19);

    // Mutate mock scoreboard score -> expect WS broadcast
    score.store(20, Ordering::Relaxed);
    let second_msg = tokio::time::timeout(std::time::Duration::from_secs(3), ws_stream.next())
        .await
        .expect("ws update timeout")
        .unwrap()
        .unwrap()
        .into_text()
        .unwrap();
    let second_val: Value = serde_json::from_str(&second_msg).unwrap();
    assert_eq!(second_val[0]["current_set_t1"], 20);

    let _ = shutdown_tx.send(true);
    let _ = poller_task.await;
    server_task.abort();
}
