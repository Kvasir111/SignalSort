mod app;
mod core;
mod diagnostics;
mod providers;
mod settings;
mod theme;

use anyhow::Result;
use std::path::PathBuf;

fn main() -> Result<()> {
    let argument = std::env::args().nth(1).unwrap_or_default();
    if argument == "--version" {
        println!("SignalSort {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if argument == "--smoke-test" {
        return smoke_test();
    }
    if argument == "--check-sources" {
        let mut providers = providers::Providers::new()?;
        let shows = providers.search(core::Kind::Tv, "Severance", "", "")?;
        println!(
            "TV: {} results; {} numbered episode records",
            shows.len(),
            providers.guide(&shows[0])?.len()
        );
        return Ok(());
    }
    let smoke = argument == "--gui-smoke-test";
    let temp = if smoke {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let paths = if let Some(temp) = &temp {
        settings::Paths {
            settings: temp.path().join("config/settings.json"),
            store: core::Store {
                folder: temp.path().join("history"),
            },
            legacy_settings: temp.path().join("no-import.json"),
        }
    } else {
        settings::Paths::user()?
    };
    let native = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([950.0, 680.0])
            .with_title("SignalSort"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "org.localtools.SignalSort",
        native,
        Box::new(move |cc| Ok(Box::new(app::MediaApp::new(&cc.egui_ctx, paths, smoke)))),
    )
    .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    drop(temp);
    Ok(())
}

fn smoke_test() -> Result<()> {
    use core::{Store, scan};
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("Sample.S01E01.mkv");
    std::fs::write(&file, b"smoke test")?;
    let mut items = scan(temp.path(), false)?.items;
    anyhow::ensure!(items.len() == 1, "Scan failed");
    items[0].proposed = "Sample - S01E01 - Pilot.mkv".into();
    let store = Store {
        folder: temp.path().join("history"),
    };
    anyhow::ensure!(store.apply(&items)? == 1, "Rename failed");
    anyhow::ensure!(
        Store {
            folder: store.folder.clone()
        }
        .undo()?
            == 1,
        "Undo after restart failed"
    );
    anyhow::ensure!(std::fs::read(file)? == b"smoke test", "Contents changed");
    let paths = settings::Paths {
        settings: temp.path().join("config/settings.json"),
        store,
        legacy_settings: PathBuf::from("/nonexistent/media-renamer-test-config"),
    };
    paths.save(&settings::Settings {
        tmdb_token: "test-token".into(),
    })?;
    anyhow::ensure!(paths.load()?.tmdb_token == "test-token", "Settings failed");
    println!(
        "Rust smoke test passed: scan, no-overwrite rename, durable undo, unchanged contents, persistent settings."
    );
    Ok(())
}
