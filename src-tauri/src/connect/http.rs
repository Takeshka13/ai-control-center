use super::{
    auth::{self, Failure, Hash},
    lock, now_ms, Shared,
};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Extension, Json, Router,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Deserialize;
use std::{
    convert::Infallible,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{watch, OwnedSemaphorePermit, Semaphore},
    task::JoinSet,
};
use tower::ServiceExt;

include!(concat!(env!("OUT_DIR"), "/connect_assets.rs"));

pub(super) async fn serve(
    listener: TcpListener,
    shared: Arc<Shared>,
    mut stop: watch::Receiver<bool>,
) {
    let network = shared.network.clone();
    let router = Router::new()
        .route("/api/pair", post(pair))
        .route("/api/claim", post(claim))
        .route("/api/session", get(session))
        .route("/api/snapshot", get(snapshot))
        .route("/api/events", get(events))
        .fallback(static_asset)
        .layer(DefaultBodyLimit::max(1024))
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared);
    let connections = Arc::new(Semaphore::new(24));
    let mut tasks = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => break,
            _ = tasks.join_next(), if !tasks.is_empty() => {}
            incoming = listener.accept() => {
                let Ok((socket, peer)) = incoming else { break; };
                let IpAddr::V4(peer) = peer.ip() else { continue; };
                let mask = u32::from(network.mask);
                if u32::from(peer) & mask != u32::from(network.ip) & mask { continue; }
                let Ok(permit) = connections.clone().try_acquire_owned() else { continue; };
                let router = router.clone();
                tasks.spawn(async move {
                    let _permit = permit;
                    let service = hyper::service::service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                        let mut request = request.map(Body::new);
                        request.extensions_mut().insert(peer);
                        router.clone().oneshot(request)
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(5))
                        .max_buf_size(16 * 1024)
                        .serve_connection(TokioIo::new(socket), service).await;
                });
            }
        }
    }
    drop(listener);
    tasks.shutdown().await;
}

fn single_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let all = headers.get_all(name);
    let mut values = all.iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

async fn guard(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let api = request.uri().path().starts_with("/api/");
    let origin = single_header(headers, "origin");
    let allowed = single_header(headers, "host") == Some(shared.host.as_str())
        && (!headers.contains_key(header::ORIGIN) || origin == Some(shared.origin.as_str()))
        && (!api
            || (single_header(headers, "x-acc-client") == Some("1")
                && (!headers.contains_key("sec-fetch-site")
                    || single_header(headers, "sec-fetch-site") == Some("same-origin"))
                && (request.method() != Method::POST || origin == Some(shared.origin.as_str()))));
    let mut response = if allowed {
        tokio::time::timeout(Duration::from_secs(5), next.run(request))
            .await
            .unwrap_or_else(|_| StatusCode::REQUEST_TIMEOUT.into_response())
    } else {
        StatusCode::FORBIDDEN.into_response()
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data:; connect-src 'self'; manifest-src 'self'; worker-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'"
    ));
    response
}

async fn static_asset(method: Method, request: Request) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Some((mime, bytes)) = asset(request.uri().path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [(header::CONTENT_TYPE, mime)],
        if method == Method::HEAD {
            &[][..]
        } else {
            bytes
        },
    )
        .into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairRequest {
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    claim: String,
}

fn failure(error: Failure) -> StatusCode {
    match error {
        Failure::Invalid | Failure::Rejected => StatusCode::UNAUTHORIZED,
        Failure::Rate | Failure::Capacity => StatusCode::TOO_MANY_REQUESTS,
        Failure::Waiting => StatusCode::ACCEPTED,
        Failure::Random => StatusCode::SERVICE_UNAVAILABLE,
    }
}

async fn pair(
    State(shared): State<Arc<Shared>>,
    Extension(peer): Extension<Ipv4Addr>,
    Json(body): Json<PairRequest>,
) -> Response {
    match lock(&shared.access).request(&body.code, peer, Instant::now(), now_ms()) {
        Ok((claim, verification)) => {
            Json(serde_json::json!({ "claim": claim, "verification": verification }))
                .into_response()
        }
        Err(error) => failure(error).into_response(),
    }
}

