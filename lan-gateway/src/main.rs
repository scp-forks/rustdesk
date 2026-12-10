#![cfg_attr(not(target_os = "macos"), allow(dead_code, unused_imports))]

#[cfg(not(target_os = "macos"))]
compile_error!("rustdesk-lan currently supports macOS only");

use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::color_space::CGColorSpace;
use core_graphics::context::CGContext;
use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGRect, CGSize};
use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const INDEX_HTML: &str = include_str!("../web/index.html");
const MAX_REQUEST_BYTES: usize = 16 * 1024;
const MAX_STREAMS: usize = 2;
const MAX_CONTROL_CLIENTS: usize = 64;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn rustdesk_lan_run_menu_controller() -> i32;
}

#[derive(Clone)]
struct Config {
    bind: SocketAddr,
    token: Arc<str>,
    max_width: u32,
    fps: u32,
    jpeg_quality: u8,
    view_only: bool,
}

#[derive(Clone, Debug)]
struct DisplayInfo {
    index: usize,
    id: u32,
    label: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    pixel_width: u32,
    pixel_height: u32,
    primary: bool,
}

#[derive(Default)]
struct InputState {
    left_down_client: Option<String>,
    last_point: Option<CGPoint>,
}

struct AppState {
    config: Config,
    streams: AtomicUsize,
    active_streams: Mutex<HashMap<String, u64>>,
    control_clients: Mutex<HashSet<String>>,
    input: Mutex<InputState>,
}

struct Request {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn main() {
    if env::args_os().len() == 1 {
        let result = unsafe { rustdesk_lan_run_menu_controller() };
        if result != 0 {
            eprintln!("rustdesk-lan: menu-bar controller exited with status {result}");
            std::process::exit(result);
        }
        return;
    }
    if let Err(error) = run() {
        eprintln!("rustdesk-lan: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let config = parse_config()?;
    let listener =
        TcpListener::bind(config.bind).map_err(|e| format!("cannot bind {}: {e}", config.bind))?;
    let state = Arc::new(AppState {
        config: config.clone(),
        streams: AtomicUsize::new(0),
        active_streams: Mutex::new(HashMap::new()),
        control_clients: Mutex::new(HashSet::new()),
        input: Mutex::new(InputState::default()),
    });

    let count = displays()?.len();
    println!("RustDesk LAN is listening on http://{}", config.bind);
    println!("Detected {count} active display(s). No outbound connections are used.");
    if config.view_only {
        println!("Input control is disabled (view-only mode).");
    }

    for accepted in listener.incoming() {
        match accepted {
            Ok(stream) => {
                let peer = match stream.peer_addr() {
                    Ok(peer) => peer,
                    Err(error) => {
                        eprintln!("cannot identify peer: {error}");
                        continue;
                    }
                };
                if !is_private(peer.ip()) {
                    eprintln!("rejected non-private peer {peer}");
                    continue;
                }
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    if let Err(error) = handle_connection(stream, peer, state) {
                        if error.kind() != io::ErrorKind::BrokenPipe
                            && error.kind() != io::ErrorKind::ConnectionReset
                        {
                            eprintln!("request from {peer} failed: {error}");
                        }
                    }
                });
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
    }
    Ok(())
}

#[no_mangle]
extern "C" fn rustdesk_lan_request_permissions() {
    request_permissions();
}

#[no_mangle]
extern "C" fn rustdesk_lan_screen_recording_allowed() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

#[no_mangle]
extern "C" fn rustdesk_lan_accessibility_allowed() -> bool {
    unsafe { AXIsProcessTrusted() }
}

fn request_permissions() {
    unsafe {
        if !CGPreflightScreenCaptureAccess() {
            CGRequestScreenCaptureAccess();
        }
        if !AXIsProcessTrusted() {
            let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
            let options: CFDictionary<CFString, CFBoolean> =
                CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
            AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef());
        }
    }
}

fn parse_config() -> Result<Config, String> {
    let mut bind: SocketAddr = "127.0.0.1:6080".parse().map_err(|e| format!("{e}"))?;
    let mut token_file = default_token_file()?;
    let mut max_width = 1600;
    let mut fps = 6;
    let mut jpeg_quality = 68;
    let mut view_only = false;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                let value = args.next().ok_or("--bind requires IP:PORT")?;
                bind = value.parse().map_err(|e| format!("invalid --bind: {e}"))?;
            }
            "--token-file" => {
                token_file = PathBuf::from(args.next().ok_or("--token-file requires a path")?);
            }
            "--max-width" => {
                max_width = parse_range(args.next(), "--max-width", 640, 3840)?;
            }
            "--fps" => fps = parse_range(args.next(), "--fps", 1, 15)?,
            "--jpeg-quality" => {
                jpeg_quality = parse_range(args.next(), "--jpeg-quality", 30, 95)? as u8;
            }
            "--view-only" => view_only = true,
            "--help" | "-h" => {
                println!(
                    "rustdesk-lan\n\n  --bind IP:PORT       private address to listen on\n  --token-file PATH    access-token file (created mode 0600)\n  --max-width PIXELS   stream width, 640..3840 (default 1600)\n  --fps FPS            frame rate, 1..15 (default 6)\n  --jpeg-quality N     JPEG quality, 30..95 (default 68)\n  --view-only          disable remote input"
                );
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }

