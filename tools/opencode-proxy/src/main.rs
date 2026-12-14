//! flh-opencode-proxy — bungkus OpenCode CLI sebagai endpoint OpenAI-compatible.
//!
//! Request `/v1/chat/completions` dari coding agent lain diterjemahkan menjadi
//! satu prompt lalu didelegasikan ke `opencode run -m <provider/model>`
//! (tanpa `--auto`, `--pure`, dir kerja tmp kosong), sehingga model-model
//! yang terkonfigurasi di OpenCode dapat dipakai agent lain. Katalog dari
//! config OpenCode + cache katalog lokalnya (auto-detect, cache 60s).
//! Fallback model `:free` berikutnya secara round-robin bila percobaan gagal.
//! Std-only, loopback saja, tanpa dependensi eksternal. Nilai kredensial
//! upstream tidak pernah dicetuskan ke output/log mana pun oleh kode ini
//! (dikelola OpenCode CLI sendiri).

#![forbid(unsafe_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------- JSON string helpers (parser minimal format kita sendiri) ----------

fn decode_json_string_inner(s: &str) -> Option<(String, usize)> {
    // s dimulai tepat setelah quote pembuka. Mengembalikan (decoded, bytes_consumed_incl_quote_akhir).
    let mut out = String::new();
    let mut esc = false;
    for (i, c) in s.char_indices() {
        if esc {
            match c {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let hex: String = s[i + 1..].chars().take(4).collect();
                    let v = u32::from_str_radix(&hex, 16).unwrap_or(0xFFFD);
                    out.push(char::from_u32(v).unwrap_or('\u{FFFD}'));
                    // loncat manual ditangani dengan mengembalikan lewat jalur khusus di bawah
                    return finish_unicode(s, i, out);
                }
                _ => out.push(c),
            }
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '"' => return Some((out, i + 1)),
            c => out.push(c),
        }
    }
    None
}

fn finish_unicode(s: &str, esc_pos: usize, mut out: String) -> Option<(String, usize)> {
    // esc_pos = posisi 'u'; heksadesimal 4 digit dimulai esc_pos+1.
    let mut consumed = esc_pos + 5; // 'u' + 4 hex (posisi relatif ok karena hex ascii)
    let mut rest = &s[consumed..];
    // Lanjut scan normal dari rest.
    let mut esc = false;
    for c in rest.chars() {
        if esc {
            match c {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                _ => out.push(c),
            }
            esc = false;
            consumed += c.len_utf8();
            continue;
        }
        match c {
            '\\' => {
                esc = true;
                consumed += 1;
            }
            '"' => return Some((out, consumed + 1)),
            c => {
                out.push(c);
                consumed += c.len_utf8();
            }
        }
    }
    let _ = &mut rest;
    None
}

/// Cari `"key"` mulai `from`, lalu `:` lalu string JSON. -> (decoded, index_sesudah_quote).
fn find_key_string(text: &str, key: &str, from: usize) -> Option<(String, usize)> {
    let pat = format!("\"{key}\"");
    let mut search_from = from;
    loop {
        let pos = text[search_from..].find(&pat)? + search_from;
        let after = &text[pos + pat.len()..];
        let colon = after.find(':')?;
        let val_start = pos + pat.len() + colon + 1;
        let seg = &text[val_start..];
        let trimmed = seg.trim_start();
        let lead = seg.len() - trimmed.len();
        // Bukan nilai string (mis. `"type":"text"` saat mencari key `text`):
        // lanjut cari kemunculan berikutnya.
        let Some(inner) = trimmed.strip_prefix('"') else {
            search_from = pos + pat.len();
            continue;
        };
        let (decoded, used) = decode_json_string_inner(inner)?;
        return Some((decoded, val_start + lead + 1 + used));
    }
}

