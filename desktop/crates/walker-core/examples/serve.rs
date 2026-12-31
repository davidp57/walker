//! Serve the local HTTP API over a database, without the window: `cargo run --example serve -- <db> <port>`.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let db = std::path::PathBuf::from(args.get(1).expect("database path"));
    let port: u16 = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(8000);
    let bound = walker_core::http::serve(db, port, std::sync::Arc::new(|| {})).expect("bind");
    println!("listening on 127.0.0.1:{bound}");
    loop {
        std::thread::park();
    }
}
