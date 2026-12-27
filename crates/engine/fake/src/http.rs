//! Just enough HTTP for one request on one connection.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub path: String,
    pub authorization: Option<String>,
    pub body: String,
}

fn broken(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// Reads up to the end of the body. Answers with the first line, the `Authorization` header and the body.
fn read(stream: &TcpStream) -> io::Result<(String, Option<String>, String)> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    if reader.read_line(&mut first)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let (mut length, mut authorization) = (0, None);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().map_err(|_| broken("a length"))?,
            "authorization" => authorization = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let body = String::from_utf8(body).map_err(|_| broken("a body in UTF-8"))?;
    Ok((first.trim_end().to_owned(), authorization, body))
}

/// Serves every connection to a free port of this machine in a thread of its own, for as long as the process lives.
pub fn listen(serve: impl Fn(&TcpStream) + Clone + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("an address");
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let serve = serve.clone();
            thread::spawn(move || serve(&stream));
        }
    });
    address
}

pub fn receive(stream: &TcpStream) -> io::Result<Request> {
    let (first, authorization, body) = read(stream)?;
    let path = first.split(' ').nth(1).ok_or_else(|| broken("a path"))?;
    Ok(Request {
        path: path.to_owned(),
        authorization,
        body,
    })
}

pub fn answer(mut stream: &TcpStream, status: u16, kind: &str, body: &str) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Posts JSON to `http://host:port` and answers with the status and the body.
pub fn post(
    server: &str,
    path: &str,
    key: &str,
    body: &str,
    limit: Duration,
) -> io::Result<(u16, String)> {
    answered(&ask(server, path, key, body, limit)?)
}

/// The first half of `post`. Shutting the stream down gives up on the answer.
pub fn ask(
    server: &str,
    path: &str,
    key: &str,
    body: &str,
    limit: Duration,
) -> io::Result<TcpStream> {
    let host = server
        .strip_prefix("http://")
        .ok_or_else(|| broken("an http address"))?;
    let mut stream = TcpStream::connect(host)?;
    stream.set_read_timeout(Some(limit))?;
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {key}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(stream)
}

pub fn answered(stream: &TcpStream) -> io::Result<(u16, String)> {
    let (first, _, body) = read(stream)?;
    let status = first
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok());
    Ok((status.ok_or_else(|| broken("a status"))?, body))
}
