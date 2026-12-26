mod app;
mod canvas_model;
mod dialogs;
mod raw_support;
mod state;
mod util;
mod views;

use gtk::glib;
use gtk::prelude::*;
use state::AppState;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const USAGE: &str = "usage: nix-visual-editor [REPO_PATH] [--smoke]";

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<(PathBuf, bool), String> {
    let mut repo: Option<PathBuf> = None;
    let mut smoke = false;
    for arg in args {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option: {other}"));
            }
            other => {
                if repo.is_some() {
                    return Err(format!("unexpected extra argument: {other}"));
                }
                repo = Some(PathBuf::from(other));
            }
        }
    }
    let repo = match repo {
        Some(repo) => repo,
        None => std::env::current_dir()
            .map_err(|err| format!("cannot read current directory: {err}"))?,
    };
    Ok((repo, smoke))
}

fn main() {
    let (repo, smoke) = match parse_args(std::env::args().skip(1)) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    };
    let state = match AppState::new(repo) {
        Ok(state) => state,
        Err(err) => {
            eprintln!("fatal setup error: {err}");
            std::process::exit(1);
        }
    };
    let shared = Rc::new(RefCell::new(state));
    let application = gtk::Application::builder()
        .application_id("dev.nve.NixVisualEditor")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    application.connect_startup(|_| {
        if let Err(err) = adw::init() {
            eprintln!("fatal setup error: failed to initialize libadwaita: {err:?}");
            std::process::exit(1);
        }
    });
    let shared_activate = shared.clone();
    application.connect_activate(move |app| {
        let ui = app::build_ui(app, &shared_activate);
        app::refresh_all(&shared_activate, &ui);
        ui.window.present();
        if smoke {
            let app_quit = app.clone();
            glib::timeout_add_seconds_local_once(1, move || {
                app_quit.quit();
            });
        }
    });
    let code = application.run_with_args(&["nix-visual-editor"]);
    std::process::exit(code.value());
}
