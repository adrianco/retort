//! Minimal HTTP/1.1 request parsing and static file serving.

use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Component, Path, PathBuf};

pub struct Request {
    pub method: String,
    pub path: String,
    /// Header names are lower-cased.
    pub headers: HashMap<String, String>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(&name.to_ascii_lowercase()).map(String::as_str)
    }

    /// True when the request asks to upgrade to WebSocket.
    pub fn is_websocket_upgrade(&self) -> bool {
        self.header("upgrade")
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
            && self.header("sec-websocket-key").is_some()
    }
}

/// Read the request line and headers. Returns `Ok(None)` if the peer closed.
pub fn read_request(stream: &TcpStream) -> io::Result<Option<Request>> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.trim_end().splitn(3, ' ');
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("");
    let path = target.split('?').next().unwrap_or("").to_string();

    let mut headers = HashMap::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let t = line.trim_end();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    Ok(Some(Request { method, path, headers }))
}

pub fn write_response(
    out: &mut impl Write,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    out.write_all(body)?;
    out.flush()
}

/// Map a URL path to a file under `root`. Rejects any component that is not a
/// plain name (no `..`, no absolute prefixes). `/` maps to `index.html`.
pub fn safe_join(root: &Path, url_path: &str) -> Option<PathBuf> {
    let rel = url_path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let mut p = root.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(c) => p.push(c),
            _ => return None,
        }
    }
    if p.is_dir() {
        p.push("index.html");
    }
    Some(p)
}

pub fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") | Some("map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Serve a file under `root`, refusing anything that resolves outside it.
pub fn serve_static(out: &mut impl Write, root: &Path, url_path: &str) -> io::Result<()> {
    let target = match safe_join(root, url_path) {
        Some(t) => t,
        None => return write_response(out, "404 Not Found", "text/plain", b"not found"),
    };
    let real_root = fs::canonicalize(root)?;
    let real = match fs::canonicalize(&target) {
        Ok(p) if p.starts_with(&real_root) && p.is_file() => p,
        _ => return write_response(out, "404 Not Found", "text/plain", b"not found"),
    };
    let body = fs::read(&real)?;
    write_response(out, "200 OK", content_type(&real), &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_maps_root_and_rejects_traversal() {
        let root = Path::new("/srv/viz");
        assert_eq!(safe_join(root, "/"), Some(PathBuf::from("/srv/viz/index.html")));
        assert_eq!(
            safe_join(root, "/src/app.js"),
            Some(PathBuf::from("/srv/viz/src/app.js"))
        );
        assert_eq!(safe_join(root, "/../secret"), None);
        assert_eq!(safe_join(root, "/a/../../secret"), None);
    }

    #[test]
    fn content_types() {
        assert_eq!(content_type(Path::new("a.js")), "text/javascript; charset=utf-8");
        assert_eq!(content_type(Path::new("a.bin")), "application/octet-stream");
    }
}
