// free signals: https://194-242-56-10.sslip.io/m/gh
//! Developer check: prints the detected `Client.txt` files, then streams the first one
//! (or the path given as the argument) and prints line / byte counts. No log content
//! is printed.
//!
//! `cargo run -p valtrix-clientlog --example scan [-- <path>]`

fn main() {
    for p in valtrix_clientlog::candidates() {
        println!("found: {}", p.display());
    }
    let Some(path) = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .or_else(valtrix_clientlog::detect)
    else {
        println!("no Client.txt found");
        return;
    };
    let started = std::time::Instant::now();
    let mut tail = valtrix_clientlog::Tailer::new(&path, Default::default());
    let (mut lines, mut parsed) = (0usize, 0usize);
    loop {
        match tail.poll(8 << 20, |l| {
            lines += 1;
            parsed += usize::from(valtrix_clientlog::parse_line(l).is_some());
        }) {
            Ok(p) if p.at_end => break,
            Ok(_) => {}
            Err(e) => {
                println!("read error: {e}");
                return;
            }
        }
    }
    println!(
        "{lines} lines ({parsed} with a timestamp), {} bytes in {:?}",
        tail.state().offset,
        started.elapsed()
    );
}