    if !is_private(bind.ip()) {
        return Err(format!(
            "refusing public bind address {}; use a loopback, RFC1918, link-local, or WireGuard address",
            bind.ip()
        ));
    }
    let (token, created) = load_or_create_token(&token_file)?;
    if created {
        println!("Created access token at {}", token_file.display());
        println!("One-time access token: {token}");
    }
    Ok(Config {
        bind,
        token: token.into(),
        max_width,
        fps,
        jpeg_quality,
        view_only,
    })
}

fn parse_range(value: Option<String>, name: &str, min: u32, max: u32) -> Result<u32, String> {
    let value = value.ok_or_else(|| format!("{name} requires a value"))?;
    let parsed: u32 = value
        .parse()
        .map_err(|_| format!("invalid {name}: {value}"))?;
    if !(min..=max).contains(&parsed) {
        return Err(format!("{name} must be between {min} and {max}"));
    }
    Ok(parsed)
}

fn default_token_file() -> Result<PathBuf, String> {
    let home = env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home).join("Library/Application Support/RustDesk LAN/access-token"))
}

fn load_or_create_token(path: &Path) -> Result<(String, bool), String> {
    if path.exists() {
        let token = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let token = token.trim().to_owned();
        validate_token(&token)?;
        return Ok((token, false));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let mut random = [0_u8; 24];
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut random))
        .map_err(|e| format!("cannot create access token: {e}"))?;
    let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    writeln!(file, "{token}").map_err(|e| format!("cannot write token: {e}"))?;
    Ok((token, true))
}

fn validate_token(token: &str) -> Result<(), String> {
    if token.len() < 24 || token.len() > 128 || !token.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("access token must contain 24..128 ASCII letters or digits".to_owned());
    }
    Ok(())
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

