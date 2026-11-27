#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Command-line modes are handled before the GUI starts.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--uninstall") {
        let assume_yes = args.iter().any(|a| a == "--yes");
        std::process::exit(yuanyuanfrp_lib::uninstall::run(assume_yes));
    }

    yuanyuanfrp_lib::run()
}