fn find_key_u64(text: &str, key: &str, from: usize) -> Option<u64> {
    let pat = format!("\"{key}\"");
    let pos = text[from..].find(&pat)? + from;
    let after = &text[pos + pat.len()..];
    let colon = after.find(':')?;
    let seg = after[colon + 1..].trim_start();
    let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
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

// ---------- JSON object helpers untuk katalog ----------

/// Irisan objek seimbang mulai `open_idx` (harus '{'). Mengembalikan (slice, index_setelah_'}').
fn balanced_object(text: &str, open_idx: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(open_idx) != Some(&b'{') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else {
            match b {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((text[open_idx..=i].to_string(), i + 1));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn child_object(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let pos = obj.find(&pat)?;
    let after = &obj[pos + pat.len()..];
    let colon = after.find(':')?;
    let brace_rel = after[colon..].find('{')?;
    let brace_abs = pos + pat.len() + colon + brace_rel;
    balanced_object(obj, brace_abs).map(|(s, _)| s)
}

/// Kunci-kunci pada kedalaman pertama objek (setelah '{' terluar).
fn top_level_keys(obj: &str) -> Vec<String> {
    let bytes = obj.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            // parse string token
            let start = i + 1;
            let mut j = start;
            let mut esc = false;
            while j < bytes.len() {
                let c = bytes[j];
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'"' {
                    break;
                }
                j += 1;
            }
            if depth == 1 {
                let mut k = j + 1;
                while k < bytes.len() && (bytes[k] as char).is_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b':' {
                    if let Some((decoded, _)) = decode_json_string_inner(&obj[start..]) {
                        out.push(decoded);
                    }
                }
            }
            i = j + 1;
            continue;
        }
        match b {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    out
}

/// Daftar `provider/model` dari teks config OpenCode (atau cache katalog).
/// Bila `only_providers` non-kosong, hanya provider tersebut yang diambil.
pub fn catalog_from_config_text(text: &str, only_providers: &[String]) -> Vec<String> {
    match child_object(text, "provider") {
        Some(providers) => catalog_from_providers_obj(&providers, only_providers),
        None => Vec::new(),
    }
}

/// Katalog dari objek providers langsung (bentuk cache `models.json`:
/// kunci-kunci teratas adalah provider itu sendiri).
pub fn catalog_from_providers_obj(providers: &str, only_providers: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for pid in top_level_keys(&providers) {
        if !only_providers.is_empty() && !only_providers.contains(&pid) {
            continue;
        }
        let Some(pobj) = child_object(&providers, &pid) else {
            continue;
        };
        let Some(models) = child_object(&pobj, "models") else {
            continue;
        };
        for mid in top_level_keys(&models) {
            let full = format!("{pid}/{mid}");
            if !out.contains(&full) {
                out.push(full);
            }
        }
    }
    out
}

fn configured_provider_ids(config_text: &str) -> Vec<String> {
    match child_object(config_text, "provider") {
        Some(p) => top_level_keys(&p),
        None => Vec::new(),
    }
}

// ---------- Pesan chat -> prompt ----------

pub fn extract_messages(body: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut from = 0usize;
    loop {
        let Some((role, after_role)) = find_key_string(body, "role", from) else {
            break;
        };
        let seg_end = body[after_role..]
            .find("\"role\"")
            .map(|p| after_role + p)
            .unwrap_or(body.len());
        let seg = &body[after_role..seg_end];
        let content = extract_content_field(seg);
        out.push((role, content));
        if seg_end >= body.len() {
            break;
        }
        from = seg_end;
    }
    out
}

fn extract_content_field(seg: &str) -> String {
    let Some(pos) = seg.find("\"content\"") else {
        return String::new();
    };
    let after = &seg[pos + "\"content\"".len()..];
    let Some(colon) = after.find(':') else {
        return String::new();
    };
    let val = after[colon + 1..].trim_start();
    if let Some(inner) = val.strip_prefix('"') {
        return decode_json_string_inner(inner)
            .map(|(s, _)| s)
            .unwrap_or_default();
    }
    if val.starts_with('[') {
        // Kumpulkan semua field "text" dalam array konten.
        let mut parts: Vec<String> = Vec::new();
        let mut cur = val;
        while let Some((t, used)) = find_key_string(cur, "text", 0) {
            parts.push(t);
            cur = &cur[used..];
            if cur.is_empty() {
                break;
            }
        }
        return parts.join(" ");
    }
    String::new()
}

pub fn build_prompt(messages: &[(String, String)]) -> String {
    let mut prompt = String::new();
    for (role, content) in messages {
        if !prompt.is_empty() {
            prompt.push_str("\n\n");
        }
        prompt.push_str(&format!("{role}: {content}"));
    }
    if prompt.chars().count() > 24_000 {
        let truncated: String = prompt.chars().take(24_000).collect();
        prompt = format!("{truncated}\n\n[prompt truncated by proxy]");
    }
    prompt
}

// ---------- Parse output `opencode run --format json` ----------

pub struct ParsedOutput {
    pub answer: String,
    pub error: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

pub fn parse_opencode_output(stdout: &str) -> ParsedOutput {
    let mut answer = String::new();
    let mut error: Option<String> = None;
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.contains("\"type\":\"text\"") {
            if let Some((t, _)) = find_key_string(line, "text", 0) {
                if !t.is_empty() {
                    answer.push_str(&t);
                }
            }
        } else if line.contains("\"type\":\"error\"") {
            if error.is_none() {
                if let Some((m, _)) = find_key_string(line, "message", 0) {
                    error = Some(m.chars().take(300).collect());
                }
            }
        } else if line.contains("\"type\":\"step_finish\"") {
            if let Some(tpos) = line.find("\"tokens\"") {
                input_tokens = find_key_u64(line, "input", tpos).unwrap_or(0);
                output_tokens = find_key_u64(line, "output", tpos).unwrap_or(0);
            }
        }
    }
    ParsedOutput {
        answer,
        error,
        input_tokens,
        output_tokens,
    }
}

/// Kandidat fallback: model `:free` terrotasi, bukan yang diminta, maks 2.
pub fn fallback_candidates(catalog: &[String], requested: &str, start: usize) -> Vec<String> {
    let free: Vec<String> = catalog
        .iter()
        .filter(|id| id.contains(":free"))
        .filter(|id| *id != requested)
        .cloned()
        .collect();
    if free.is_empty() {
        return Vec::new();
    }
    let s = start % free.len();
    let mut out: Vec<String> = (0..free.len())
        .map(|i| free[(s + i) % free.len()].clone())
        .collect();
    out.truncate(2);
    out
}

// ---------- Eksekusi subprocess dengan timeout ----------

fn capture_with_timeout(
    bin: &str,
    args: &[String],
    cwd: Option<&std::path::Path>,
    timeout: Duration,
) -> Result<(bool, String), String> {
    let mut cmd = std::process::Command::new(bin);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut stdout_pipe = child.stdout.take();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel2 = Arc::clone(&cancel);
    let (tx, rx) = mpsc::channel::<(bool, String)>();
    std::thread::spawn(move || {
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => {
                    if cancel2.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        break child.wait().unwrap_or_else(|_| {
                            // status sintetis gagal dibaca; perlakukan sebagai.exit gagal
                            std::process::exit(1)
                        });
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break child.wait().unwrap_or_else(|_| std::process::exit(1)),
            }
        };
        let mut text = String::new();
        if let Some(mut pipe) = stdout_pipe.take() {
            let _ = pipe.read_to_string(&mut text);
        }
        let _ = tx.send((status.success(), text));
    });
    match rx.recv_timeout(timeout) {
        Ok(x) => Ok(x),
        Err(_) => {
            cancel.store(true, Ordering::Relaxed);
            Err("timeout".to_string())
        }
    }
}

// ---------- Proxy ----------

pub struct Proxy {
    bin: String,
    timeout: Duration,
    token: Option<String>,
    counter: AtomicUsize,
    catalog_cache: Mutex<Option<(Instant, Vec<String>)>>,
    version_cache: Mutex<Option<String>>,
    tmp_root: std::path::PathBuf,
    oc_config: std::path::PathBuf,
    oc_cache: std::path::PathBuf,
}

impl Proxy {
    pub fn new() -> Self {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
        Self {
            bin: std::env::var("OPENCODE_BIN").unwrap_or_else(|_| "opencode".to_string()),
            timeout: Duration::from_millis(
                std::env::var("OPENCODE_PROXY_TIMEOUT_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(120_000)
                    .max(1000),
            ),
            token: std::env::var("OPENCODE_PROXY_TOKEN")
                .ok()
                .filter(|v| !v.is_empty()),
            counter: AtomicUsize::new(0),
            catalog_cache: Mutex::new(None),
            version_cache: Mutex::new(None),
            tmp_root: std::env::var("OPENCODE_PROXY_TMP")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|_| std::env::temp_dir().join("oc-proxy-runs")),
            oc_config: std::env::var("OPENCODE_CONFIG")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|_| {
                    std::path::Path::new(&home).join(".config/opencode/opencode.json")
                }),
            oc_cache: std::path::Path::new(&home).join(".cache/opencode/models.json"),
        }
    }

    pub fn version(&self) -> String {
        {
            let cache = self.version_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(v) = &*cache {
                return v.clone();
            }
        }
        let v = capture_with_timeout(
            &self.bin,
            &["--version".to_string()],
            None,
            Duration::from_secs(10),
        )
        .map(|(_, out)| out.trim().lines().next().unwrap_or("").to_string())
        .unwrap_or_else(|_| "unavailable".to_string());
        *self.version_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.clone());
        v
    }

    pub fn catalog(&self) -> Vec<String> {
        {
            let cache = self.catalog_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, ids)) = &*cache {
                if at.elapsed() < Duration::from_secs(60) {
                    return ids.clone();
                }
            }
        }
        let cfg_text = std::fs::read_to_string(&self.oc_config).unwrap_or_default();
        let configured_providers = configured_provider_ids(&cfg_text);
        let mut ids = catalog_from_config_text(&cfg_text, &[]);
        if let Ok(cache_text) = std::fs::read_to_string(&self.oc_cache) {
            let extra = if configured_providers.is_empty() {
                catalog_from_providers_obj(&cache_text, &[])
            } else {
                catalog_from_providers_obj(&cache_text, &configured_providers)
            };
            for id in extra {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids.truncate(1000);
        *self.catalog_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((Instant::now(), ids.clone()));
        ids
    }

    fn delegate(&self, model: &str, prompt: &str) -> Result<ParsedOutput, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let run_dir = self
            .tmp_root
            .join(format!("run-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;
        let args: Vec<String> = vec![
            "run".to_string(),
            "--pure".to_string(),
            "--format".to_string(),
            "json".to_string(),
            "--dir".to_string(),
            run_dir.to_string_lossy().to_string(),
            "-m".to_string(),
            model.to_string(),
            prompt.to_string(),
        ];
        let result = capture_with_timeout(&self.bin, &args, None, self.timeout);
        let _ = std::fs::remove_dir_all(&run_dir);
        let (success, out) = result?;
        let parsed = parse_opencode_output(&out);
        if parsed.answer.is_empty() {
            let msg = parsed
                .error
                .clone()
                .unwrap_or_else(|| format!("opencode run gagal (exit success={success})"));
            return Err(msg);
        }
        Ok(parsed)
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
            let body = format!(
                "{{\"status\":\"ok\",\"opencode\":\"{}\",\"catalog_models\":{}}}",
                json_escape(&proxy.version()),
                proxy.catalog().len()
            );
            write_response(&mut stream, 200, "application/json", body.as_bytes());
        }
        ("GET", "/") => {
            let ids = proxy.catalog();
            let free = ids.iter().filter(|i| i.contains(":free")).count();
            let mut s = format!(
                "OpenCode Proxy (delegate: opencode run)\nversion: {}\ncatalog: {} models ({} free :free)\n\n",
                proxy.version(),
                ids.len(),
                free
            );
            for id in ids.iter().take(20) {
                s.push_str(&format!("- {id}\n"));
            }
            write_response(&mut stream, 200, "text/plain; charset=utf-8", s.as_bytes());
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
                    "{{\"id\":\"{}\",\"object\":\"model\",\"owned_by\":\"opencode\"}}",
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
            let body_text = String::from_utf8_lossy(&body).to_string();
            let messages = extract_messages(&body_text);
            if messages.is_empty() {
                write_response(
                    &mut stream,
                    400,
                    "application/json",
                    br#"{"error":{"message":"messages kosong/tidak terbaca"}}"#,
                );
                return;
            }
            let prompt = build_prompt(&messages);
            let catalog = proxy.catalog();
            let requested = find_key_string(&body_text, "model", 0)
                .map(|(m, _)| m)
                .filter(|m| catalog.contains(m))
                .unwrap_or_else(|| {
                    catalog
                        .iter()
                        .find(|id| id.contains(":free"))
                        .cloned()
                        .unwrap_or_else(|| "9router/combo".to_string())
                });
            let start = proxy.counter.fetch_add(1, Ordering::Relaxed);
            let mut attempts = vec![requested.clone()];
            attempts.extend(fallback_candidates(&catalog, &requested, start));
            let mut last_err = String::new();
            for model in &attempts {
                match proxy.delegate(model, &prompt) {
                    Ok(parsed) => {
                        let created = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let resp = format!(
                            "{{\"id\":\"chatcmpl-ocproxy\",\"object\":\"chat.completion\",\"created\":{created},\"model\":\"{}\",\"choices\":[{{\"index\":0,\"message\":{{\"role\":\"assistant\",\"content\":\"{}\"}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":{},\"completion_tokens\":{},\"total_tokens\":{}}}}}",
                            json_escape(model),
                            json_escape(&parsed.answer),
                            parsed.input_tokens,
                            parsed.output_tokens,
                            parsed.input_tokens + parsed.output_tokens
                        );
                        write_response(&mut stream, 200, "application/json", resp.as_bytes());
                        return;
                    }
                    Err(e) => last_err = e,
                }
            }
            let short: String = last_err.chars().take(300).collect();
            let resp = format!(
                "{{\"error\":{{\"message\":\"opencode delegation failed: {}\"}}}}",
                json_escape(&short)
            );
            write_response(&mut stream, 502, "application/json", resp.as_bytes());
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
    let listen =
        std::env::var("OPENCODE_PROXY_LISTEN").unwrap_or_else(|_| "127.0.0.1:20130".to_string());
    let proxy = Arc::new(Proxy::new());
    let listener = TcpListener::bind(&listen).expect("bind listen");
    println!(
        "flh-opencode-proxy listening on {listen} backend={} version={}",
        proxy.bin,
        proxy.version()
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
    fn catalog_from_config_and_cache() {
        let cfg = r#"{"provider":{"9router":{"models":{"combo":{},"MIXTURE":{}}},"uno":{"models":{"glm-5.3-flash:free":{}}}}}"#;
        let ids = catalog_from_config_text(cfg, &[]);
        assert_eq!(
            ids,
            vec!["9router/combo", "9router/MIXTURE", "uno/glm-5.3-flash:free"]
        );
        let cache =
            r#"{"9router":{"models":{"combo":{},"new-free:free":{}}},"other":{"models":{"x":{}}}}"#;
        let filtered = catalog_from_providers_obj(cache, &configured_provider_ids(cfg));
        assert!(
            filtered.contains(&"9router/new-free:free".to_string()),
            "filtered={filtered:?} configured={:?}",
            configured_provider_ids(cfg)
        );
        assert!(!filtered.iter().any(|i| i.starts_with("other/")));
    }

    #[test]
    fn messages_prompt_and_output_parse() {
        let body = r#"{"model":"uno/glm-5.3-flash:free","messages":[{"role":"system","content":"Be brief"},{"role":"user","content":"Hi"},{"role":"assistant","content":[{"type":"text","text":"hello"}]}]}"#;
        let msgs = extract_messages(body);
        assert_eq!(msgs.len(), 3);
        let prompt = build_prompt(&msgs);
        assert!(prompt.contains("system: Be brief"));
        assert!(prompt.contains("assistant: hello"));

        let out = concat!(
            "{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"OK\"}}\n",
            "{\"type\":\"step_finish\",\"part\":{\"tokens\":{\"input\":18151,\"output\":4}}}\n"
        );
        let parsed = parse_opencode_output(out);
        assert_eq!(parsed.answer, "OK");
        assert_eq!(parsed.input_tokens, 18151);
        assert_eq!(parsed.output_tokens, 4);

        let err = parse_opencode_output("{\"type\":\"error\",\"error\":{\"data\":{\"message\":\"Too many requests. retry\"}}}\n");
        assert!(err.error.unwrap_or_default().contains("Too many requests"));
    }

    #[test]
    fn fallback_rotation_excludes_requested() {
        let cat = vec![
            "9router/combo".to_string(),
            "uno/a:free".to_string(),
            "uno/b:free".to_string(),
            "uno/c:free".to_string(),
        ];
        let fb = fallback_candidates(&cat, "uno/a:free", 0);
        assert_eq!(fb.len(), 2);
        assert!(!fb.contains(&"uno/a:free".to_string()));
        let fb2 = fallback_candidates(&cat, "9router/combo", 1);
        assert_eq!(fb2[0], "uno/b:free");
    }
}
