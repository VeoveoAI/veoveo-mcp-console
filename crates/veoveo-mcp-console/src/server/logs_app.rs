//! Read-only VictoriaLogs routes on the authenticated Console app origin.
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use url::Url;
use veoveo_audit_contract::AuditTraceId;
use veoveo_hub_sdk::{
    host_authority_is_allowed, parse_request_host_authority, registration::AppOrigin,
};

const VMUI: &str = "/select/vmui/";
const LOGSQL: &str = "/select/logsql/";
const MAX_QUERY_BYTES: usize = 64 * 1024;
const QUERY_TIMEOUT: Duration = Duration::from_secs(35);
const FORM: &str = "application/x-www-form-urlencoded";

#[derive(Clone)]
struct LogsApp {
    base: Url,
    authority: String,
    client: reqwest::Client,
}

pub(super) fn router(base: &Url, origin: &AppOrigin) -> Result<Router> {
    ensure!(
        matches!(base.scheme(), "http" | "https")
            && base.has_host()
            && base.path() == "/"
            && base.username().is_empty()
            && base.password().is_none()
            && base.query().is_none()
            && base.fragment().is_none(),
        "the log store URL must be an HTTP origin"
    );
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("building the VictoriaLogs HTTP client")?;
    Ok(Router::new()
        .route("/", get(serve))
        .route(VMUI, get(serve))
        .route("/select/vmui/{*asset}", get(serve))
        .route("/select/buildinfo", get(serve))
        .route("/select/tenant_ids", get(serve))
        .route("/select/logsql/{query}", get(serve).post(serve))
        .with_state(LogsApp {
            base: base.clone(),
            authority: origin.host_authority(),
            client,
        }))
}

/// The SDK mounts its authenticated router at both its app origin and the
/// service mount. The private mount has no app-origin policy, so it must not
/// reach the Logs App.
fn is_app_origin(request: &Request, configured: &[String]) -> bool {
    let authority = match request.headers().get(header::HOST) {
        Some(host) => host.to_str().ok().and_then(parse_request_host_authority),
        None => request
            .uri()
            .authority()
            .and_then(|host| parse_request_host_authority(host.as_str())),
    };
    authority.is_some_and(|host| host_authority_is_allowed(&host, configured))
}

/// An asset path's segments cannot be reinterpreted when the upstream parses
/// the request URL. The pinned VictoriaLogs release uses plain asset names.
fn asset_path(path: &str) -> bool {
    path.strip_prefix(VMUI).is_some_and(|suffix| {
        suffix.is_empty()
            || suffix.split('/').all(|segment| {
                !matches!(segment, "" | "." | "..")
                    && segment.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~')
                    })
            })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    Asset,
    Query,
    Tail,
}

fn route(method: &Method, path: &str) -> Option<Read> {
    if *method == Method::GET
        && (asset_path(path) || matches!(path, "/select/buildinfo" | "/select/tenant_ids"))
    {
        return Some(Read::Asset);
    }
    let endpoint = path.strip_prefix(LOGSQL)?;
    match (*method == Method::GET, *method == Method::POST, endpoint) {
        (false, true, "tail") => Some(Read::Tail),
        (true, false, endpoint) | (false, true, endpoint)
            if matches!(
                endpoint,
                "facets"
                    | "field_names"
                    | "field_values"
                    | "hits"
                    | "query"
                    | "query_time_range"
                    | "stats_query"
                    | "stats_query_range"
                    | "stream_field_names"
                    | "stream_field_values"
                    | "stream_ids"
                    | "streams"
            ) =>
        {
            Some(Read::Query)
        }
        _ => None,
    }
}

fn entry_location(query: Option<&str>) -> Option<String> {
    let Some(query) = query.filter(|query| !query.is_empty()) else {
        return Some(VMUI.to_owned());
    };
    let mut trace = None;
    let mut at = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "trace" if trace.is_none() => trace = Some(AuditTraceId::parse(&value).ok()?),
            "at" if at.is_none() => at = Some(DateTime::parse_from_rfc3339(&value).ok()?),
            _ => return None,
        }
    }
    let trace = trace?;
    let end = at?
        .with_timezone(&Utc)
        .checked_add_signed(TimeDelta::minutes(5))?;
    let search = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("query", &format!("\"{trace}\""))
        .append_pair(
            "g0.end_input",
            &end.to_rfc3339_opts(SecondsFormat::Secs, true),
        )
        .append_pair("g0.range_input", "10m")
        .append_pair("g0.relative_time", "none")
        .finish();
    Some(format!("{VMUI}#/?{search}"))
}