async fn claim(State(shared): State<Arc<Shared>>, Json(body): Json<ClaimRequest>) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        // Keep authorization and the metadata commit ordered against desktop revocation.
        let mut access = lock(&shared.access);
        let (token, device) = access
            .claim(&body.claim, Instant::now(), now_ms())
            .map_err(failure)?;
        let saved = lock(&shared.store)
            .as_mut()
            .is_some_and(|store| store.paired(&device).is_ok());
        if !saved {
            access.revoke(&device.id);
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        drop(access);
        if let Some(notify) = shared.notifier.read().ok().and_then(|slot| slot.clone()) {
            notify(crate::notices::Kind::PhoneConnected, device.id, None);
        }
        let cookie = format!("acc_session={token}; Path=/api; HttpOnly; SameSite=Strict");
        HeaderValue::from_str(&cookie).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })
    .await;
    match result {
        Ok(Ok(cookie)) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response(),
        Ok(Err(code)) => code.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

fn session_key(headers: &HeaderMap) -> Result<Hash, StatusCode> {
    let cookie = single_header(headers, "cookie").ok_or(StatusCode::UNAUTHORIZED)?;
    let mut tokens = cookie
        .split(';')
        .filter_map(|entry| entry.trim().strip_prefix("acc_session="));
    tokens
        .next()
        .and_then(auth::hash)
        .filter(|_| tokens.next().is_none())
        .ok_or(StatusCode::UNAUTHORIZED)
}

fn authorized(shared: &Shared, headers: &HeaderMap) -> Result<(), StatusCode> {
    let key = session_key(headers)?;
    if !lock(&shared.access).authorized(&key, Instant::now(), now_ms()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(())
}

async fn session(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    authorized(&shared, &headers)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn snapshot(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    authorized(&shared, &headers)?;
    let frame = shared
        .frames
        .borrow()
        .clone()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        [(header::CONTENT_TYPE, "application/json")],
        frame.to_string(),
    )
        .into_response())
}

struct Live {
    shared: Arc<Shared>,
    key: Hash,
    _permit: OwnedSemaphorePermit,
}

impl Drop for Live {
    fn drop(&mut self) {
        lock(&self.shared.access).end_stream(&self.key);
    }
}

async fn events(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let key = session_key(&headers)?;
    let changed = shared.auth_changed.subscribe();
    let mut frames = shared.frames.subscribe();
    let permit = {
        let mut access = lock(&shared.access);
        if !access.authorized(&key, Instant::now(), now_ms()) {
            return Err(StatusCode::UNAUTHORIZED);
        }
        let permit = shared
            .streams
            .clone()
            .try_acquire_owned()
            .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
        if !access.begin_stream(&key) {
            return Err(StatusCode::CONFLICT);
        }
        permit
    };
    let live = Live {
        shared,
        key,
        _permit: permit,
    };
    let initial = frames.borrow_and_update().clone();
    let period = Duration::from_secs(5);
    let heartbeat = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    let stream = futures_util::stream::unfold(
        (live, frames, changed, heartbeat, initial),
        |(live, mut frames, mut changed, mut heartbeat, mut initial)| async move {
            loop {
                let event = if let Some(frame) = initial.take() {
                    Some(Event::default().event("sample").data(frame.as_ref()))
                } else {
                    tokio::select! {
                        update = changed.changed() => { update.ok()?; None }
                        update = frames.changed() => {
                            update.ok()?;
                            frames.borrow_and_update().as_ref().map(|frame| Event::default().event("sample").data(frame.as_ref()))
                        }
                        _ = heartbeat.tick() => Some(Event::default().event("heartbeat").data(format!(r#"{{"sentAt":{}}}"#, now_ms()))),
                    }
                };
                if !lock(&live.shared.access).authorized(&live.key, Instant::now(), now_ms()) {
                    return None;
                }
                if let Some(event) = event {
                    return Some((
                        Ok::<_, Infallible>(event),
                        (live, frames, changed, heartbeat, initial),
                    ));
                }
            }
        },
    );
    Ok(Sse::new(stream).into_response())
}
