//! flh-model-proxy — proxy model lokal ala-OpenCode untuk semua coding agent.
//!
//! Satu endpoint OpenAI-compatible di loopback yang menggabungkan katalog
//! banyak upstream (auto-detect probe `/models` + cache 60s), dengan
//! round-robin + auto-fallback saat gagal transport/lag (5xx/429/timeout).
//! Std-only (tanpa dependensi): upstream `http://` saja — HTTPS butuh
//! keputusan dependensi TLS di fase lanjutan (lihat
//! `docs/plans/MODEL-PROXY-OPENCODE-PLAN.md`).
//!
//! Nilai API key dibaca dari env upstream, tidak pernah dicetak/dilog.

#![forbid(unsafe_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct UpstreamConfig {
    pub name: String,
    pub base_url: String,
    pub api_key_env: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ProxyConfig {
    pub listen: String,
    pub timeout_ms: u64,
    pub upstreams: Vec<UpstreamConfig>,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:20129".to_string(),
            timeout_ms: 20_000,
            upstreams: vec![UpstreamConfig {
                name: "9router".to_string(),
                base_url: "http://127.0.0.1:20128/v1".to_string(),
                api_key_env: Some("NINE_ROUTER_API_KEY".to_string()),
            }],
        }
    }
}

/// Ambil nilai string JSON untuk key tertentu (parser minimal format kita sendiri).
fn find_str_field(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let start = text.find(&pat)? + pat.len();
    let rest = &text[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let quoted = after.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = quoted.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

fn find_u64_field(text: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{key}\"");
    let start = text.find(&pat)? + pat.len();
    let rest = &text[start..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Parse config JSON sederhana kita sendiri (field datar per upstream).
pub fn parse_config_text(text: &str) -> ProxyConfig {
    let mut cfg = ProxyConfig::default();
    if let Some(listen) = find_str_field(text, "listen") {
        cfg.listen = listen;
    }
    if let Some(ms) = find_u64_field(text, "timeout_ms") {
        cfg.timeout_ms = ms.max(1);
    }
    if let Some(arr_start) = text.find("\"upstreams\"") {
        let arr = &text[arr_start..];
        let bytes = arr.as_bytes();
        let mut ups: Vec<UpstreamConfig> = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                let mut depth = 0i32;
                let start = i;
                let mut end: Option<usize> = None;
                while i < bytes.len() {
                    match bytes[i] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(i);
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                if let Some(e) = end {
                    let seg = &arr[start..=e];
                    if let (Some(name), Some(base)) = (
                        find_str_field(seg, "name"),
                        find_str_field(seg, "baseUrl").or_else(|| find_str_field(seg, "base_url")),
                    ) {
                        ups.push(UpstreamConfig {
                            name,
                            base_url: base,
                            api_key_env: find_str_field(seg, "apiKeyEnv")
                                .or_else(|| find_str_field(seg, "api_key_env")),
                        });
                    }
                }
            }
            i += 1;
        }
        if !ups.is_empty() {
            cfg.upstreams = ups;
        }
    }
    cfg
}

/// Parse `http://host[:port][/prefix]` → (hostport, prefix). HTTPS → None (std-only).
pub fn parse_http_url(base: &str) -> Option<(String, String)> {
    let rest = base.strip_prefix("http://")?;
    let (hostport, prefix) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
        None => (rest, ""),
    };
    if hostport.is_empty() {
        return None;
    }
    let default_port = if hostport.contains(':') {
        hostport.to_string()
    } else {
        format!("{hostport}:80")
    };
    Some((default_port, prefix.to_string()))
}

/// Decode bodies transfer-encoding chunked.
pub fn dechunk(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        let line_end = match find_subslice(&data[i..], b"\r\n") {
            Some(p) => i + p,
            None => break,
        };
        let size_str = String::from_utf8_lossy(&data[i..line_end]);
        let size_str = size_str.split(';').next().unwrap_or("").trim();
        let size = match usize::from_str_radix(size_str, 16) {
            Ok(s) => s,
            Err(_) => break,
        };
        let body_start = line_end + 2;
        if size == 0 {
            break;
        }
        let body_end = (body_start + size).min(data.len());
        out.extend_from_slice(&data[body_start..body_end]);
        i = body_end + 2;
    }
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Ekstrak semua nilai `"id"` string dari JSON katalog (urutan tampil, dedupe).
pub fn extract_model_ids(json: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = json;
    while let Some(pos) = rest.find("\"id\"") {
        let after = &rest[pos + 4..];
        let Some(colon) = after.find(':') else { break };
        let after_colon = after[colon + 1..].trim_start();
        let Some(quoted) = after_colon.strip_prefix('"') else {
            rest = after;
            continue;
        };
        let Some(end) = quoted.find('"') else { break };
        let id = &quoted[..end];
        if !out.iter().any(|x| x == id) {
            out.push(id.to_string());
        }
        rest = &quoted[end + 1..];
    }
    out
}

/// Gabung katalog beberapa upstream dengan dedupe global (urutan pertama menang).
pub fn merge_model_ids(per_upstream: &[Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for ids in per_upstream {
        for id in ids {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
    }
    out
}

/// Urutan percobaan round-robin mulai dari `start` (mod len).
pub fn rotate_order(len: usize, start: usize) -> Vec<usize> {
    if len == 0 {
        return Vec::new();
    }
    let s = start % len;
    (0..len).map(|i| (s + i) % len).collect()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

struct Runtime {
    cfg: UpstreamConfig,
    api_key: Option<String>,
    fails: Mutex<u32>,
    ewma_ms: Mutex<u64>,
}

impl Runtime {
    fn record_ok(&self, ms: u64) {
        *self.fails.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        let mut ewma = self.ewma_ms.lock().unwrap_or_else(|e| e.into_inner());
        *ewma = if *ewma == 0 { ms } else { (*ewma * 3 + ms) / 4 };
    }
    fn record_fail(&self) {
        let mut f = self.fails.lock().unwrap_or_else(|e| e.into_inner());
        *f = f.saturating_add(1);
    }
    fn fails(&self) -> u32 {
        *self.fails.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn ewma_ms(&self) -> u64 {
        *self.ewma_ms.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct Proxy {
    cfg: ProxyConfig,
    runtimes: Vec<Runtime>,
    counter: AtomicUsize,
    catalog: Mutex<Option<(Instant, Vec<String>)>>,
    token: Option<String>,
}

impl Proxy {
    pub fn new(cfg: ProxyConfig) -> Self {
        let runtimes = cfg
            .upstreams
            .iter()
            .map(|u| Runtime {
                cfg: u.clone(),
                api_key: u
                    .api_key_env
                    .as_ref()
                    .and_then(|env| std::env::var(env).ok())
                    .filter(|v| !v.is_empty()),
                fails: Mutex::new(0),
                ewma_ms: Mutex::new(0),
            })
            .collect();
        Self {
            cfg,
            runtimes,
            counter: AtomicUsize::new(0),
            catalog: Mutex::new(None),
            token: std::env::var("MODEL_PROXY_TOKEN")
                .ok()
                .filter(|v| !v.is_empty()),
        }
    }

    fn http_request(
        up: &Runtime,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        timeout: Duration,
    ) -> Result<(u16, Vec<u8>, String), String> {
        let (hostport, prefix) = parse_http_url(&up.cfg.base_url)
            .ok_or_else(|| "unsupported upstream url".to_string())?;
        let addr = hostport
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or_else(|| "dns empty".to_string())?;
        let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
        stream.set_read_timeout(Some(timeout)).ok();
        stream.set_write_timeout(Some(timeout)).ok();
        let mut req = format!(
            "{method} {prefix}{path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n"
        );
        if let Some(key) = &up.api_key {
            req.push_str(&format!("Authorization: Bearer {key}\r\n"));
        }
        if let Some(b) = body {
            req.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                b.len()
            ));
        }
        req.push_str("\r\n");
        stream
            .write_all(req.as_bytes())
            .map_err(|e| e.to_string())?;
        if let Some(b) = body {
            stream.write_all(b).map_err(|e| e.to_string())?;
        }
        let mut raw: Vec<u8> = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    raw.extend_from_slice(&buf[..n]);
                    if raw.len() > 16_000_000 {
                        return Err("response too large".to_string());
                    }
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let header_end =
            find_subslice(&raw, b"\r\n\r\n").ok_or_else(|| "bad response".to_string())?;
        let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
        let mut lines = head.lines();
        let status_line = lines.next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "bad status".to_string())?;
        let mut content_type = "application/json".to_string();
        let mut chunked = false;
        for line in lines {
            let lower = line.to_ascii_lowercase();
            if let Some(v) = lower.strip_prefix("content-type:") {
                content_type = v.trim().to_string();
            }
            if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
                chunked = true;
            }
        }
        let body_bytes = &raw[header_end + 4..];
        let decoded = if chunked {
            dechunk(body_bytes)
        } else {
            body_bytes.to_vec()
        };
        Ok((status, decoded, content_type))
    }

    fn probe_catalog(&self) -> Vec<String> {
        let timeout = Duration::from_millis(5_000);
        let mut per: Vec<Vec<String>> = Vec::new();
        for up in &self.runtimes {
            let started = Instant::now();
            match Self::http_request(up, "GET", "/models", None, timeout) {
                Ok((200, body, _)) => {
                    up.record_ok(started.elapsed().as_millis() as u64);
                    per.push(extract_model_ids(&String::from_utf8_lossy(&body)));
                }
                _ => {
                    up.record_fail();
                    per.push(Vec::new());
                }
            }
        }
        merge_model_ids(&per)
    }

    pub fn catalog(&self) -> Vec<String> {
        {
            let cache = self.catalog.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, ids)) = &*cache {
                if at.elapsed() < Duration::from_secs(60) {
                    return ids.clone();
                }
            }
        }
        let ids = self.probe_catalog();
        *self.catalog.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((Instant::now(), ids.clone()));
        ids
    }

    pub fn forward(&self, path: &str, body: &[u8]) -> (u16, Vec<u8>, String) {
        let n = self.runtimes.len();
        if n == 0 {
            return (
                502,
                br#"{"error":{"message":"no upstream configured"}}"#.to_vec(),
                "application/json".to_string(),
            );
        }
        let start = self.counter.fetch_add(1, Ordering::Relaxed);
        let order = rotate_order(n, start);
        let healthy: Vec<usize> = order
            .iter()
            .copied()
            .filter(|i| self.runtimes[*i].fails() < 3)
            .collect();
        let candidates = if healthy.is_empty() { order } else { healthy };
        let timeout = Duration::from_millis(self.cfg.timeout_ms.max(1));
        let mut last_status_body: Option<(u16, Vec<u8>, String)> = None;
        for idx in candidates {
            let up = &self.runtimes[idx];
            let started = Instant::now();
            match Self::http_request(up, "POST", path, Some(body), timeout) {
                Ok((status, resp, ct)) => {
                    if status >= 500 || status == 429 {
                        up.record_fail();
                        last_status_body = Some((status, resp, ct));
                        continue;
                    }
                    up.record_ok(started.elapsed().as_millis() as u64);
                    return (status, resp, ct);
                }
                Err(_) => {
                    up.record_fail();
                    continue;
                }
            }
        }
        match last_status_body {
            Some(x) => x,
            None => (
                502,
                br#"{"error":{"message":"all upstreams unavailable"}}"#.to_vec(),
                "application/json".to_string(),
            ),
        }
    }

    fn health_body(&self) -> Vec<u8> {
        let mut s = String::from("{\"status\":\"ok\",\"upstreams\":[");
        for (i, up) in self.runtimes.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"name\":\"{}\",\"fails\":{},\"latency_ms\":{}}}",
                json_escape(&up.cfg.name),
                up.fails(),
                up.ewma_ms()
            ));
        }
        s.push_str("]}");
        s.into_bytes()
    }

    fn status_page(&self) -> Vec<u8> {
        let mut s = String::from("FLH Model Proxy (paper/local)\n\nUpstreams:\n");
        for up in &self.runtimes {
            s.push_str(&format!(
                "- {} base={} fails={} latency_ms={}\n",
                up.cfg.name,
                up.cfg.base_url,
                up.fails(),
                up.ewma_ms()
            ));
        }
        let ids = self
            .catalog
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(_, ids)| ids.clone())
            .unwrap_or_default();
        s.push_str(&format!("\nCatalog cached models: {}\n", ids.len()));
        for id in ids.iter().take(20) {
            s.push_str(&format!("- {id}\n"));
        }
        s.into_bytes()
    }

    fn authorized(&self, headers: &[(String, String)]) -> bool {
        match &self.token {
            None => true,
            Some(tok) => headers
                .iter()
                .any(|(k, v)| k == "authorization" && v.trim() == format!("Bearer {tok}")),
        }
    }
}

