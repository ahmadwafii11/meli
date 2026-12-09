use std::io;
use std::process;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = io::stdout();
    let mut stderr = io::stderr();

    let code = melilang::cli::run_cli_with_input(&args, &mut io::BufReader::new(io::stdin()), &mut stdout, &mut stderr);
    process::exit(code);
}