fn handle_connection(
    mut stream: TcpStream,
    _peer: SocketAddr,
    state: Arc<AppState>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    stream.set_nodelay(true)?;
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(error) => {
            write_response(&mut stream, 400, "text/plain", b"Bad request", &[])?;
            return Err(error);
        }
    };
    let (path, query) = split_target(&request.target);

    if request.method == "GET" && path == "/" {
        return write_response(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
            &[],
        );
    }
    if request.method == "GET" && path == "/health" {
        return write_response(&mut stream, 200, "text/plain", b"ok\n", &[]);
    }
    if request.method == "POST" && path == "/api/login" {
        if request.headers.get("x-rustdesk-lan").map(String::as_str) != Some("1") {
            return write_response(&mut stream, 403, "text/plain", b"Forbidden", &[]);
        }
        let supplied = String::from_utf8_lossy(&request.body);
        if constant_time_eq(supplied.trim().as_bytes(), state.config.token.as_bytes()) {
            let cookie = format!(
                "Set-Cookie: rdlan={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=2592000\r\n",
                state.config.token
            );
            return write_response(
                &mut stream,
                204,
                "text/plain",
                b"",
                &[(
                    "Set-Cookie",
                    cookie.trim_start_matches("Set-Cookie: ").trim(),
                )],
            );
        }
        thread::sleep(Duration::from_millis(350));
        return write_response(&mut stream, 401, "text/plain", b"Invalid access token", &[]);
    }
    if !authenticated(&request, &state.config.token) {
        return write_response(
            &mut stream,
            401,
            "text/plain",
            b"Authentication required",
            &[],
        );
    }
    if request.method == "GET" && path == "/api/displays" {
        match displays() {
            Ok(displays) => {
                let body = displays_json(&displays, state.config.view_only);
                return write_response(&mut stream, 200, "application/json", body.as_bytes(), &[]);
            }
            Err(error) => {
                return write_response(&mut stream, 500, "text/plain", error.as_bytes(), &[])
            }
        }
    }
    if request.method == "POST" && path == "/api/mode" {
        let params = form_decode(&String::from_utf8_lossy(&request.body));
        let client = match params.get("client") {
            Some(client) if valid_stream_client(client) => client,
            _ => return write_response(&mut stream, 400, "text/plain", b"Invalid client", &[]),
        };
        let enabled = match params.get("control").map(String::as_str) {
            Some("1") => true,
            Some("0") => false,
            _ => {
                return write_response(&mut stream, 400, "text/plain", b"Invalid control mode", &[])
            }
        };
        if enabled && request.headers.get("x-rustdesk-lan").map(String::as_str) != Some("1") {
            return write_response(&mut stream, 403, "text/plain", b"Forbidden", &[]);
        }
        if enabled && state.config.view_only {
            return write_response(&mut stream, 403, "text/plain", b"View-only mode", &[]);
        }
        if enabled {
            if !grant_client_control(&state, client)? {
                return write_response(
                    &mut stream,
                    429,
                    "text/plain",
                    b"Too many control clients",
                    &[],
                );
            }
        } else {
            revoke_client_control(&state, client)?;
        }
        return write_response(&mut stream, 204, "text/plain", b"", &[]);
    }
    if request.method == "GET" && path == "/stream.mjpg" {
        let params = form_decode(query);
        let index = params
            .get("display")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let client = match params.get("client") {
            Some(client) if valid_stream_client(client) => client.to_owned(),
            _ => return write_response(&mut stream, 400, "text/plain", b"Invalid client", &[]),
        };
        let generation = match params
            .get("generation")
            .and_then(|value| value.parse().ok())
        {
            Some(generation) => generation,
            None => {
                return write_response(&mut stream, 400, "text/plain", b"Invalid generation", &[])
            }
        };
        return stream_display(stream, index, client, generation, state);
    }
    if request.method == "POST" && path == "/api/input" {
        if state.config.view_only {
            return write_response(&mut stream, 403, "text/plain", b"View-only mode", &[]);
        }
        if request.headers.get("x-rustdesk-lan").map(String::as_str) != Some("1") {
            return write_response(&mut stream, 403, "text/plain", b"Forbidden", &[]);
        }
        let params = form_decode(&String::from_utf8_lossy(&request.body));
        let client = match params.get("client") {
            Some(client) if valid_stream_client(client) => client,
            _ => return write_response(&mut stream, 400, "text/plain", b"Invalid client", &[]),
        };
        if !client_control_enabled(&state, client)? {
            return write_response(&mut stream, 403, "text/plain", b"View mode", &[]);
        }
        match handle_input(&params, &state, client) {
            Ok(()) => return write_response(&mut stream, 204, "text/plain", b"", &[]),
            Err(error) => {
                return write_response(&mut stream, 400, "text/plain", error.as_bytes(), &[])
            }
        }
    }
    write_response(&mut stream, 404, "text/plain", b"Not found", &[])
}

