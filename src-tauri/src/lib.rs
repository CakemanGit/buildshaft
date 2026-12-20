pub mod gameplay {
    pub mod entities;
    pub mod inventory;
    pub mod player;
    pub mod redstone;
    pub mod registry;
}
pub mod meshing {
    pub mod greedy;
}
pub mod physics {
    pub mod aabb;
    pub mod raycast;
}
pub mod world {
    pub mod chunk;
    pub mod fluids;
    pub mod generator;
    pub mod lighting;
    pub mod persistence;
}
pub mod ipc {
    pub mod commands;
}
use ipc::commands::*;
use tauri::Manager;
use world::persistence::{enter, worlds};
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let reg = std::sync::Arc::new(gameplay::registry::load()?);
    let game = new_game(reg, 1847);
    game.lock().paused = true;
    ticker(&game);
    tauri::Builder::default()
        .manage(game)
        .invoke_handler(tauri::generate_handler![
            frame, mesh, command, slot, worlds, enter
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let shared = window.state::<Shared>();
                let mut g = shared.lock();
                g.paused = true;
                if let Err(e) = g.save() {
                    g.session.error = Some(e);
                    api.prevent_close()
                }
            }
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
