use crate::json::Json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn body_str(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn json_body(&self) -> Result<Json, String> {
        let s = self.body_str();
        if s.trim().is_empty() {
            return Ok(Json::obj(vec![]));
        }
        Json::parse(&s)
    }

    pub fn query_param(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(|s| s.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn json(status: u16, val: Json) -> Self {
        Response {
            status,
            content_type: "application/json; charset=utf-8".into(),
            headers: vec![("Cache-Control".into(), "no-store".into())],
            body: val.to_json_string().into_bytes(),
        }
    }

    pub fn ok(val: Json) -> Self {
        Self::json(200, val)
    }

    pub fn created(val: Json) -> Self {
        Self::json(201, val)
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::json(400, Json::obj(vec![("error", Json::s(msg))]))
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::json(404, Json::obj(vec![("error", Json::s(msg))]))
    }

    pub fn method_not_allowed(msg: impl Into<String>) -> Self {
        Self::json(405, Json::obj(vec![("error", Json::s(msg))]))
    }

    pub fn payload_too_large(msg: impl Into<String>) -> Self {
        Self::json(413, Json::obj(vec![("error", Json::s(msg))]))
    }

    pub fn server_error(msg: impl Into<String>) -> Self {
        Self::json(500, Json::obj(vec![("error", Json::s(msg))]))
    }

    pub fn text(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Response {
            status,
            content_type: content_type.into(),
            headers: vec![],
            body: body.into(),
        }
    }

    pub fn with_header(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.headers.push((k.into(), v.into()));
        self
    }
}

pub fn serve<F>(addr: &str, handler: F) -> std::io::Result<()>
where
    F: Fn(Request) -> Response + Send + Sync + 'static,
{
    let listener = TcpListener::bind(addr)?;
    let handler = Arc::new(handler);
    println!("OrbitMoney listening on http://{}", addr);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let h = Arc::clone(&handler);
                thread::spawn(move || {
                    let _ = handle_connection(stream, &*h);
                });
            }
            Err(e) => {
                eprintln!("Accept error: {}", e);
            }
        }
    }
    Ok(())
}

const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const MAX_HEADER_LINES: usize = 100;
const MAX_HEADER_BYTES: usize = 64 * 1024;

fn write_response(stream: &mut TcpStream, resp: &Response) -> std::io::Result<()> {
    let reason = match resp.status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };

    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PATCH, PUT, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n",
        resp.status,
        reason,
        resp.content_type,
        resp.body.len()
    );
    for (k, v) in &resp.headers {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    head.push_str("\r\n");

    stream.write_all(head.as_bytes())?;
    stream.write_all(&resp.body)?;
    stream.flush()?;
    Ok(())
}

fn handle_connection<F>(mut stream: TcpStream, handler: &F) -> std::io::Result<()>
where
    F: Fn(Request) -> Response,
{
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    if request_line.len() > 8 * 1024 {
        return write_response(&mut stream, &Response::bad_request("Request line too long"));
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0].to_uppercase();
    let raw_target = parts[1];
    let (raw_path, raw_query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (raw_target, None),
    };
    let path = percent_decode(raw_path);
    let mut query = HashMap::new();
    if let Some(q) = raw_query {
        for pair in q.split('&') {
            if pair.is_empty() {
                continue;
            }
            if let Some((k, v)) = pair.split_once('=') {
                query.insert(percent_decode(k), percent_decode(v));
            } else {
                query.insert(percent_decode(pair), String::new());
            }
        }
    }

    let mut headers = HashMap::new();
    let mut header_lines = 0usize;
    let mut header_bytes = 0usize;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        header_lines += 1;
        header_bytes += n;
        if header_lines > MAX_HEADER_LINES || header_bytes > MAX_HEADER_BYTES {
            return write_response(&mut stream, &Response::bad_request("Headers too large"));
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let raw_content_len: Option<usize> = match headers.get("content-length") {
        Some(v) => match v.parse::<usize>() {
            Ok(n) => Some(n),
            Err(_) => {
                return write_response(
                    &mut stream,
                    &Response::bad_request("Invalid Content-Length header"),
                );
            }
        },
        None => None,
    };
    let content_len = raw_content_len.unwrap_or(0);
    if content_len > MAX_BODY_BYTES {
        return write_response(
            &mut stream,
            &Response::payload_too_large("Request body exceeds 10 MB limit"),
        );
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body)?;
    }

    let resp = if method == "OPTIONS" {
        Response {
            status: 204,
            content_type: "text/plain".into(),
            headers: vec![],
            body: vec![],
        }
    } else {
        handler(Request {
            method,
            path,
            query,
            headers,
            body,
        })
    };

    write_response(&mut stream, &resp)
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(b) = u8::from_str_radix(hex_str, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
