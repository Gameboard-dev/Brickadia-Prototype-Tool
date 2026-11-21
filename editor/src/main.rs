//! The editor as a desktop window.
//! `brickloft 5` opens on the sixth form in the menu, and `brickloft --claude` opens
//! already listening for Claude (see `brickloft_editor::mcp`), for a script that
//! starts the editor and Claude together. Without it the listener is off
//! until the box in the panel is ticked. `--port`, `--hidden` and `--size`
//! are for an agent that runs the editor to test it: see `brickloft_editor::launch`.

fn main() {
    // (first of all, so that a crash while starting is on record too; the
    // page has no file to log to, and `crash` is not built for it, so the
    // web build, which builds this too, stopped here)
    #[cfg(not(target_arch = "wasm32"))]
    brickloft_editor::crash::log_to_file();
    use brickloft_editor::launch;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", launch::USAGE);
        return;
    }
    match launch::parse(&args, std::env::var("BRICKLOFT_MCP_PORT").ok().as_deref()) {
        Ok(launch) => brickloft_editor::run_form(launch),
        Err(why) => {
            eprintln!("brickloft: {why}\n\n{}", launch::USAGE);
            std::process::exit(2);
        }
    }
}