fn read_request(stream: &mut TcpStream) -> io::Result<Request> {
    let mut bytes = Vec::with_capacity(2048);
    let mut buffer = [0_u8; 2048];
    let header_end;
    loop {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "request ended",
            ));
        }
        bytes.extend_from_slice(&buffer[..n]);
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request too large",
            ));
        }
        if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
    }
    let head = std::str::from_utf8(&bytes[..header_end])
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 headers"))?;
    let mut lines = head.split("\r\n");
    let mut first = lines
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing request line"))?
        .split_whitespace();
    let method = first.next().unwrap_or_default().to_owned();
    let target = first.next().unwrap_or_default().to_owned();
    if first.next() != Some("HTTP/1.1") || first.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid request line",
        ));
    }
    let mut headers = HashMap::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid header"))?;
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }
    let content_length = headers
        .get("content-length")
        .map(|v| v.parse::<usize>())
        .transpose()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid content length"))?
        .unwrap_or(0);
    if header_end + content_length > MAX_REQUEST_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "body too large"));
    }
    while bytes.len() < header_end + content_length {
        let n = stream.read(&mut buffer)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "body ended"));
        }
        bytes.extend_from_slice(&buffer[..n]);
    }
    Ok(Request {
        method,
        target,
        headers,
        body: bytes[header_end..header_end + content_length].to_vec(),
    })
}

fn split_target(target: &str) -> (&str, &str) {
    target.split_once('?').unwrap_or((target, ""))
}

fn authenticated(request: &Request, token: &str) -> bool {
    request
        .headers
        .get("cookie")
        .and_then(|cookies| {
            cookies.split(';').find_map(|cookie| {
                let (name, value) = cookie.trim().split_once('=')?;
                (name == "rdlan").then_some(value)
            })
        })
        .is_some_and(|value| constant_time_eq(value.as_bytes(), token.as_bytes()))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    let len = left.len().max(right.len());
    for i in 0..len {
        diff |= usize::from(*left.get(i).unwrap_or(&0) ^ *right.get(i).unwrap_or(&0));
    }
    diff == 0
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'\r\n",
        body.len()
    )?;
    for (name, value) in extra_headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    write!(stream, "Connection: close\r\n\r\n")?;
    stream.write_all(body)
}

fn displays() -> Result<Vec<DisplayInfo>, String> {
    let ids = CGDisplay::active_displays().map_err(|e| format!("cannot list displays: {e}"))?;
    let mut external_index = 0;
    Ok(ids
        .into_iter()
        .enumerate()
        .map(|(index, id)| {
            let display = CGDisplay::new(id);
            let bounds = display.bounds();
            let built_in = display.is_builtin();
            let primary = display.is_main();
            let kind = if built_in {
                "Built-in Retina display".to_owned()
            } else {
                external_index += 1;
                format!("External display {external_index}")
            };
            let label = if primary {
                format!("{kind} (primary)")
            } else {
                kind
            };
            DisplayInfo {
                index,
                id,
                label,
                x: bounds.origin.x,
                y: bounds.origin.y,
                width: bounds.size.width,
                height: bounds.size.height,
                pixel_width: display.pixels_wide() as u32,
                pixel_height: display.pixels_high() as u32,
                primary,
            }
        })
        .collect())
}

