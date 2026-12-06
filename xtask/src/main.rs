//! Loyiha vositasi (faqat std, tashqi kutubxonasiz).
//!
//! ```text
//! cargo xtask build [ilova]           # dist/ ga web build (release)
//! cargo xtask serve [ilova] [--port N] # build + http://127.0.0.1:8080
//! ```

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, thread};

const DEFAULT_APP: &str = "vazifa";
const WASM_TARGET: &str = "wasm32-unknown-unknown";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let app = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--") && a.parse::<u16>().is_err())
        .map(String::as_str)
        .unwrap_or(DEFAULT_APP);
    let port = args
        .windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(8080);

    let result = match command {
        "build" => build(app).map(|_| ()),
        "serve" => build(app).and_then(|dist| serve(&dist, port)),
        _ => {
            eprintln!(
                "Foydalanish:\n  cargo xtask build [ilova]\n  cargo xtask serve [ilova] [--port 8080]"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xato: {e}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn build(app: &str) -> Result<PathBuf, String> {
    let root = root();
    let app_dir = root.join("apps").join(app);
    if !app_dir.exists() {
        return Err(format!("apps/{app} topilmadi"));
    }

    println!("▸ {app} → WebAssembly (release)");
    let status = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(&root)
        .args(["build", "--release", "--target", WASM_TARGET, "-p", app])
        .status()
        .map_err(|e| format!("cargo ishga tushmadi: {e}"))?;
    if !status.success() {
        return Err(format!(
            "build muvaffaqiyatsiz. Target o'rnatilganmi? `rustup target add {WASM_TARGET}`"
        ));
    }

    let wasm = root
        .join("target")
        .join(WASM_TARGET)
        .join("release")
        .join(format!("{}.wasm", app.replace('-', "_")));
    let dist = root.join("dist").join(app);
    let _ = fs::remove_dir_all(&dist);
    fs::create_dir_all(&dist).map_err(|e| e.to_string())?;

    let out = dist.join("app.wasm");
    if !optimize(&wasm, &out) {
        fs::copy(&wasm, &out).map_err(|e| format!("{}: {e}", wasm.display()))?;
    }
    copy(&root.join("crates/nur/js/nur.js"), &dist.join("nur.js"))?;
    copy(&app_dir.join("index.html"), &dist.join("index.html"))?;

    let size = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!("✓ dist/{app}/  (app.wasm: {:.1} KB)", size as f64 / 1024.0);
    Ok(dist)
}

/// `wasm-opt` bo'lsa — qo'shimcha siqish. Bo'lmasa jim o'tkazib yuboriladi.
fn optimize(input: &Path, output: &Path) -> bool {
    let ok = Command::new("wasm-opt")
        .arg("-Oz")
        // Rust'ning wasm32 target'i standart yoqadigan xususiyatlar (barchasi emas!)
        .args([
            "--enable-bulk-memory",
            "--enable-sign-ext",
            "--enable-mutable-globals",
            "--enable-nontrapping-float-to-int",
            "--enable-multivalue",
            "--enable-reference-types",
        ])
        .arg(input)
        .arg("-o")
        .arg(output)
        .output()
        .is_ok_and(|o| o.status.success());
    if ok {
        println!("  wasm-opt -Oz qo'llandi");
    }
    ok
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", from.display()))
}

fn serve(dist: &Path, port: u16) -> Result<(), String> {
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("{port}-port band: {e}"))?;
    println!("▸ http://127.0.0.1:{port}  (to'xtatish: Ctrl+C)");
    for stream in listener.incoming().flatten() {
        let dist = dist.to_path_buf();
        thread::spawn(move || {
            let _ = handle(stream, &dist);
        });
    }
    Ok(())
}

fn handle(mut stream: TcpStream, dist: &Path) -> std::io::Result<()> {
    let mut request_line = String::new();
    BufReader::new(&stream).read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    if method != "GET" && method != "HEAD" {
        return respond(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"405",
            method,
        );
    }

    let path = target.split(['?', '#']).next().unwrap_or("/");
    let relative = Path::new(path.trim_start_matches('/'));
    // Faqat dist ichidagi fayllar: "..", absolyut yo'llar rad etiladi.
    if relative
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return respond(&mut stream, "400 Bad Request", "text/plain", b"400", method);
    }
    let mut file = dist.join(relative);
    if file.is_dir() {
        file = file.join("index.html");
    }
    match fs::read(&file) {
        Ok(body) => respond(&mut stream, "200 OK", mime(&file), &body, method),
        Err(_) => respond(&mut stream, "404 Not Found", "text/plain", b"404", method),
    }
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    mime: &str,
    body: &[u8],
    method: &str,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if method != "HEAD" {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}
