fn main() {
    // Only the commands named here exist for the interface.
    let commands = &[
        "open",
        "start_over",
        "link",
        "recover",
        "use_server",
        "api",
        "upload",
        "file",
        "save_file",
        "open_link",
        "starts_at_login",
        "start_at_login",
        "known_programs",
        "local_agents",
        "choose_folder",
        "add_local_agent",
        "switch_local_agent",
    ];
    let manifest = tauri_build::AppManifest::new().commands(commands);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("the app can be built");
}