fn write_response(stream: &mut TcpStream, status: u16, ctype: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        413 => "Payload Too Large",
        502 => "Bad Gateway",
        _ => "Status",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_conn(mut stream: TcpStream, proxy: Arc<Proxy>) {
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    let read_half = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut reader = BufReader::new(read_half);
    let mut request_line = String::new();
    match reader.read_line(&mut request_line) {
        Ok(0) | Err(_) => return,
        Ok(_) => {}
    }
    if request_line.len() > 8192 {
        write_response(
            &mut stream,
            400,
            "application/json",
            br#"{"error":{"message":"bad request"}}"#,
        );
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
            headers.push((key, val));
        }
        if headers.len() > 100 {
            break;
        }
    }
    if content_length > 16_000_000 {
        write_response(
            &mut stream,
            413,
            "application/json",
            br#"{"error":{"message":"payload too large"}}"#,
        );
        return;
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }
    let route = path.split('?').next().unwrap_or("");
    match (method.as_str(), route) {
        ("GET", "/health") => {
            write_response(&mut stream, 200, "application/json", &proxy.health_body());
        }
        ("GET", "/") => {
            write_response(
                &mut stream,
                200,
                "text/plain; charset=utf-8",
                &proxy.status_page(),
            );
        }
        ("GET", "/v1/models") => {
            if !proxy.authorized(&headers) {
                write_response(
                    &mut stream,
                    401,
                    "application/json",
                    br#"{"error":{"message":"unauthorized"}}"#,
                );
                return;
            }
            let ids = proxy.catalog();
            let mut s = String::from("{\"object\":\"list\",\"data\":[");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"id\":\"{}\",\"object\":\"model\"}}",
                    json_escape(id)
                ));
            }
            s.push_str("]}");
            write_response(&mut stream, 200, "application/json", s.as_bytes());
        }
        ("POST", "/v1/chat/completions") | ("POST", "/v1/completions") => {
            if !proxy.authorized(&headers) {
                write_response(
                    &mut stream,
                    401,
                    "application/json",
                    br#"{"error":{"message":"unauthorized"}}"#,
                );
                return;
            }
            let (status, resp, ct) = proxy.forward(route, &body);
            write_response(&mut stream, status, &ct, &resp);
        }
        _ => {
            write_response(
                &mut stream,
                404,
                "application/json",
                br#"{"error":{"message":"not found"}}"#,
            );
        }
    }
}

