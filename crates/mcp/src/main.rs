//! `erle-mcp --folder FOLDER`, or with ERLE_FOLDER set. `erle mcp` is the same.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match erle_mcp::folder(&args, std::env::var("ERLE_FOLDER").ok()) {
        Ok(folder) => erle_mcp::serve(folder),
        Err(why) => {
            eprintln!("{why}");
            std::process::exit(78);
        }
    }
}
