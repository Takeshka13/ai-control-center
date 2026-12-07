use super::*;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

fn local() -> Network {
    Network {
        ip: Ipv4Addr::LOCALHOST,
        mask: Ipv4Addr::new(255, 0, 0, 0),
        name: "loopback".to_owned(),
        loopback: true,
    }
}

fn service() -> Connect {
    Connect::new(Some(Path::new(":memory:")), 2)
}

async fn request(addr: &str, headers: &str, body: &str) -> String {
    let mut socket = TcpStream::connect(addr).await.unwrap();
    socket
        .write_all(
            format!(
                "{headers}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    let mut response = String::new();
    tokio::time::timeout(Duration::from_secs(3), socket.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    response
}

fn code(response: &str, status: u16) {
    assert!(
        response.starts_with(&format!("HTTP/1.1 {status} ")),
        "Unexpected response status"
    );
}

fn headers(shared: &Shared, method: &str, path: &str) -> String {
    format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nx-acc-client: 1\r\nContent-Type: application/json", shared.host, shared.origin)
}

async fn approve_claim(service: &Connect, shared: &Shared) -> String {
    let invite = lock(&shared.access).invite(Instant::now()).unwrap();
    let post = headers(shared, "POST", "/api/pair");
    let body = json!({ "code": invite }).to_string();
    let response = request(&shared.host, &post, &body).await;
    code(&response, 200);
    code(&request(&shared.host, &post, &body).await, 401);
    let payload: Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
    let post = headers(shared, "POST", "/api/claim");
    let body = json!({ "claim": payload["claim"] }).to_string();
    code(&request(&shared.host, &post, &body).await, 202);
    let pending = service.status().pending.pop().unwrap();
    assert_eq!(payload["verification"], pending.verification);
    service.decide(&pending.id, true).unwrap();
    body
}

fn cookie(response: &str) -> &str {
    let cookie = response
        .lines()
        .find_map(|line| line.strip_prefix("set-cookie: "))
        .unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    cookie.split(';').next().unwrap()
}

async fn pair(service: &Connect, shared: &Shared) -> String {
    let body = approve_claim(service, shared).await;
    let post = headers(shared, "POST", "/api/claim");
    let response = request(&shared.host, &post, &body).await;
    code(&response, 204);
    code(&request(&shared.host, &post, &body).await, 401);
    cookie(&response).to_owned()
}

#[tokio::test]
async fn lifecycle_reports_occupied_port_and_releases_listener() {
    let service = service();
    assert_eq!(
        service.start(Ipv4Addr::LOCALHOST, 0, false).await,
        Err("consent")
    );
    let occupied = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = occupied.local_addr().unwrap().port();
    assert_eq!(service.start_on(local(), port).await, Err("port_busy"));
    drop(occupied);
    service.start_on(local(), port).await.unwrap();
    assert!(service.status().running);
    service.stop().await;
    assert!(!service.status().running);
    assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await.is_ok());
}

#[tokio::test]
async fn rejects_foreign_host_origin_and_unauthorized_or_oversized_requests() {
    let service = service();
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let get = headers(&shared, "GET", "/api/snapshot");
    code(&request(&shared.host, &get, "").await, 401);
    code(
        &request(
            &shared.host,
            &get.replace(&format!("Host: {}", shared.host), "Host: bad.invalid"),
            "",
        )
        .await,
        403,
    );
    code(
        &request(
            &shared.host,
            &get.replace(
                &format!("Origin: {}", shared.origin),
                "Origin: http://bad.invalid",
            ),
            "",
        )
        .await,
        403,
    );
    code(
        &request(
            &shared.host,
            &get.replace("x-acc-client: 1", "x-acc-client: 0"),
            "",
        )
        .await,
        403,
    );
    code(
        &request(
            &shared.host,
            &headers(&shared, "POST", "/api/pair"),
            &"x".repeat(1100),
        )
        .await,
        413,
    );
    service.stop().await;
}

async fn stream(shared: &Shared, cookie: &str) -> TcpStream {
    let mut stream = TcpStream::connect(&shared.host).await.unwrap();
    stream
        .write_all(
            format!(
                "{}\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n",
                headers(shared, "GET", "/api/events")
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    let mut buffer = vec![0; 8192];
    let mut read = String::new();
    tokio::time::timeout(Duration::from_secs(3), async {
        while !read.contains("event: sample") {
            let size = stream.read(&mut buffer).await.unwrap();
            assert_ne!(size, 0);
            read.push_str(&String::from_utf8_lossy(&buffer[..size]));
        }
    })
    .await
    .unwrap();
    code(&read, 200);
    stream
}

#[tokio::test]
async fn paired_client_reconnects_then_revoke_terminates_stream() {
    let service = service();
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let cookie = pair(&service, &shared).await;
    drop(stream(&shared, &cookie).await);
    tokio::time::timeout(Duration::from_secs(3), async {
        while service
            .status()
            .devices
            .iter()
            .any(|device| device.connected)
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let disconnected = service.status().devices;
    assert_eq!(disconnected.len(), 1);
    assert!(!disconnected[0].connected);
    assert_eq!(
        lock(&service.0.store)
            .as_ref()
            .unwrap()
            .devices()
            .unwrap()
            .len(),
        1
    );
    let mut second = stream(&shared, &cookie).await;
    let id = service.status().devices[0].id.clone();
    service.revoke(Some(id)).await.unwrap();
    assert!(service.status().devices.is_empty());
    assert!(lock(&service.0.store)
        .as_ref()
        .unwrap()
        .devices()
        .unwrap()
        .is_empty());
    let protected = format!(
        "{}\r\nCookie: {cookie}",
        headers(&shared, "GET", "/api/session")
    );
    code(&request(&shared.host, &protected, "").await, 401);
    let protected_stream = protected.replace("/api/session", "/api/events");
    code(&request(&shared.host, &protected_stream, "").await, 401);
    tokio::time::timeout(Duration::from_secs(3), second.read_to_end(&mut Vec::new()))
        .await
        .unwrap()
        .unwrap();
    service.stop().await;
    assert!(service.status().devices.is_empty());
}

#[tokio::test]
async fn revoke_all_clears_devices_and_serializes_with_approved_claim() {
    let service = service();
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let first = pair(&service, &shared).await;
    let second = pair(&service, &shared).await;
    let mut streaming = stream(&shared, &first).await;
    let pending = approve_claim(&service, &shared).await;
    let claim_headers = headers(&shared, "POST", "/api/claim");
    let (revocation, claim) = tokio::join!(
        service.revoke(None),
        request(&shared.host, &claim_headers, &pending)
    );
    revocation.unwrap();
    for token in [
        Some(first.as_str()),
        Some(second.as_str()),
        claim.starts_with("HTTP/1.1 204").then(|| cookie(&claim)),
    ]
    .into_iter()
    .flatten()
    {
        let protected = format!(
            "{}\r\nCookie: {token}",
            headers(&shared, "GET", "/api/session")
        );
        code(&request(&shared.host, &protected, "").await, 401);
    }
    tokio::time::timeout(
        Duration::from_secs(3),
        streaming.read_to_end(&mut Vec::new()),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(service.status().devices.is_empty());
    assert!(service.status().pending.is_empty());
    service.stop().await;
    assert!(service.status().devices.is_empty());
}

#[tokio::test]
async fn a_revoked_device_stays_deleted_across_restart_and_new_pairing() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("connect.sqlite3");
    let service = Connect::new(Some(&path), 2);
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let token = pair(&service, &shared).await;
    let device = service.status().devices.pop().unwrap();
    let id = device.id.clone();
    service.revoke(Some(id.clone())).await.unwrap();
    // Model an activity update from a shutdown that already copied the old record.
    lock(&service.0.store)
        .as_ref()
        .unwrap()
        .update(&device)
        .unwrap();
    service.stop().await;
    drop(shared);
    drop(service);
    let service = Connect::new(Some(&path), 2);
    assert!(service.status().devices.is_empty());
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let replacement = pair(&service, &shared).await;
    assert_ne!(replacement, token);
    assert_ne!(service.status().devices[0].id, id);
    let protected = format!(
        "{}\r\nCookie: {token}",
        headers(&shared, "GET", "/api/session")
    );
    code(&request(&shared.host, &protected, "").await, 401);
    service.stop().await;
    service.revoke(None).await.unwrap();
    assert!(service.status().devices.is_empty());
}

#[tokio::test]
async fn mobile_frame_is_versioned_filtered_and_retains_original_measurement_time() {
    use crate::telemetry::{Cpu, Metric, SystemDetails};
    let service = service();
    service.start_on(local(), 0).await.unwrap();
    let shared = service.shared().unwrap();
    let first: Value = serde_json::from_str(shared.frames.borrow().as_ref().unwrap()).unwrap();
    let sample = Sample {
        schema_version: 1,
        revision: 3,
        measured_at_unix_ms: Metric::Available(123),
        cpu: Cpu {
            model: Metric::Available("private-model".into()),
            ..Cpu::default()
        },
        memory: Default::default(),
        gpus: Metric::Unavailable,
        disks: Metric::Unavailable,
        processes: Metric::Unavailable,
        system: SystemDetails {
            hostname: Metric::Available("private-host".into()),
            ..SystemDetails::default()
        },
    };
    service.publish(Some(&sample), None);
    let wire = shared.frames.borrow().as_ref().unwrap().clone();
    let next: Value = serde_json::from_str(&wire).unwrap();
    assert_eq!(next["schemaVersion"], 1);
    assert_eq!(next["instance"], first["instance"]);
    assert_eq!(
        next["revision"].as_u64(),
        first["revision"].as_u64().map(|value| value + 1)
    );
    assert_eq!(
        next["system"]["measuredAtUnixMs"],
        json!({ "status": "available", "value": 123 })
    );
    assert!(!wire.contains("private-") && wire.len() <= feed::MAX_FRAME);
    assert!(next.get("passport").is_none());
    assert!(next.get("memory").is_none());
    service.stop().await;
}

#[tokio::test]
async fn passport_publish_contains_only_counts_and_stops_cleanly() {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON; CREATE TABLE scheduler_jobs(id INTEGER PRIMARY KEY);",
    )
    .unwrap();
    crate::passport::migrate(&db).unwrap();
    let action =
        serde_json::from_value(json!({"op":"save","card":{"name":"PRIVATE_NAME_FIXTURE"}}))
            .unwrap();
    crate::passport::execute(&mut db, "PRIVATE_ID_FIXTURE", action).unwrap();
    let service = service();
    service.start_on(local(), 0).await.unwrap();
    service.publish_passport(crate::passport::summary(&db).unwrap());
    let shared = service.shared().unwrap();
    let wire = shared.frames.borrow().as_ref().unwrap().clone();
    let frame: Value = serde_json::from_str(&wire).unwrap();
    assert_eq!(frame["passport"]["passports"], 1);
    assert_eq!(frame["passport"].as_object().unwrap().len(), 4);
    assert!(!wire.contains("PRIVATE_"));
    service.stop().await;
    assert!(service.shared().is_none());
}

#[tokio::test]
async fn doctor_reports_port_conflict_and_publishes_only_the_mobile_summary() {
    use crate::doctor::{Report, Rule, Status};
    let service = service();
    let occupied = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = occupied.local_addr().unwrap().port();
    assert_eq!(service.start_on(local(), port).await, Err("port_busy"));
    let checks = service.doctor_checks();
    assert_eq!(checks[0].rule, Rule::Port);
    assert_eq!(checks[0].status, Status::Error);
    let report = Report {
        at: 77,
        duration_ms: 2,
        checks,
        scope: crate::doctor::Category::Application,
    };
    service.publish_doctor(Some(report.mobile()));
    service.start_on(local(), 0).await.unwrap();
    service.seed(None, None);
    let shared = service.shared().unwrap();
    let frame: Value = serde_json::from_str(shared.frames.borrow().as_ref().unwrap()).unwrap();
    assert_eq!(
        frame["doctor"],
        json!({"status":"error","warnings":0,"errors":1,"checkedAt":77,"attention":true})
    );
    assert_eq!(service.doctor_checks()[0].status, Status::Healthy);
    service.publish_doctor(None);
    let frame: Value = serde_json::from_str(shared.frames.borrow().as_ref().unwrap()).unwrap();
    assert!(frame.get("doctor").is_none());
    service.stop().await;
}