fn main() {
    let cfg_path = std::env::var("MODEL_PROXY_CONFIG").ok();
    let cfg = match cfg_path {
        Some(p) => match std::fs::read_to_string(&p) {
            Ok(text) => parse_config_text(&text),
            Err(e) => {
                eprintln!("model-proxy: config tidak terbaca ({e}), memakai default");
                ProxyConfig::default()
            }
        },
        None => {
            if std::path::Path::new("model-proxy.json").exists() {
                match std::fs::read_to_string("model-proxy.json") {
                    Ok(text) => parse_config_text(&text),
                    Err(_) => ProxyConfig::default(),
                }
            } else {
                ProxyConfig::default()
            }
        }
    };
    let listen = cfg.listen.clone();
    let names: Vec<String> = cfg.upstreams.iter().map(|u| u.name.clone()).collect();
    let proxy = Arc::new(Proxy::new(cfg));
    let listener = TcpListener::bind(&listen).expect("bind listen");
    println!(
        "flh-model-proxy listening on {listen} upstreams={}",
        names.join(",")
    );
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let p = Arc::clone(&proxy);
                std::thread::spawn(move || handle_conn(s, p));
            }
            Err(_) => continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_url_and_dechunk() {
        assert_eq!(
            parse_http_url("http://127.0.0.1:20128/v1").expect("ok"),
            ("127.0.0.1:20128".to_string(), "/v1".to_string())
        );
        assert_eq!(
            parse_http_url("http://localhost/v1").expect("ok").0,
            "localhost:80".to_string()
        );
        assert!(parse_http_url("https://api.example.com/v1").is_none());
        assert_eq!(
            dechunk(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n"),
            b"Wikipedia".to_vec()
        );
    }

    #[test]
    fn catalog_extract_merge_and_rotate() {
        let a = extract_model_ids(r#"{"data":[{"id":"m1"},{"id":"m2"},{"id":"m1"}]}"#);
        assert_eq!(a, vec!["m1".to_string(), "m2".to_string()]);
        let merged = merge_model_ids(&[a, vec!["m2".to_string(), "m3".to_string()]]);
        assert_eq!(
            merged,
            vec!["m1".to_string(), "m2".to_string(), "m3".to_string()]
        );
        assert_eq!(rotate_order(4, 1), vec![1, 2, 3, 0]);
        assert_eq!(rotate_order(4, 6), vec![2, 3, 0, 1]);
        assert!(rotate_order(0, 3).is_empty());
    }

    #[test]
    fn config_parse_and_defaults() {
        let text = r#"{"listen":"127.0.0.1:20129","timeout_ms":5000,"upstreams":[{"name":"a","baseUrl":"http://127.0.0.1:1/v1","apiKeyEnv":"KEY_A"},{"name":"b","base_url":"http://127.0.0.1:2/v1"}]}"#;
        let cfg = parse_config_text(text);
        assert_eq!(cfg.listen, "127.0.0.1:20129");
        assert_eq!(cfg.timeout_ms, 5000);
        assert_eq!(cfg.upstreams.len(), 2);
        assert_eq!(cfg.upstreams[0].api_key_env.as_deref(), Some("KEY_A"));
        let dflt = parse_config_text("");
        assert_eq!(dflt.upstreams.len(), 1);
        assert_eq!(dflt.upstreams[0].name, "9router");
    }
}
