fn main() {
    std::process::exit(highwater::cli::run(std::env::args().skip(1).collect()));
}
