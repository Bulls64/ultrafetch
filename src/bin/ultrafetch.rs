//! The program: prints the system summary in the terminal, on every system.

fn main() {
    std::process::exit(ultrafetch::run(std::env::args().skip(1)));
}
