//! The `portolan` binary. Every effect the tool has (reading files, writing files, printing,
//! exiting) happens in this crate; the libraries it drives are pure.

fn main() {
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("--version") | Some("-V") => println!("portolan {}", env!("CARGO_PKG_VERSION")),
        _ => {
            eprintln!("usage: portolan --version");
            std::process::exit(2);
        }
    }
}
