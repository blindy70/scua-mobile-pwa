use std::fs::File;
use std::io::{Read, Seek};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use tiny_http::{Server, Response, Header};

pub struct VideoServer {
    pub port: u16,
    _running: Arc<AtomicBool>,
}

impl VideoServer {
    pub fn start() -> Result<Self, String> {
        let server = Server::http("127.0.0.1:0").map_err(|e| format!("Failed to start server: {}", e))?;
        let port = server.server_addr().to_ip().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let r = running.clone();

        thread::spawn(move || {
            while r.load(Ordering::Relaxed) {
                match server.recv_timeout(std::time::Duration::from_millis(200)) {
                    Ok(Some(request)) => {
                        let url = request.url().to_string();
                        let path = extract_path_param(&url);
                        match path {
                            Some(file_path) => serve_file(request, &file_path),
                            None => {
                                let response = Response::from_string("Missing path parameter")
                                    .with_status_code(400);
                                let _ = request.respond(response);
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        eprintln!("VideoServer error: {}", e);
                        break;
                    }
                }
            }
        });

        Ok(VideoServer { port, _running: running })
    }
}

fn extract_path_param(url: &str) -> Option<String> {
    let query = url.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next()? == "path" {
            let value = parts.next().unwrap_or("");
            return Some(url_decode(value));
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut bytes = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                bytes.push(byte);
            } else {
                bytes.extend_from_slice(b"%");
                bytes.extend_from_slice(hex.as_bytes());
            }
        } else if c == '+' {
            bytes.push(b' ');
        } else {
            let mut buf = [0u8; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(&e.into_bytes()).to_string())
}

fn get_mime_type(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "mp4" => "video/mp4",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "m4v" => "video/mp4",
        "wmv" => "video/x-ms-wmv",
        "flv" => "video/x-flv",
        _ => "application/octet-stream",
    }
}

fn serve_file(request: tiny_http::Request, file_path: &str) {
    // Security: prevent path traversal
    if file_path.contains("..") || file_path.contains("~") {
        let resp = Response::from_string("Forbidden").with_status_code(403);
        let _ = request.respond(resp);
        return;
    }
    if !std::path::Path::new(file_path).is_file() {
        let resp = Response::from_string("Not found").with_status_code(404);
        let _ = request.respond(resp);
        return;
    }

    let mime = get_mime_type(file_path);

    let file = match File::open(file_path) {
        Ok(f) => f,
        Err(_) => {
            let resp = Response::from_string("File not found").with_status_code(404);
            let _ = request.respond(resp);
            return;
        }
    };

    let file_size = match file.metadata() {
        Ok(m) => m.len(),
        Err(_) => {
            let resp = Response::from_string("Cannot read file").with_status_code(500);
            let _ = request.respond(resp);
            return;
        }
    };

    if file_size == 0 {
        let resp = Response::from_string("Empty file").with_status_code(204);
        let _ = request.respond(resp);
        return;
    }

    let range_str: Option<String> = request.headers().iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case("Range"))
        .map(|h| h.value.as_str().to_string());

    let (start, end, status_code) = if let Some(ref range) = range_str {
        parse_range(range, file_size)
    } else {
        (0, file_size - 1, 200)
    };

    let content_length = end - start + 1;

    if let Ok(reader) = take_range(file, start, content_length) {
        let mut headers = vec![
            Header::from_bytes(&b"Content-Type"[..], mime.as_bytes()).unwrap(),
            Header::from_bytes(&b"Accept-Ranges"[..], &b"bytes"[..]).unwrap(),
            Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap(),
        ];

        if status_code == 206 {
            let cr = format!("bytes {}-{}/{}", start, end, file_size);
            headers.push(
                Header::from_bytes(&b"Content-Range"[..], cr.as_bytes()).unwrap()
            );
        }

        let response = Response::new(
            tiny_http::StatusCode(status_code),
            headers,
            Box::new(reader) as Box<dyn Read + Send>,
            Some(content_length as usize),
            None,
        );

        let _ = request.respond(response);
    }
}

struct RangeReader {
    file: File,
    remaining: u64,
}

impl Read for RangeReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            return Ok(0);
        }
        let max = buf.len().min(self.remaining as usize);
        let n = self.file.read(&mut buf[..max])?;
        self.remaining -= n as u64;
        Ok(n)
    }
}

fn take_range(mut file: File, start: u64, length: u64) -> std::io::Result<RangeReader> {
    file.seek(std::io::SeekFrom::Start(start))?;
    Ok(RangeReader { file, remaining: length })
}

fn parse_range(range: &str, file_size: u64) -> (u64, u64, u16) {
    let bytes_str = range.strip_prefix("bytes=").unwrap_or(range);
    let parts: Vec<&str> = bytes_str.split('-').collect();
    if parts.len() != 2 {
        return (0, file_size - 1, 200);
    }
    let start = parts[0].parse::<u64>().unwrap_or(0);
    let end = if parts[1].is_empty() {
        file_size - 1
    } else {
        parts[1].parse::<u64>().unwrap_or(file_size - 1).min(file_size - 1)
    };
    if start >= file_size || start > end {
        return (0, file_size - 1, 200);
    }
    (start, end, 206)
}