fn displays_json(displays: &[DisplayInfo], view_only: bool) -> String {
    let items = displays
        .iter()
        .map(|d| {
            format!(
                "{{\"index\":{},\"label\":\"{}\",\"width\":{},\"height\":{},\"primary\":{}}}",
                d.index,
                json_escape(&d.label),
                d.pixel_width,
                d.pixel_height,
                d.primary
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let screen_recording = unsafe { CGPreflightScreenCaptureAccess() };
    let accessibility = unsafe { AXIsProcessTrusted() };
    format!(
        "{{\"displays\":[{items}],\"viewOnly\":{view_only},\"screenRecording\":{screen_recording},\"accessibility\":{accessibility}}}"
    )
}

fn json_escape(value: &str) -> String {
    value
        .chars()
        .flat_map(|c| match c {
            '\\' => "\\\\".chars().collect::<Vec<_>>(),
            '"' => "\\\"".chars().collect(),
            c if c.is_control() => '�'.to_string().chars().collect(),
            c => vec![c],
        })
        .collect()
}

fn valid_stream_client(value: &str) -> bool {
    (8..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

struct StreamGuard {
    state: Arc<AppState>,
    client: String,
    generation: u64,
}

impl Drop for StreamGuard {
    fn drop(&mut self) {
        self.state.streams.fetch_sub(1, Ordering::AcqRel);
        match remove_stream_if_current(&self.state, &self.client, self.generation) {
            Ok(true) => {
                let state = Arc::clone(&self.state);
                let client = self.client.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(500));
                    match stream_client_active(&state, &client) {
                        Ok(false) => {
                            if let Err(error) = revoke_client_control(&state, &client) {
                                eprintln!("{error}");
                            }
                        }
                        Ok(true) => {}
                        Err(error) => eprintln!("{error}"),
                    }
                });
            }
            Ok(false) => {}
            Err(error) => eprintln!("{error}"),
        }
    }
}

fn remove_stream_if_current(state: &AppState, client: &str, generation: u64) -> io::Result<bool> {
    let mut active = state
        .active_streams
        .lock()
        .map_err(|_| io::Error::other("active stream registry is unavailable"))?;
    if active.get(client) == Some(&generation) {
        active.remove(client);
        return Ok(true);
    }
    Ok(false)
}

fn stream_is_current(state: &AppState, client: &str, generation: u64) -> io::Result<bool> {
    let active = state
        .active_streams
        .lock()
        .map_err(|_| io::Error::other("active stream registry is unavailable"))?;
    Ok(active.get(client) == Some(&generation))
}

fn stream_client_active(state: &AppState, client: &str) -> io::Result<bool> {
    let active = state
        .active_streams
        .lock()
        .map_err(|_| io::Error::other("active stream registry is unavailable"))?;
    Ok(active.contains_key(client))
}

fn reserve_stream(
    state: &Arc<AppState>,
    client: String,
    generation: u64,
) -> io::Result<Option<StreamGuard>> {
    state
        .active_streams
        .lock()
        .map_err(|_| io::Error::other("active stream registry is unavailable"))?
        .insert(client.clone(), generation);

    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if !stream_is_current(state, &client, generation)? {
            return Ok(None);
        }
        if state
            .streams
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                (count < MAX_STREAMS).then_some(count + 1)
            })
            .is_ok()
        {
            return Ok(Some(StreamGuard {
                state: Arc::clone(state),
                client,
                generation,
            }));
        }
        if Instant::now() >= deadline {
            remove_stream_if_current(state, &client, generation)?;
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn stream_display(
    mut stream: TcpStream,
    index: usize,
    client: String,
    generation: u64,
    state: Arc<AppState>,
) -> io::Result<()> {
    let Some(_guard) = reserve_stream(&state, client.clone(), generation)? else {
        return write_response(&mut stream, 429, "text/plain", b"Stream superseded", &[]);
    };
    let display = displays()
        .map_err(io::Error::other)?
        .into_iter()
        .find(|d| d.index == index)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "unknown display"))?;
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=rdframe\r\nCache-Control: no-store, no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
    )?;
    let frame_time = Duration::from_millis(1000 / u64::from(state.config.fps));
    let mut capture_failures = 0;
    loop {
        if !stream_is_current(&state, &client, generation)? {
            return Ok(());
        }
        let started = Instant::now();
        let jpeg = match capture_jpeg(&display, state.config.max_width, state.config.jpeg_quality) {
            Ok(jpeg) => {
                capture_failures = 0;
                jpeg
            }
            Err(error) => {
                capture_failures += 1;
                if capture_failures >= 6 {
                    return Err(error);
                }
                thread::sleep(frame_time);
                continue;
            }
        };
        if !stream_is_current(&state, &client, generation)? {
            return Ok(());
        }
        write!(
            stream,
            "--rdframe\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
            jpeg.len()
        )?;
        stream.write_all(&jpeg)?;
        stream.write_all(b"\r\n")?;
        stream.flush()?;
        if let Some(remaining) = frame_time.checked_sub(started.elapsed()) {
            thread::sleep(remaining);
        }
    }
}