async fn serve(State(app): State<LogsApp>, request: Request) -> Response {
    let mut response = read(app, request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
             object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        ),
    );
    response
}

async fn read(app: LogsApp, request: Request) -> Response {
    if !is_app_origin(&request, std::slice::from_ref(&app.authority)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = request.uri().path();
    let query = request.uri().query();
    if query.is_some_and(|query| query.len() > MAX_QUERY_BYTES) {
        return StatusCode::URI_TOO_LONG.into_response();
    }
    if path == "/" && request.method() == Method::GET {
        let Some(location) =
            entry_location(query).and_then(|location| HeaderValue::from_str(&location).ok())
        else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        return (StatusCode::SEE_OTHER, [(header::LOCATION, location)]).into_response();
    }
    let Some(kind) = route(request.method(), path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut url = app.base.clone();
    url.set_path(path);
    url.set_query(query);
    let mut outgoing = app.client.request(request.method().clone(), url);
    if kind != Read::Tail {
        outgoing = outgoing.timeout(QUERY_TIMEOUT);
    }
    if request.method() == Method::POST {
        let form = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case(FORM));
        if !form {
            return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
        }
        let Ok(body) = to_bytes(request.into_body(), MAX_QUERY_BYTES).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        outgoing = outgoing.header(header::CONTENT_TYPE, FORM).body(body);
    }
    let upstream = match outgoing.send().await {
        Ok(response) if !response.status().is_redirection() => response,
        Ok(_) => return StatusCode::BAD_GATEWAY.into_response(),
        Err(error) => {
            tracing::warn!(error = %error.without_url(), "VictoriaLogs did not answer");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let status = upstream.status();
    let mut headers = axum::http::HeaderMap::new();
    for name in [header::CONTENT_TYPE, header::CONTENT_ENCODING] {
        if let Some(value) = upstream.headers().get(&name) {
            headers.insert(name, value.clone());
        }
    }
    (status, headers, Body::from_stream(upstream.bytes_stream())).into_response()
}

#[cfg(test)]
mod tests {
    use axum::{Json, body::Bytes, http::HeaderMap, routing::any};
    use serde_json::{Value, json};
    use veoveo_hub_sdk::hosting::{Hosted, testing};

    use super::*;
    use crate::{
        contract::ConsolePermission,
        mcp::{ConsoleMcp, Hub, LogStore},
    };

    #[test]
    fn a_log_entry_only_admits_a_typed_trace_and_timestamp() {
        assert_eq!(entry_location(None).unwrap(), VMUI);
        const TRACE: &str = "1234567890abcdef1234567890abcdef";
        let location =
            entry_location(Some(&format!("trace={TRACE}&at=2026-10-23T12%3A00%3A00Z"))).unwrap();
        assert_eq!(
            location,
            format!(
                "{VMUI}#/?query=%22{TRACE}%22&g0.end_input=2026-10-23T12%3A05%3A00Z&g0.range_input=10m&g0.relative_time=none"
            )
        );
        for query in [
            format!("trace={TRACE}"),
            format!("trace={TRACE}&at=now"),
            format!("trace={TRACE}&trace={TRACE}&at=2026-10-23T12:00:00Z"),
            format!("trace={TRACE}&at=2026-10-23T12:00:00Z&query=*"),
            format!("trace={TRACE}%22%20OR%20*&at=2026-10-23T12:00:00Z"),
            "query=*".to_owned(),
            "trace=00000000000000000000000000000000&at=2026-10-23T12:00:00Z".to_owned(),
        ] {
            assert!(entry_location(Some(&query)).is_none(), "{query}");
        }
    }

    #[tokio::test]
    async fn logs_require_the_app_origin_and_logs_read_permission() {
        let _ = veoveo_hub_sdk::tls::install();
        let origin = AppOrigin::parse("https://console.apps.veoveo.example").unwrap();
        let public_host = origin.host_authority();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let upstream = tokio::spawn(async move {
            axum::serve(
                listener,
                Router::new()
                    .route(
                        "/select/logsql/stream_ids",
                        get(|| async {
                            (
                                StatusCode::TEMPORARY_REDIRECT,
                                [(header::LOCATION, "/insert/")],
                            )
                        }),
                    )
                    .fallback(any(echo)),
            )
            .await
            .unwrap();
        });

        let app = router(&base, &origin).unwrap();
        let hub = Hub::new(&base, reqwest::Client::new()).unwrap();
        let logs = LogStore::new(&base, reqwest::Client::new()).unwrap();
        let test = testing::TestHub::new(
            testing::for_domain::<ConsoleMcp>()
                .handler(move || Hosted::new(ConsoleMcp::new(hub.clone(), logs.clone())))
                .app_origin(Some(origin))
                .authenticated_routes(app)
                .build(),
        );
        let member = test.token_granting([ConsolePermission::Use.name()]);
        let allowed = test.token_granting([ConsolePermission::LogsRead.name()]);
        let on_origin = |method, path| {
            axum::http::Request::builder()
                .method(method)
                .uri(path)
                .header(header::HOST, public_host.as_str())
        };
        let vmui = on_origin(Method::GET, VMUI);
        let (status, _) = test.send(vmui.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let vmui =
            on_origin(Method::GET, VMUI).header(header::AUTHORIZATION, format!("Bearer {member}"));
        let (status, _) = test.send(vmui.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let vmui = test
            .request(VMUI)
            .header(header::AUTHORIZATION, format!("Bearer {allowed}"));
        let (status, _) = test.send(vmui.body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let send = |method, path, body| {
            let request = on_origin(method, path)
                .header(header::AUTHORIZATION, format!("Bearer {allowed}"))
                .header(header::COOKIE, "private-cookie")
                .header("accountid", "42")
                .header("projectid", "42")
                .header(header::CONTENT_TYPE, FORM)
                .body(body)
                .unwrap();
            test.send(request)
        };
        let (status, _) = send(Method::GET, "/", Body::empty()).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        let (status, _) = send(Method::GET, "/?query=main%20line", Body::empty()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, response) =
            send(Method::GET, "/select/vmui/assets/index.js", Body::empty()).await;
        assert_eq!(status, StatusCode::OK);
        let response = serde_json::from_str::<Value>(&response).unwrap();
        assert_eq!(response["path"], "/select/vmui/assets/index.js");
        let (status, response) = send(
            Method::POST,
            "/select/logsql/query_time_range?limit=5",
            Body::from("query=worker%3Aready"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_str::<Value>(&response).unwrap(),
            json!({
                "method": "POST",
                "path": "/select/logsql/query_time_range",
                "query": "limit=5",
                "body": "query=worker%3Aready",
                "privateHeaders": false
            })
        );
        for path in [
            "/select/vmui/%2e%2e/config",
            "/select/vmui/assets%2findex.js",
            "/select/vmui//assets/index.js",
            "/select/logsql/delete",
            "/insert/jsonline",
            "/delete/run_task",
            "/metrics",
        ] {
            let (status, _) = send(Method::GET, path, Body::empty()).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        }
        let (status, _) = send(
            Method::POST,
            "/select/logsql/tail",
            Body::from(vec![b'x'; MAX_QUERY_BYTES + 1]),
        )
        .await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        let (status, _) = send(Method::GET, "/select/logsql/stream_ids", Body::empty()).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        upstream.abort();
    }

    async fn echo(
        method: Method,
        uri: axum::http::Uri,
        headers: HeaderMap,
        body: Bytes,
    ) -> Json<Value> {
        let private_headers = ["authorization", "cookie", "accountid", "projectid"]
            .iter()
            .any(|name| headers.contains_key(*name));
        Json(json!({
            "method": method.as_str(),
            "path": uri.path(),
            "query": uri.query(),
            "body": String::from_utf8_lossy(&body),
            "privateHeaders": private_headers,
        }))
    }
}
