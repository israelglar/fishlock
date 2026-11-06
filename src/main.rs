use fishlock::cli;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("monitors") => cli::monitors(),
        Some("render-png") => cli::render_png(&args[1..]),
        Some("state-hash") => cli::state_hash(&args[1..]),
        _ => {
            eprintln!("{}", cli::USAGE);
            std::process::exit(2);
        }
    }
}
