use bevy::prelude::*;

mod board;
mod game;
mod input;
mod moves;
mod pieces;
mod ui;

use board::BoardPlugin;
use game::GamePlugin;
use input::InputPlugin;
use pieces::PiecesPlugin;
use ui::UiPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Chess".into(),
                resolution: (720.0, 720.0).into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            BoardPlugin,
            PiecesPlugin,
            GamePlugin,
            InputPlugin,
            UiPlugin,
        ))
        .add_systems(Startup, setup_camera)
        .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d::default());
}
