use fishlock::cli;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("monitors") => cli::monitors(),
        Some("render-png") => cli::render_png(&args[1..]),
        Some("state-hash") => cli::state_hash(&args[1..]),
        Some("preview") => cli::preview(&args[1..], false),
        Some("calibrate") => cli::preview(&args[1..], true),
        None => match std::env::var("XSCREENSAVER_WINDOW") {
            Ok(w) => fishlock::saver::run(fishlock::saver::parse_window(&w)?),
            Err(_) => {
                eprintln!("{}", cli::USAGE);
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("{}", cli::USAGE);
            std::process::exit(2);
        }
    }
}
