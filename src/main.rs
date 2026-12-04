use std::process;

fn main() {
    if let Err(err) = drizzle::cli::run() {
        eprintln!("drizzle: {err}");
        process::exit(1);
    }
}
