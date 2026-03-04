use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() -> std::io::Result<()> {
    let bind = rcmail_core::api_bind();
    let domain = rcmail_core::mail_domain();
    let listener = TcpListener::bind(&bind)?;

    println!("rcmail api scaffold listening on {bind} for domain {domain}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(error) = handle_connection(stream, &domain) {
                    eprintln!("api connection error: {error}");
                }
            }
            Err(error) => eprintln!("api accept error: {error}"),
        }
    }

    Ok(())
}

fn handle_connection(mut stream: TcpStream, domain: &str) -> std::io::Result<()> {
    let mut buffer = [0_u8; 1024];
    let read = stream.read(&mut buffer)?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let (status, body) = match path {
        "/health" => ("200 OK", "ok\n".to_string()),
        "/ready" => ("200 OK", "ready\n".to_string()),
        "/" => (
            "200 OK",
            format!("rcmail api scaffold for {domain}\n"),
        ),
        _ => ("404 Not Found", "not found\n".to_string()),
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    stream.write_all(response.as_bytes())?;
    stream.flush()?;

    Ok(())
}

