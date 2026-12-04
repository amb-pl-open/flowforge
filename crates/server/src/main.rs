//! FlowForge simulation service.
//!
//! Usage:
//!   flowforge-server --root /home/ubuntu/flowforge-cases --addr 0.0.0.0:8080
//!
//! Optional: --token <token> (or FLOWFORGE_TOKEN) protects POST /runs.

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use flowforge_server::{caps, run_case, scan_results, Config, ResultsRequest, RunRequest};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

fn main() -> ExitCode {
    let mut addr = "0.0.0.0:8080".to_owned();
    let mut root = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("flowforge-cases"))
        .unwrap_or_else(|| PathBuf::from("flowforge-cases"));
    let mut token = std::env::var("FLOWFORGE_TOKEN").ok();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--addr" => addr = args.next().unwrap_or(addr),
            "--root" => {
                if let Some(value) = args.next() {
                    root = PathBuf::from(value);
                }
            }
            "--token" => token = args.next(),
            "-h" | "--help" => {
                println!(
                    "flowforge-server --root <cases dir> [--addr 0.0.0.0:8080] [--token <token>]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    let config = match Config::discover(root, token) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("flowforge-server: {err}");
            return ExitCode::FAILURE;
        }
    };

    let server = match Server::http(&addr) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("flowforge-server: cannot listen on {addr}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let info = caps(&config);
    eprintln!(
        "FlowForge server listening on http://{addr}  (OpenFOAM {}, {} cores, cases {})",
        info["openfoam"].as_str().unwrap_or("unknown"),
        info["cores"].as_u64().unwrap_or(0),
        config.root.display()
    );

    for request in server.incoming_requests() {
        let response = handle(request, &config);
        let _ = response;
    }
    ExitCode::SUCCESS
}

fn handle(mut request: Request, config: &Config) -> std::io::Result<()> {
    let method = request.method().clone();
    let url = request.url().split('?').next().unwrap_or("").to_owned();

    let response = match (method, url.as_str()) {
        (Method::Options, _) => empty(StatusCode(204)),
        (Method::Get, "/health") => json(
            StatusCode(200),
            serde_json::json!({
                "status": "ok",
                "openfoam": caps(config)["openfoam"],
                "root": config.root.display().to_string(),
            }),
        ),
        (Method::Get, "/caps") => json(StatusCode(200), caps(config)),
        (Method::Post, "/runs") => {
            if !authorised(&request, config) {
                json(
                    StatusCode(401),
                    serde_json::json!({"error": "unauthorised"}),
                )
            } else {
                let mut body = Vec::new();
                request
                    .as_reader()
                    .take(1024 * 1024)
                    .read_to_end(&mut body)?;
                match serde_json::from_slice::<RunRequest>(&body) {
                    Ok(run) => match run_case(config, &run) {
                        Ok(report) => json(
                            StatusCode(200),
                            serde_json::to_value(report).unwrap_or_default(),
                        ),
                        Err(err) => json(
                            StatusCode(400),
                            serde_json::json!({"error": err.to_string()}),
                        ),
                    },
                    Err(err) => json(
                        StatusCode(400),
                        serde_json::json!({"error": format!("invalid request: {err}")}),
                    ),
                }
            }
        }
        (Method::Post, "/results") => {
            if !authorised(&request, config) {
                json(
                    StatusCode(401),
                    serde_json::json!({"error": "unauthorised"}),
                )
            } else {
                let mut body = Vec::new();
                request.as_reader().take(64 * 1024).read_to_end(&mut body)?;
                match serde_json::from_slice::<ResultsRequest>(&body) {
                    Ok(query) => match scan_results(config, &query) {
                        Ok(scan) => json(
                            StatusCode(200),
                            serde_json::to_value(scan).unwrap_or_default(),
                        ),
                        Err(err) => json(
                            StatusCode(400),
                            serde_json::json!({"error": err.to_string()}),
                        ),
                    },
                    Err(err) => json(
                        StatusCode(400),
                        serde_json::json!({"error": format!("invalid request: {err}")}),
                    ),
                }
            }
        }
        _ => json(StatusCode(404), serde_json::json!({"error": "not found"})),
    };

    request.respond(decorate(response))
}

fn authorised(request: &Request, config: &Config) -> bool {
    let Some(expected) = config.token.as_deref() else {
        return true;
    };
    if expected.is_empty() {
        return true;
    }
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv("Authorization"))
        .map(|header| header.value.as_str() == format!("Bearer {expected}").as_str())
        .unwrap_or(false)
}

fn json(status: StatusCode, value: serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(&value).unwrap_or_default();
    Response::from_data(body)
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
}

fn empty(status: StatusCode) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_data(Vec::new()).with_status_code(status)
}

fn decorate<R: Read + Send + 'static>(response: Response<R>) -> Response<R> {
    response
        .with_header(header("Access-Control-Allow-Origin", "*"))
        .with_header(header(
            "Access-Control-Allow-Headers",
            "authorization, content-type",
        ))
        .with_header(header("Access-Control-Allow-Methods", "GET, POST, OPTIONS"))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}