fn capture_jpeg(display: &DisplayInfo, max_width: u32, quality: u8) -> io::Result<Vec<u8>> {
    let source = CGDisplay::new(display.id).image().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "screen capture unavailable; grant Screen Recording permission",
        )
    })?;
    let out_width = display.pixel_width.min(max_width);
    let out_height = ((u64::from(display.pixel_height) * u64::from(out_width))
        / u64::from(display.pixel_width)) as u32;
    let stride = usize::try_from(out_width).unwrap_or(0).saturating_mul(4);
    let len = stride.saturating_mul(out_height as usize);
    if len == 0 || len > 128 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid display dimensions",
        ));
    }
    let mut rgba = vec![0_u8; len];
    let colorspace = CGColorSpace::create_device_rgb();
    let bitmap_info = (core_graphics::image::CGImageAlphaInfo::CGImageAlphaNoneSkipLast as u32)
        | (core_graphics::image::CGImageByteOrderInfo::CGImageByteOrder32Big as u32);
    let context = CGContext::create_bitmap_context(
        Some(rgba.as_mut_ptr().cast()),
        out_width as usize,
        out_height as usize,
        8,
        stride,
        &colorspace,
        bitmap_info,
    );
    context.draw_image(
        CGRect::new(
            &CGPoint::new(0.0, 0.0),
            &CGSize::new(f64::from(out_width), f64::from(out_height)),
        ),
        &source,
    );
    drop(context);
    let mut rgb = Vec::with_capacity(out_width as usize * out_height as usize * 3);
    for pixel in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&pixel[..3]);
    }
    let mut jpeg = Vec::with_capacity(rgb.len() / 8);
    JpegEncoder::new_with_quality(&mut jpeg, quality)
        .encode(&rgb, out_width, out_height, ExtendedColorType::Rgb8)
        .map_err(|e| io::Error::other(format!("JPEG encode failed: {e}")))?;
    Ok(jpeg)
}

fn handle_input(
    params: &HashMap<String, String>,
    state: &AppState,
    client: &str,
) -> Result<(), String> {
    let kind = params
        .get("kind")
        .map(String::as_str)
        .ok_or("missing input kind")?;
    match kind {
        "move" | "down" | "up" => {
            let display = selected_display(params)?;
            let x = unit_value(params.get("x"), "x")?;
            let y = unit_value(params.get("y"), "y")?;
            let point = CGPoint::new(
                display.x + x * display.width,
                display.y + y * display.height,
            );
            let mut input = state.input.lock().map_err(|_| "input state unavailable")?;
            input.last_point = Some(point);
            if kind == "down" {
                input.left_down_client = Some(client.to_owned());
            }
            let event_type = match kind {
                "down" => CGEventType::LeftMouseDown,
                "up" => CGEventType::LeftMouseUp,
                _ if input.left_down_client.as_deref() == Some(client) => {
                    CGEventType::LeftMouseDragged
                }
                _ => CGEventType::MouseMoved,
            };
            post_mouse(event_type, point, CGMouseButton::Left)?;
            if kind == "up" && input.left_down_client.as_deref() == Some(client) {
                input.left_down_client = None;
            }
        }
        "rightclick" => {
            let display = selected_display(params)?;
            let x = unit_value(params.get("x"), "x")?;
            let y = unit_value(params.get("y"), "y")?;
            let point = CGPoint::new(
                display.x + x * display.width,
                display.y + y * display.height,
            );
            post_mouse(CGEventType::RightMouseDown, point, CGMouseButton::Right)?;
            post_mouse(CGEventType::RightMouseUp, point, CGMouseButton::Right)?;
        }
        "scroll" => {
            let dy: i32 = params
                .get("dy")
                .ok_or("missing dy")?
                .parse()
                .map_err(|_| "invalid dy")?;
            let source = event_source()?;
            let event = CGEvent::new_scroll_event(
                source,
                ScrollEventUnit::PIXEL,
                1,
                -dy.clamp(-200, 200),
                0,
                0,
            )
            .map_err(|_| "cannot create scroll event")?;
            event.post(CGEventTapLocation::HID);
        }
        "text" => {
            let text = params.get("text").ok_or("missing text")?;
            if text.chars().count() > 256 {
                return Err("text is too long".to_owned());
            }
            if !unsafe { AXIsProcessTrusted() } {
                return Err("Grant Accessibility permission on the Mac".to_owned());
            }
            let source = event_source()?;
            for character in text.chars() {
                let (down, up) = text_key_events(&source, character)?;
                down.post(CGEventTapLocation::HID);
                up.post(CGEventTapLocation::HID);
                thread::sleep(Duration::from_millis(3));
            }
        }
        "key" => {
            let key = params.get("key").ok_or("missing key")?;
            let code = keycode(key).ok_or("unsupported key")?;
            let modifiers: u64 = params
                .get("modifiers")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let flags = modifier_flags(modifiers);
            for down in [true, false] {
                let event = CGEvent::new_keyboard_event(event_source()?, code, down)
                    .map_err(|_| "cannot create keyboard event")?;
                event.set_flags(flags);
                event.post(CGEventTapLocation::HID);
            }
        }
        _ => return Err("unsupported input kind".to_owned()),
    }
    Ok(())
}

