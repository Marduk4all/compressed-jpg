//! TIU Compressed JPG – Oberfläche: Bilder ablegen oder laden, jedes wird zu
//! `TIU Compressed JPG/<Name>_c.jpg` im Ordner des Originals.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod app;
pub mod compare;
pub mod flags;
pub mod header;
pub mod i18n;
pub mod open_files;
pub mod settings;
pub mod theme;
