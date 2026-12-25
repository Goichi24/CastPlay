#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod http;
mod install;
mod splash;

use std::sync::atomic::AtomicBool;

use install::{run_install, run_uninstall, InstallerCli};

fn main() {
    let cli = InstallerCli::parse(std::env::args());

    // Silent CLI mode (e.g., QuietUninstallString from Windows Installed Apps)
    if cli.silent {
        let res = if cli.uninstall {
            run_uninstall(cli.purge_data, |_| {})
        } else {
            let cancel = AtomicBool::new(false);
            run_install(&cancel, |_| {})
        };
        if let Err(err) = res {
            eprintln!("CastPlay Installer error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if let Err(err) = splash::run_splash_ui(cli) {
        eprintln!("CastPlay Installer UI error: {err}");
        std::process::exit(1);
    }
}
