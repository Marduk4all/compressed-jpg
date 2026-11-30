# ADR-0003: GUI with egui/eframe

Status: accepted (taken over from Compressed PDF, same family)

egui/eframe (MIT/Apache) as in the sibling projects: simplest path to a small native window; slint rejected for licensing, iced for API churn. Layout and modules follow the family framework: header with icon, subtitle and language switch, large drop zone (files and folders), profile choice, result list, bottom bar with the main button. Output `<name>-compressed.jpg` next to the input. Blue palette (`theme.rs`). macOS app bundle via `scripts/macos-app.sh`, Linux desktop entry via `scripts/linux-desktop.sh`, Windows without console (`windows_subsystem`).

Planned (M3): files dropped on the app icon on macOS via an Apple Event handler (`open_files.rs`, copied from Compressed PDF – the only `unsafe` module), a before/after comparison view and a worker thread with progress and cancel.
