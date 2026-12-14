use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use url::Url;

/// Turkish-aware search normalization:
/// Maps İ/I/ı/i -> i, Ş/ş -> s, Ğ/ğ -> g, Ü/ü -> u, Ö/ö -> o, Ç/ç -> c,
/// lowercases everything, and collapses repeated whitespace.
pub fn normalize_search_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;

    for ch in input.chars() {
        let mapped = match ch {
            'İ' | 'I' | 'ı' | 'i' => Some('i'),
            'Ş' | 'ş' => Some('s'),
            'Ğ' | 'ğ' => Some('g'),
            'Ü' | 'ü' => Some('u'),
            'Ö' | 'ö' => Some('o'),
            'Ç' | 'ç' => Some('c'),
            'Â' | 'â' | 'À' | 'à' | 'Á' | 'á' => Some('a'),
            'Î' | 'î' => Some('i'),
            'Û' | 'û' => Some('u'),
            c if c.is_whitespace() => None,
            c => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
                prev_space = false;
                continue;
            }
        };

        match mapped {
            Some(c) => {
                out.push(c);
                prev_space = false;
            }
            None => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
        }
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Inspects a channel or movie title to extract a clean quality badge such as 4K, UHD, FHD, HD, HEVC, RAW.
pub fn detect_quality_badge(title: &str) -> Option<String> {
    let upper = title.to_uppercase();
    let tokens: Vec<&str> = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();

    for badge in ["4K", "UHD", "2160P"] {
        if tokens.contains(&badge) {
            return Some("4K".to_string());
        }
    }
    for badge in ["QHD", "2K", "1440P"] {
        if tokens.contains(&badge) {
            return Some("QHD".to_string());
        }
    }
    for badge in ["HEVC", "H265"] {
        if tokens.contains(&badge) {
            return Some("HEVC".to_string());
        }
    }
    if tokens.contains(&"RAW") {
        return Some("RAW".to_string());
    }
    for badge in ["FHD", "1080P", "FULLHD"] {
        if tokens.contains(&badge) {
            return Some("FHD".to_string());
        }
    }
    for badge in ["HD", "720P"] {
        if tokens.contains(&badge) {
            return Some("HD".to_string());
        }
    }
    if tokens.contains(&"SD") {
        return Some("SD".to_string());
    }
    if tokens.contains(&"VIP") {
        return Some("VIP".to_string());
    }
    None
}

/// Detects likely adult (+18/XXX) channels or categories by name/flag.
pub fn is_adult_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    upper.contains("+18")
        || upper.contains("18+")
        || upper.contains("XXX")
        || upper.contains("ADULT")
        || upper.contains("PORN")
        || upper.contains("EROTIC")
        || upper.contains("YETİŞKİN")
        || upper.contains("YETISKIN")
}

/// Extracts a 4-digit release year (1920..=2035) from a movie/series title or release date.
pub fn extract_year(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    for i in 0..=bytes.len() - 4 {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let after_ok = i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit();
            if before_ok && after_ok {
                if let Ok(year) = text[i..i + 4].parse::<u32>() {
                    if (1920..=2035).contains(&year) {
                        return Some(year.to_string());
                    }
                }
            }
        }
    }
    None
}

/// Normalizes an Xtream server URL:
/// - Prepends `http://` if missing
/// - Strips `/player_api.php`, `/get.php`, `/xmltv.php`, query strings, and trailing slashes
pub fn normalize_server_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };

    if let Ok(mut parsed) = Url::parse(&with_scheme) {
        parsed.set_query(None);
        parsed.set_fragment(None);
        let path = parsed.path().trim_end_matches('/').to_string();
        let cleaned_path = path
            .strip_suffix("/player_api.php")
            .or_else(|| path.strip_suffix("/get.php"))
            .or_else(|| path.strip_suffix("/xmltv.php"))
            .unwrap_or(&path)
            .trim_end_matches('/')
            .to_string();
        parsed.set_path(&cleaned_path);
        return parsed.to_string().trim_end_matches('/').to_string();
    }

    with_scheme
        .split('?')
        .next()
        .unwrap_or(&with_scheme)
        .trim_end_matches('/')
        .trim_end_matches("/player_api.php")
        .trim_end_matches("/get.php")
        .trim_end_matches('/')
        .to_string()
}

