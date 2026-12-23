//! Startup contract of the installed program (spec §5): which arguments open the window, which are
//! installer flags, and what goes to the CLI. v0.1.4 restarts by running bare `romhop`.

#[derive(Debug, PartialEq, Eq)]
pub enum Startup {
    Gui {
        tray: bool,
        fake: bool,
        verbose: bool,
    },
    SmokeExit,
    #[cfg(target_os = "linux")]
    Uninstall,
    #[cfg(target_os = "linux")]
    AppImageBootstrap,
    Cli,
}

/// `args` without the program name.
pub fn route(args: &[String]) -> Startup {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    match args.first().map(String::as_str) {
        None | Some("gui" | "--tray") => Startup::Gui {
            tray: has("--tray"),
            fake: has("--fake"),
            verbose: has("--verbose") || has("-v"),
        },
        Some("--smoke-exit") => Startup::SmokeExit,
        #[cfg(target_os = "linux")]
        Some("--uninstall") => Startup::Uninstall,
        #[cfg(target_os = "linux")]
        Some("--appimage-bootstrap") => Startup::AppImageBootstrap,
        Some(_) => Startup::Cli,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(args: &[&str]) -> Startup {
        route(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    fn gui(tray: bool) -> Startup {
        Startup::Gui {
            tray,
            fake: false,
            verbose: false,
        }
    }

    #[test]
    fn no_arguments_tray_and_gui_open_the_window() {
        assert_eq!(of(&[]), gui(false));
        assert_eq!(of(&["--tray"]), gui(true));
        assert_eq!(of(&["gui"]), gui(false));
        assert_eq!(of(&["gui", "--tray"]), gui(true));
    }

    #[test]
    fn smoke_flag() {
        assert_eq!(of(&["--smoke-exit"]), Startup::SmokeExit);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn installer_flags() {
        assert_eq!(of(&["--uninstall"]), Startup::Uninstall);
        assert_eq!(of(&["--appimage-bootstrap"]), Startup::AppImageBootstrap);
    }

    #[test]
    fn everything_else_is_the_cli() {
        for args in [&["sync"][..], &["--help"], &["--version"], &["-v", "scan"]] {
            assert_eq!(of(args), Startup::Cli, "{args:?}");
        }
    }
}
