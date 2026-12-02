#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Removes Snap-injected GTK/GIO/GSettings variables when launched from a Snap terminal
/// (such as VS Code Snap) so GTK3/WebKitGTK resolves host Ubuntu schemas cleanly.
#[cfg(target_os = "linux")]
fn sanitize_snap_gtk_env() {
    const SNAP_POLLUTED_VARS: &[&str] = &[
        "GSETTINGS_SCHEMA_DIR",
        "GTK_PATH",
        "GTK_EXE_PREFIX",
        "GTK_IM_MODULE_FILE",
        "GIO_MODULE_DIR",
        "GDK_PIXBUF_MODULEDIR",
        "GDK_PIXBUF_MODULE_FILE",
        "LOCPATH",
    ];

    for key in SNAP_POLLUTED_VARS {
        if let Ok(val) = std::env::var(key) {
            if val.contains("/snap/") {
                std::env::remove_var(key);
            }
        }
    }

    if let Ok(xdg_data) = std::env::var("XDG_DATA_DIRS") {
        if xdg_data.contains("/snap/") {
            let restored = std::env::var("XDG_DATA_DIRS_VSCODE_SNAP_ORIG")
                .unwrap_or_else(|_| "/usr/share/ubuntu:/usr/share/gnome:/usr/local/share/:/usr/share/".to_string());
            std::env::set_var("XDG_DATA_DIRS", restored);
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    sanitize_snap_gtk_env();

    mimo_lib::run();
}