/// Attempts to parse an Xtream M3U or player_api URL such as:
/// `http://example.com:8080/get.php?username=foo&password=bar&type=m3u_plus`
/// returning `(normalized_server_url, username, password)`.
pub fn parse_m3u_credentials(raw: &str) -> Option<(String, String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };

    let parsed = Url::parse(&with_scheme).ok()?;
    let mut username = None;
    let mut password = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "username" | "user" => username = Some(v.into_owned()),
            "password" | "pass" => password = Some(v.into_owned()),
            _ => {}
        }
    }

    let u = username.filter(|s| !s.is_empty())?;
    let p = password.filter(|s| !s.is_empty())?;
    let base = normalize_server_url(&with_scheme);
    if base.is_empty() {
        return None;
    }
    Some((base, u, p))
}

/// Decodes Xtream EPG text which is commonly Base64-encoded UTF-8,
/// falling back cleanly to the original string if it is already plain text.
pub fn decode_epg_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Plain text with spaces or punctuation outside base64 alphabet should not be decoded.
    let looks_base64 = trimmed.len() >= 4
        && trimmed.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || b == b'+'
                || b == b'/'
                || b == b'='
                || b == b'-'
                || b == b'_'
        });

    if !looks_base64 {
        return trimmed.to_string();
    }

    let decoded_bytes = STANDARD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| URL_SAFE.decode(trimmed))
        .or_else(|_| URL_SAFE_NO_PAD.decode(trimmed));

    if let Ok(bytes) = decoded_bytes {
        if let Ok(text) = String::from_utf8(bytes) {
            let valid_printable = !text.is_empty()
                && text
                    .chars()
                    .all(|c| !c.is_control() || c == '\n' || c == '\r' || c == '\t');
            if valid_printable {
                return text.trim().to_string();
            }
        }
    }

    trimmed.to_string()
}

/// Formats seconds as `MM:SS` or `HH:MM:SS`.
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Parses a duration string like `"01:54:23"`, `"45:10"`, or `"5400"` into seconds.
pub fn parse_duration_secs(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(secs) = trimmed.parse::<f64>() {
        if secs > 0.0 {
            return Some(secs);
        }
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.as_slice() {
        [h, m, s] => {
            let h: f64 = h.trim().parse().ok()?;
            let m: f64 = m.trim().parse().ok()?;
            let s: f64 = s.trim().parse().ok()?;
            Some(h * 3600.0 + m * 60.0 + s)
        }
        [m, s] => {
            let m: f64 = m.trim().parse().ok()?;
            let s: f64 = s.trim().parse().ok()?;
            Some(m * 60.0 + s)
        }
        _ => None,
    }
}

/// Formats a Unix timestamp (seconds) into Turkish local date/time `DD.MM.YYYY`.
pub fn format_unix_date(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%d.%m.%Y")
                .to_string()
        })
        .unwrap_or_else(|| "Bilinmiyor".to_string())
}

/// Formats a Unix timestamp (seconds) into local `HH:MM`.
pub fn format_unix_hm(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| dt.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

/// Formats a Unix timestamp into relative/readable Turkish timestamp `DD.MM HH:MM`.
pub fn format_unix_datetime(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "-".to_string())
}

/// Resolves the persistent data directory for Kovan IPTV.
/// Respects `KOVAN_IPTV_DATA_DIR` for tests, then XDG data dir (`~/.local/share/kovan-iptv`),
/// falling back to `./data`.
pub fn resolve_data_dir() -> std::path::PathBuf {
    if let Ok(custom) = std::env::var("KOVAN_IPTV_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed);
        }
    }
    if let Some(proj) = directories::ProjectDirs::from("tr", "kovan", "kovan-iptv") {
        return proj.data_dir().to_path_buf();
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data")))
        .unwrap_or_else(|| std::path::PathBuf::from("./data"))
}
