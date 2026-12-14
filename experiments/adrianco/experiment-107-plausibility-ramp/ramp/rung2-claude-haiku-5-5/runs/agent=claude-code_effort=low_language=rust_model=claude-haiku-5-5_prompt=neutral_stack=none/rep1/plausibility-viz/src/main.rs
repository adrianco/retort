//! `plausibility-viz --run <file.jsonl> [--viz DIR] [--port N] [--delay-ms N]`
//!
//! Serves DIR over HTTP on 127.0.0.1 and replays the run over `/ws`.

use plausibility_viz::{http, run, ws};
use std::io;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

struct Args {
    run: PathBuf,
    viz: PathBuf,
    port: u16,
    delay_ms: u64,
}

fn usage() -> String {
    "usage: plausibility-viz --run <file.jsonl> [--viz DIR] [--port N] [--delay-ms N]".to_string()
}

fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut run = None;
    let mut viz = PathBuf::from("viz");
    let mut port = 8080u16;
    let mut delay_ms = 10u64;
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--run" => run = Some(PathBuf::from(value()?)),
            "--viz" => viz = PathBuf::from(value()?),
            "--port" => port = value()?.parse().map_err(|e| format!("--port: {e}"))?,
            "--delay-ms" => delay_ms = value()?.parse().map_err(|e| format!("--delay-ms: {e}"))?,
            "-h" | "--help" => return Err(usage()),
            other => return Err(format!("unknown argument {other}\n{}", usage())),
        }
    }
    Ok(Args {
        run: run.ok_or_else(usage)?,
        viz,
        port,
        delay_ms,
    })
}

fn handle(stream: TcpStream, viz: Arc<PathBuf>, events: Arc<Vec<String>>, delay: Duration) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let req = match http::read_request(&stream)? {
        Some(r) => r,
        None => return Ok(()),
    };
    let mut out = &stream;
    if req.method != "GET" {
        return http::write_response(&mut out, "405 Method Not Allowed", "text/plain", b"GET only");
    }
    if req.path == "/ws" && req.is_websocket_upgrade() {
        let key = req.header("sec-websocket-key").unwrap_or_default();
        out.write_all_compat(ws::handshake_response(key).as_bytes())?;
        stream.set_read_timeout(None)?;
        for ev in events.iter() {
            out.write_all_compat(&ws::text_frame(ev.as_bytes()))?;
            if !delay.is_zero() {
                thread::sleep(delay);
            }
        }
        out.write_all_compat(&ws::close_frame())?;
        return Ok(());
    }
    http::serve_static(&mut out, &viz, &req.path)
}

/// Small helper so the handler can write whole buffers through `&TcpStream`.
trait WriteAllCompat {
    fn write_all_compat(&mut self, buf: &[u8]) -> io::Result<()>;
}

impl WriteAllCompat for &TcpStream {
    fn write_all_compat(&mut self, buf: &[u8]) -> io::Result<()> {
        use std::io::Write;
        self.write_all(buf)?;
        self.flush()
    }
}

fn main() -> std::process::ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return std::process::ExitCode::from(2);
        }
    };
    let loaded = match run::load(&args.run) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cannot read run {}: {e}", args.run.display());
            return std::process::ExitCode::from(1);
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", args.port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot bind 127.0.0.1:{}: {e}", args.port);
            return std::process::ExitCode::from(1);
        }
    };
    eprintln!(
        "serving {} ({} events) at http://127.0.0.1:{}/",
        args.viz.display(),
        loaded.events.len(),
        args.port
    );
    let viz = Arc::new(args.viz);
    let events = Arc::new(loaded.events);
    let delay = Duration::from_millis(args.delay_ms);
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue };
        let (viz, events) = (Arc::clone(&viz), Arc::clone(&events));
        thread::spawn(move || {
            let _ = handle(stream, viz, events, delay);
        });
    }
    std::process::ExitCode::SUCCESS
}