fn revoke_client_control(state: &AppState, client: &str) -> io::Result<()> {
    state
        .control_clients
        .lock()
        .map_err(|_| io::Error::other("control client registry is unavailable"))?
        .remove(client);
    let release_point = {
        let mut input = state
            .input
            .lock()
            .map_err(|_| io::Error::other("input state is unavailable"))?;
        if input.left_down_client.as_deref() == Some(client) {
            input.left_down_client = None;
            input.last_point
        } else {
            None
        }
    };
    if let Some(point) = release_point {
        post_mouse(CGEventType::LeftMouseUp, point, CGMouseButton::Left)
            .map_err(io::Error::other)?;
    }
    Ok(())
}

fn grant_client_control(state: &AppState, client: &str) -> io::Result<bool> {
    let mut clients = state
        .control_clients
        .lock()
        .map_err(|_| io::Error::other("control client registry is unavailable"))?;
    if clients.len() >= MAX_CONTROL_CLIENTS && !clients.contains(client) {
        return Ok(false);
    }
    clients.insert(client.to_owned());
    Ok(true)
}

fn client_control_enabled(state: &AppState, client: &str) -> io::Result<bool> {
    let clients = state
        .control_clients
        .lock()
        .map_err(|_| io::Error::other("control client registry is unavailable"))?;
    Ok(clients.contains(client))
}

fn selected_display(params: &HashMap<String, String>) -> Result<DisplayInfo, String> {
    let index: usize = params
        .get("display")
        .ok_or("missing display")?
        .parse()
        .map_err(|_| "invalid display")?;
    displays()?
        .into_iter()
        .find(|d| d.index == index)
        .ok_or("unknown display".to_owned())
}

fn unit_value(value: Option<&String>, name: &str) -> Result<f64, String> {
    let value: f64 = value
        .ok_or_else(|| format!("missing {name}"))?
        .parse()
        .map_err(|_| format!("invalid {name}"))?;
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(format!("{name} must be between 0 and 1"));
    }
    Ok(value)
}

fn event_source() -> Result<CGEventSource, String> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| "cannot create input event source".to_owned())
}

fn text_key_events(source: &CGEventSource, character: char) -> Result<(CGEvent, CGEvent), String> {
    // Quartz keyboard events have a small Unicode payload. Keep surrogate pairs together.
    let mut units = [0; 2];
    let text = character.encode_utf16(&mut units);
    let make_event = |down| {
        let event = CGEvent::new_keyboard_event(source.clone(), 0, down)
            .map_err(|_| "cannot create text event".to_owned())?;
        event.set_flags(CGEventFlags::empty());
        event.set_string_from_utf16_unchecked(text);
        Ok::<_, String>(event)
    };
    Ok((make_event(true)?, make_event(false)?))
}

fn post_mouse(
    event_type: CGEventType,
    point: CGPoint,
    button: CGMouseButton,
) -> Result<(), String> {
    let event = CGEvent::new_mouse_event(event_source()?, event_type, point, button)
        .map_err(|_| "cannot create mouse event")?;
    event.post(CGEventTapLocation::HID);
    Ok(())
}

