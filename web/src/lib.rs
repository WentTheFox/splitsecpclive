mod app;
pub mod back_on_air;
pub mod config;
mod console;
pub mod events;
pub mod game;
pub mod game_api;
pub mod http;
pub mod listeners;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod smtp;
pub mod testing;

pub use app::{configure, create};
