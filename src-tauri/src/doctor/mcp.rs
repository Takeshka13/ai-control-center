use super::{elapsed, Category, Check, Rule, Status};
use crate::doctor::config::Target;
use http_body_util::{BodyExt, Full};
use hyper::{
    body::{Body, Bytes, Incoming},
    client::conn::http1,
    header, Method, Request, Response,
};
use hyper_util::rt::TokioIo;
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};
use tokio::sync::watch;

const MODERN: &str = "2026-07-28";
const CLASSIC: &str = "2025-11-25";
const LEGACY: &[&str] = &[CLASSIC, "2025-06-18", "2025-03-26"];
const MAX_BODY: usize = 64_000;

#[derive(Clone, Copy)]
enum Operation {
    Discover,
    Initialize,
    Initialized,
    List,
    Close,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::Discover => "server/discover",
            Self::Initialize => "initialize",
            Self::Initialized => "notifications/initialized",
            Self::List => "tools/list",
            Self::Close => "",
        }
    }

    fn id(self) -> Option<u32> {
        match self {
            Self::Discover => Some(1),
            Self::Initialize => Some(2),
            Self::List => Some(3),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    Network,
    Timeout,
    Redirect,
    Authorization,
    Response,
    Version,
    Legacy,
    Upstream(u16),
}

impl Problem {
    fn rule(self) -> Rule {
        match self {
            Self::Network => Rule::SocketError,
            Self::Timeout => Rule::McpTimeout,
            Self::Redirect => Rule::McpRedirect,
            Self::Authorization => Rule::McpAuthorization,
            Self::Version => Rule::McpVersion,
            Self::Upstream(_) => Rule::McpUpstream,
            Self::Legacy | Self::Response => Rule::McpResponse,
        }
    }
}

struct Probe {
    address: SocketAddr,
    path: &'static str,
    session: Option<header::HeaderValue>,
    transport: bool,
    version: Option<&'static str>,
    capabilities: Option<u64>,
    tools: Option<(usize, bool)>,
}

struct SocketTask(tokio::task::JoinHandle<()>);

impl Drop for SocketTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Probe {
    async fn request(
        &mut self,
        operation: Operation,
        version: &'static str,
    ) -> Result<Value, Problem> {
        tokio::time::timeout(Duration::from_secs(2), self.exchange(operation, version))
            .await
            .unwrap_or(Err(Problem::Timeout))
    }

    async fn exchange(
        &mut self,
        operation: Operation,
        version: &'static str,
    ) -> Result<Value, Problem> {
        let modern = version == MODERN;
        let closing = matches!(operation, Operation::Close);
        let verb = if closing {
            Method::DELETE
        } else {
            Method::POST
        };
        let mut request = Request::builder()
            .method(verb)
            .uri(self.path)
            .header(header::HOST, self.address.to_string())
            .header(header::CONNECTION, "close")
            .header(header::ACCEPT, "application/json, text/event-stream");
        if !matches!(operation, Operation::Initialize) && version != "2025-03-26" {
            request = request.header("MCP-Protocol-Version", version);
        }
        if !modern {
            if let Some(session) = &self.session {
                request = request.header("Mcp-Session-Id", session.clone());
            }
        }
        let mut body = Bytes::new();
        if !closing {
            let mut msg = json!({"jsonrpc":"2.0", "method":operation.name()});
            if let Some(id) = operation.id() {
                msg["id"] = json!(id);
            }
            if modern {
                request = request.header("Mcp-Method", operation.name());
                msg["params"] = json!({"_meta":{
                    "io.modelcontextprotocol/protocolVersion":version,
                    "io.modelcontextprotocol/clientInfo":{"name":"AI Control Center","version":env!("CARGO_PKG_VERSION")},
                    "io.modelcontextprotocol/clientCapabilities":{}
                }});
            } else if matches!(operation, Operation::Initialize) {
                msg["params"] = json!({"protocolVersion": version, "capabilities": {},
                    "clientInfo":{"name":"AI Control Center","version":env!("CARGO_PKG_VERSION")}});
            }
            request = request.header(header::CONTENT_TYPE, "application/json");
            body = Bytes::from(msg.to_string());
        }
        let request = request
            .body(Full::new(body))
            .map_err(|_| Problem::Response)?;
        let tcp = tokio::net::TcpStream::connect(self.address)
            .await
            .map_err(|_| Problem::Network)?;
        let (mut client, connection) = http1::Builder::new()
            .max_buf_size(16_384)
            .handshake(TokioIo::new(tcp))
            .await
            .map_err(|_| Problem::Response)?;
        let _socket = SocketTask(tokio::spawn(async move {
            let _ = connection.await;
        }));
        let response = client
            .send_request(request)
            .await
            .map_err(|_| Problem::Response)?;
        self.transport = true;
        let code = response.status().as_u16();
        match code {
            300..=399 => return Err(Problem::Redirect),
            401 | 403 => return Err(Problem::Authorization),
            429 | 500..=599 => return Err(Problem::Upstream(code)),
            _ => {}
        }
        if closing {
            return if response.status().is_success() || code == 405 {
                Ok(Value::Null)
            } else {
                Err(Problem::Response)
            };
        }
        if matches!(operation, Operation::Initialized) {
            return if code == 202 && response.into_body().frame().await.is_none() {
                Ok(Value::Null)
            } else {
                Err(Problem::Response)
            };
        }
        let mut candidate_session = None;
        if code == 200 && matches!(operation, Operation::Initialize) {
            if let Some(id) = response.headers().get("Mcp-Session-Id") {
                if id.as_bytes().is_empty()
                    || id.len() > 128
                    || !id.as_bytes().iter().all(|byte| matches!(byte, 0x21..=0x7e))
                {
                    return Err(Problem::Response);
                }
                candidate_session = Some(id.clone());
            }
        }
        let id = operation.id().ok_or(Problem::Response)?;
        let message = bounded_message(response, id).await;
        if matches!(operation, Operation::Discover) && matches!(code, 400 | 404 | 405) {
            return match message {
                Ok(ref body) if body["error"]["code"] == -32022 => {
                    if advertises_classic(&body["error"]["data"]["supported"]) {
                        Err(Problem::Legacy)
                    } else {
                        Err(Problem::Version)
                    }
                }
                Ok(body)
                    if body["error"]["code"]
                        .as_i64()
                        .is_some_and(|c| (-32029..=-32020).contains(&c)) =>
                {
                    Err(Problem::Response)
                }
                Err(Problem::Timeout) => Err(Problem::Timeout),
                _ => Err(Problem::Legacy),
            };
        }
        let message = message?;
        if matches!(operation, Operation::Discover) && message["error"]["code"] == -32601 {
            return Err(Problem::Legacy);
        }
        if code != 200 {
            return Err(Problem::Response);
        }
        let result = message
            .get("result")
            .filter(|value| value.is_object())
            .ok_or(Problem::Response)?;
        if modern && result["resultType"] != "complete" {
            return Err(Problem::Response);
        }
        if matches!(operation, Operation::Initialize) {
            let version = LEGACY
                .iter()
                .copied()
                .find(|version| result["protocolVersion"] == *version)
                .ok_or(Problem::Version)?;
            let identity = &result["serverInfo"];
            if !identity["name"].is_string() || !identity["version"].is_string() {
                return Err(Problem::Response);
            }
            self.version = Some(version);
            self.session = candidate_session;
        }
        Ok(result.clone())
    }

    async fn inspect(&mut self) -> Result<(), Problem> {
        let (version, result) = match self.request(Operation::Discover, MODERN).await {
            Ok(result) => {
                let advertised = result["supportedVersions"]
                    .as_array()
                    .filter(|v| !v.is_empty() && v.iter().all(Value::is_string))
                    .ok_or(Problem::Version)?;
                if !advertised.iter().any(|entry| entry == MODERN) {
                    return Err(Problem::Version);
                }
                (MODERN, result)
            }
            Err(Problem::Legacy) => {
                let result = self.request(Operation::Initialize, CLASSIC).await?;
                let version = self.version.ok_or(Problem::Version)?;
                self.request(Operation::Initialized, version).await?;
                (version, result)
            }
            Err(error) => return Err(error),
        };
        self.version = Some(version);
        let caps = result["capabilities"]
            .as_object()
            .ok_or(Problem::Response)?;
        if caps.get("tools").is_some_and(|tools| !tools.is_object()) {
            return Err(Problem::Response);
        }
        self.capabilities = Some(
            [
                "tools",
                "resources",
                "prompts",
                "logging",
                "extensions",
                "completions",
            ]
            .iter()
            .filter(|name| caps.get(**name).is_some_and(Value::is_object))
            .count() as u64,
        );
        if caps.contains_key("tools") {
            let list = self.request(Operation::List, version).await?;
            let tools = list["tools"].as_array().ok_or(Problem::Response)?;
            if !tools.iter().all(|tool| {
                tool["name"].as_str().is_some_and(|s| !s.is_empty())
                    && tool["inputSchema"].is_object()
            }) {
                return Err(Problem::Response);
            }
            if list
                .get("nextCursor")
                .is_some_and(|cursor| !cursor.is_string())
            {
                return Err(Problem::Response);
            }
            self.tools = Some((tools.len(), list.get("nextCursor").is_some()));
        }
        Ok(())
    }
}

fn advertises_classic(value: &Value) -> bool {
    value.as_array().is_some_and(|versions| {
        versions
            .iter()
            .any(|version| LEGACY.iter().any(|supported| version == *supported))
    })
}

async fn bounded_message(response: Response<Incoming>, id: u32) -> Result<Value, Problem> {
    if response
        .body()
        .size_hint()
        .upper()
        .is_some_and(|size| size > MAX_BODY as u64)
    {
        return Err(Problem::Response);
    }
    let media = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim();
    let sse = media.eq_ignore_ascii_case("text/event-stream");
    if !sse && !media.eq_ignore_ascii_case("application/json") {
        return Err(Problem::Response);
    }
    let mut buffer = Vec::new();
    let mut consumed = 0;
    let mut offset = 0;
    let mut event = Vec::new();
    let mut body = response.into_body();
    while let Some(frame) = body.frame().await {
        let Ok(chunk) = frame.map_err(|_| Problem::Response)?.into_data() else {
            continue;
        };
        consumed += chunk.len();
        if consumed > MAX_BODY {
            return Err(Problem::Response);
        }
        buffer.extend_from_slice(&chunk);
        if sse {
            while let Some(end) = buffer[offset..].iter().position(|byte| *byte == b'\n') {
                let line = &buffer[offset..offset + end];
                offset += end + 1;
                let line = line.strip_suffix(b"\r").unwrap_or(line);
                if line.is_empty() && !event.is_empty() {
                    if let Some(value) = response_envelope(&event, id)? {
                        return Ok(value);
                    }
                    event.clear();
                } else if let Some(data) = line.strip_prefix(b"data:") {
                    if !event.is_empty() {
                        event.push(b'\n');
                    }
                    event.extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
                }
            }
        }
    }
    if sse {
        return Err(Problem::Response);
    }
    response_envelope(&buffer, id)?.ok_or(Problem::Response)
}

fn response_envelope(data: &[u8], id: u32) -> Result<Option<Value>, Problem> {
    let body: Value = serde_json::from_slice(data).map_err(|_| Problem::Response)?;
    if body["jsonrpc"] != "2.0" {
        return Err(Problem::Response);
    }
    // Both eras allow notifications on the response stream. Ignore them without acting on their content.
    if body.get("id").is_none() && body["method"].is_string() {
        return Ok(None);
    }
    if body["id"] != id || body.get("result").is_some() == body.get("error").is_some() {
        return Err(Problem::Response);
    }
    if let Some(error) = body.get("error") {
        if error["code"].as_i64().is_none() || !error["message"].is_string() {
            return Err(Problem::Response);
        }
    }
    Ok(Some(body))
}

pub async fn diagnose(
    target: Target,
    cancelled: &watch::Sender<bool>,
) -> Result<Vec<Check>, &'static str> {
    let path = target
        .path
        .filter(|path| ["/", "/mcp", "/api/mcp", "/rpc"].contains(path))
        .ok_or("scope")?;
    if !target.address.is_loopback() || target.port == 0 {
        return Err("scope");
    }
    let mut probe = Probe {
        address: SocketAddr::new(target.address, target.port),
        path,
        session: None,
        transport: false,
        version: None,
        capabilities: None,
        tools: None,
    };
    let mut stop = cancelled.subscribe();
    if *stop.borrow() {
        return Err("cancelled");
    }
    let start = Instant::now();
    let result = tokio::select! {
        biased;
        _=stop.changed()=>return Err("cancelled"),
        result=tokio::time::timeout(Duration::from_secs(7), probe.inspect())=>result.unwrap_or(Err(Problem::Timeout)),
    };
    if probe.session.is_some() {
        let version = probe.version.unwrap_or(CLASSIC);
        tokio::select! {
            biased;
            _=stop.changed()=>return Err("cancelled"),
            _=tokio::time::timeout(Duration::from_millis(400),probe.request(Operation::Close,version))=>{}
        }
    }
    let row = |id, rule, status| {
        let mut check = Check::new(id, Category::Mcp, rule, status, "mcpHttp");
        check.elapsed_ms = elapsed(start);
        if target.free_llm_api {
            check.subject = Some("FreeLLMAPI".into());
        }
        check
    };
    let mut checks = vec![
        row("mcp-config", Rule::McpConfiguration, Status::Healthy)
            .number("configurationFound", 1)
            .number("configurationValid", 1),
        row(
            "mcp-http",
            Rule::McpHttpTransport,
            if probe.transport {
                Status::Healthy
            } else {
                Status::Unknown
            },
        ),
        row(
            "mcp-version",
            Rule::McpProtocol,
            if probe.version.is_some() {
                Status::Healthy
            } else {
                Status::NotChecked
            },
        ),
        row(
            "mcp-capabilities",
            Rule::McpCapabilities,
            if probe.capabilities.is_some() {
                Status::Healthy
            } else {
                Status::NotChecked
            },
        ),
        row(
            "mcp-tools",
            Rule::McpToolList,
            if probe.tools.is_some() {
                Status::Healthy
            } else {
                Status::NotChecked
            },
        ),
        row("mcp-tool-run", Rule::McpToolRun, Status::NotChecked),
    ];
    checks[2].version = probe.version.map(str::to_owned);
    if let Some(capabilities) = probe.capabilities {
        checks[3].values.insert("capabilities".into(), capabilities);
    }
    if let Some((count, more)) = probe.tools {
        checks[4].values.insert("toolCount".into(), count as u64);
        checks[4].values.insert("more".into(), u64::from(more));
    }
    if let Err(problem) = result {
        let mut outcome = row("mcp-problem", problem.rule(), Status::Warning);
        if let Problem::Upstream(code) = problem {
            outcome.values.insert("httpCode".into(), u64::from(code));
        }
        checks.push(outcome);
    }
    Ok(checks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, Response},
        routing::any,
        Router,
    };
    use std::{
        net::Ipv4Addr,
        sync::{Arc, Mutex},
    };

    #[derive(Clone, Copy)]
    enum Fixture {
        Modern,
        Classic(&'static str),
        Unsupported,
        Missing,
        Malformed,
        Redirect,
        Oversized,
        Stalled,
        Unauthorized,
    }

    async fn serve(fixture: Fixture) -> (Target, Arc<Mutex<Vec<String>>>, SocketTask) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = Target {
            address: Ipv4Addr::LOCALHOST.into(),
            port: listener.local_addr().unwrap().port(),
            path: Some("/mcp"),
            free_llm_api: false,
        };
        let calls = Arc::new(Mutex::new(Vec::new()));
        let observed = calls.clone();
        let router = Router::new().route("/mcp",any(move |req: Request<Body>| {
            let observed = observed.clone();
            async move {
                assert_eq!(req.uri().path(), "/mcp");
                assert!(req.headers().get(header::AUTHORIZATION).is_none());
                assert!(req.headers().get(header::COOKIE).is_none());
                let (parts, body) = req.into_parts();
                let body = to_bytes(body,1024).await.unwrap();
                let msg:Value=serde_json::from_slice(&body).unwrap_or_default();
                let method = msg["method"].as_str().unwrap_or(parts.method.as_str());
                observed.lock().unwrap().push(method.into());
                let packet = |result:Value| json!({"jsonrpc":"2.0","id":msg["id"],"result":result}).to_string();
                let error = |code| json!({"jsonrpc":"2.0","id":msg["id"],"error":{"code":code,"message":"synthetic"}}).to_string();
                let reply = |status:u16, content:&'static str, body:String| Response::builder().status(status).header(header::CONTENT_TYPE,content).body(Body::from(body)).unwrap();
                if let Fixture::Classic(revision) = fixture {
                    if method == "server/discover" { return reply(400,"application/json",error(-32601)); }
                    if method == "initialize" {
                        assert_eq!(msg["params"]["protocolVersion"],CLASSIC);
                        return Response::builder().status(200).header(header::CONTENT_TYPE,"application/json")
                            .header("Mcp-Session-Id","synthetic").body(Body::from(packet(json!({
                                "protocolVersion":revision, "capabilities":{"tools":{}}, "serverInfo":{"name":"fixture","version":"1"}
                            })))).unwrap();
                    }
                    assert_eq!(parts.headers["Mcp-Session-Id"],"synthetic");
                    if revision == "2025-03-26" { assert!(parts.headers.get("MCP-Protocol-Version").is_none()); }
                    else { assert_eq!(parts.headers["MCP-Protocol-Version"],revision); }
                    return match method {
                        "notifications/initialized" => reply(202,"application/json",String::new()),
                        "tools/list" => reply(200,"application/json",packet(json!({"tools":[]}))),
                        "DELETE" => reply(204,"application/json",String::new()),
                        _ => panic!("unexpected operation"),
                    };
                }
                assert_eq!(parts.headers["MCP-Protocol-Version"], MODERN);
                assert_eq!(parts.headers["Mcp-Method"], method);
                assert_eq!(msg["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"], MODERN);
                assert!(parts.headers.get("Mcp-Session-Id").is_none());
                match fixture {
                    Fixture::Modern if method == "server/discover" => reply(200,"application/json",packet(json!({
                        "resultType":"complete","supportedVersions":[MODERN], "capabilities":{"tools":{}, "resources":{}},
                        "instructions":"PRIVATE_SERVER_INSTRUCTIONS"
                    }))),
                    Fixture::Modern => {
                        assert_eq!(method,"tools/list");
                        let event=packet(json!({"resultType":"complete","tools":[{"name":"PRIVATE_TOOL","inputSchema":{"type":"object"}}],"nextCursor":"PRIVATE_CURSOR"}));
                        reply(200,"text/event-stream",format!(": keepalive\r\n\r\ndata: {event}\r\n\r\n"))
                    }
                    Fixture::Unsupported => reply(400,"application/json",json!({
                        "jsonrpc":"2.0","id":1,"error":{"code":-32022,"message":"synthetic","data":{"supported":["2099-01-01"]}}
                    }).to_string()),
                    Fixture::Missing => reply(200,"application/json",packet(json!({"resultType":"complete","capabilities":{}}))),
                    Fixture::Malformed => reply(200,"application/json",r#"{"jsonrpc":"2.0","id":99,"result":{}}"#.into()),
                    Fixture::Oversized => reply(200,"application/json","x".repeat(MAX_BODY+20)),
                    Fixture::Stalled => std::future::pending().await,
                    Fixture::Unauthorized => reply(401,"text/plain",String::new()),
                    Fixture::Redirect => Response::builder().status(302).header(header::LOCATION,"/different").body(Body::empty()).unwrap(),
                    Fixture::Classic(_) => unreachable!(),
                }
            }
        }));
        let task = SocketTask(tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        }));
        (target, calls, task)
    }

    #[tokio::test]
    async fn modern_http_discovery_is_stateless_and_sse_catalog_is_count_only() {
        let (target, calls, _server) = serve(Fixture::Modern).await;
        let result = diagnose(target, &watch::channel(false).0).await.unwrap();
        assert_eq!(*calls.lock().unwrap(), ["server/discover", "tools/list"]);
        assert_eq!(result[2].version.as_deref(), Some(MODERN));
        assert_eq!(result[3].values["capabilities"], 2);
        assert_eq!(result[4].values["toolCount"], 1);
        assert_eq!(result[4].values["more"], 1);
        assert_eq!(result[5].status, Status::NotChecked);
        assert!(!serde_json::to_string(&result).unwrap().contains("PRIVATE"));
    }

    #[tokio::test]
    async fn classic_negotiates_known_revision_and_tears_down_only_its_session() {
        for revision in LEGACY {
            let (target, calls, _server) = serve(Fixture::Classic(revision)).await;
            let result = diagnose(target, &watch::channel(false).0).await.unwrap();
            assert_eq!(
                *calls.lock().unwrap(),
                [
                    "server/discover",
                    "initialize",
                    "notifications/initialized",
                    "tools/list",
                    "DELETE"
                ]
            );
            assert_eq!(result[2].version.as_deref(), Some(*revision));
            assert_eq!(result[4].values["toolCount"], 0);
        }
    }

    #[tokio::test]
    async fn incompatible_initialize_does_not_authorize_session_cleanup() {
        let (target, calls, _server) = serve(Fixture::Classic("2099-01-01")).await;
        let rows = diagnose(target, &watch::channel(false).0).await.unwrap();
        assert_eq!(rows.last().unwrap().rule, Rule::McpVersion);
        assert_eq!(*calls.lock().unwrap(), ["server/discover", "initialize"]);
    }

    #[tokio::test]
    async fn rejects_redirect_invalid_responses_and_incompatible_revisions_without_follow_on_actions(
    ) {
        for (fixture, rule) in [
            (Fixture::Unsupported, Rule::McpVersion),
            (Fixture::Missing, Rule::McpVersion),
            (Fixture::Malformed, Rule::McpResponse),
            (Fixture::Redirect, Rule::McpRedirect),
            (Fixture::Oversized, Rule::McpResponse),
            (Fixture::Unauthorized, Rule::McpAuthorization),
        ] {
            let (target, calls, _server) = serve(fixture).await;
            let result = diagnose(target, &watch::channel(false).0).await.unwrap();
            assert_eq!(result[1].status, Status::Healthy);
            assert_eq!(result[2].status, Status::NotChecked);
            assert_eq!(result.last().unwrap().rule, rule);
            assert_eq!(*calls.lock().unwrap(), ["server/discover"]);
        }
    }

    #[tokio::test]
    async fn bounded_mcp_checks_cancel_and_reject_nonlocal_addresses() {
        let (mut target, _, _server) = serve(Fixture::Stalled).await;
        let sender = watch::channel(false).0;
        let result = diagnose(target, &sender).await.unwrap();
        assert_eq!(result.last().unwrap().rule, Rule::McpTimeout);
        let (stop, ()) = tokio::join!(diagnose(target, &sender), async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            sender.send_replace(true);
        });
        assert!(matches!(stop, Err("cancelled")));
        target.address = Ipv4Addr::UNSPECIFIED.into();
        assert!(matches!(
            diagnose(target, &watch::channel(false).0).await,
            Err("scope")
        ));
    }
}