fn modifier_flags(value: u64) -> CGEventFlags {
    let mut flags = CGEventFlags::CGEventFlagNull;
    if value & 1 != 0 {
        flags |= CGEventFlags::CGEventFlagShift;
    }
    if value & 2 != 0 {
        flags |= CGEventFlags::CGEventFlagControl;
    }
    if value & 4 != 0 {
        flags |= CGEventFlags::CGEventFlagAlternate;
    }
    if value & 8 != 0 {
        flags |= CGEventFlags::CGEventFlagCommand;
    }
    flags
}

fn keycode(key: &str) -> Option<u16> {
    Some(match key {
        "Enter" => 0x24,
        "Tab" => 0x30,
        "Space" => 0x31,
        "Backspace" => 0x33,
        "Escape" => 0x35,
        "ArrowLeft" => 0x7B,
        "ArrowRight" => 0x7C,
        "ArrowDown" => 0x7D,
        "ArrowUp" => 0x7E,
        "Delete" => 0x75,
        _ => return None,
    })
}

fn form_decode(value: &str) -> HashMap<String, String> {
    value
        .split('&')
        .filter_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((percent_decode(name)?, percent_decode(value)?))
        })
        .collect()
}

fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => decoded.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                decoded.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            b'%' => return None,
            byte => decoded.push(byte),
        }
        i += 1;
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> Arc<AppState> {
        Arc::new(AppState {
            config: Config {
                bind: "127.0.0.1:6080".parse().unwrap(),
                token: Arc::from("test-token"),
                max_width: 1600,
                fps: 6,
                jpeg_quality: 68,
                view_only: false,
            },
            streams: AtomicUsize::new(0),
            active_streams: Mutex::new(HashMap::new()),
            control_clients: Mutex::new(HashSet::new()),
            input: Mutex::new(InputState::default()),
        })
    }

    #[test]
    fn private_addresses_only() {
        assert!(is_private("127.0.0.1".parse().unwrap()));
        assert!(is_private("192.168.1.224".parse().unwrap()));
        assert!(is_private("10.8.0.2".parse().unwrap()));
        assert!(!is_private("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn form_values_are_decoded() {
        let values = form_decode("kind=text&text=hello%20world%21");
        assert_eq!(values.get("text").map(String::as_str), Some("hello world!"));
    }

    #[test]
    fn token_comparison_checks_length_and_content() {
        assert!(constant_time_eq(b"same", b"same"));
        assert!(!constant_time_eq(b"same", b"different"));
        assert!(!constant_time_eq(b"same", b"sam"));
    }

    #[test]
    fn stream_client_ids_are_bounded_and_plain_ascii() {
        assert!(valid_stream_client("9a4dc5e0-13b8-4f77"));
        assert!(!valid_stream_client("short"));
        assert!(!valid_stream_client("not/a/client"));
        assert!(!valid_stream_client(&"a".repeat(65)));
    }

    #[test]
    fn superseded_stream_cannot_remove_its_replacement() {
        let state = test_state();
        let first = reserve_stream(&state, "browser-1".to_owned(), 1)
            .unwrap()
            .unwrap();
        let second = reserve_stream(&state, "browser-1".to_owned(), 2)
            .unwrap()
            .unwrap();

        assert!(!stream_is_current(&state, "browser-1", 1).unwrap());
        assert!(stream_is_current(&state, "browser-1", 2).unwrap());
        drop(first);
        assert!(stream_is_current(&state, "browser-1", 2).unwrap());
        drop(second);
        assert!(!stream_is_current(&state, "browser-1", 2).unwrap());
        assert_eq!(state.streams.load(Ordering::Acquire), 0);
    }

    #[test]
    fn browser_control_is_opt_in_and_revocable() {
        let state = test_state();
        assert!(!client_control_enabled(&state, "browser-1").unwrap());
        assert!(grant_client_control(&state, "browser-1").unwrap());
        assert!(client_control_enabled(&state, "browser-1").unwrap());
        revoke_client_control(&state, "browser-1").unwrap();
        assert!(!client_control_enabled(&state, "browser-1").unwrap());
    }
}
