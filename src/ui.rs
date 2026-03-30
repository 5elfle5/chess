use bevy::prelude::*;
use crate::board::{BoardSquare, Position, SQUARE_SIZE};
use crate::game::{GameState, GameStatus};
use crate::moves::ChessMove;

// ── Selection state resource ──────────────────────────────────────────────────

#[derive(Resource, Default)]
pub struct SelectionState {
    pub selected: Option<Position>,
    pub valid_moves: Vec<ChessMove>,
}

// ── Highlight components ──────────────────────────────────────────────────────

#[derive(Component)]
pub struct HighlightDot;

#[derive(Component)]
pub struct StatusText;

// ── Colors ────────────────────────────────────────────────────────────────────

const COLOR_SELECTED:  Color = Color::srgba(0.2, 0.8, 0.2, 0.55);
const COLOR_VALID_MOVE: Color = Color::srgba(0.2, 0.6, 0.9, 0.55);
const LIGHT_SQUARE:    Color = Color::srgb(0.93, 0.86, 0.71);
const DARK_SQUARE:     Color = Color::srgb(0.71, 0.53, 0.39);

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SelectionState::default())
            .add_systems(Startup, spawn_status_text)
            .add_systems(Update, (
                highlight_squares,
                update_status_text,
            ));
    }
}

// ── Board square highlight ────────────────────────────────────────────────────

fn highlight_squares(
    selection: Res<SelectionState>,
    mut sq_query: Query<(&BoardSquare, &mut Sprite)>,
    mut dot_query: Query<Entity, With<HighlightDot>>,
    mut commands: Commands,
) {
    // Remove old dots
    for entity in dot_query.iter_mut() {
        commands.entity(entity).despawn();
    }

    // Reset square colors
    for (sq, mut sprite) in sq_query.iter_mut() {
        let is_light = (sq.position.file + sq.position.rank) % 2 == 1;
        sprite.color = if is_light { LIGHT_SQUARE } else { DARK_SQUARE };
    }

    // Highlight selected square
    if let Some(selected) = selection.selected {
        for (sq, mut sprite) in sq_query.iter_mut() {
            if sq.position == selected {
                sprite.color = COLOR_SELECTED;
            }
        }

        // Draw dots on valid move targets
        for mv in &selection.valid_moves {
            let world = mv.to.to_world();
            commands.spawn((
                HighlightDot,
                Sprite {
                    color: COLOR_VALID_MOVE,
                    custom_size: Some(Vec2::splat(SQUARE_SIZE * 0.38)),
                    ..default()
                },
                Transform::from_translation(Vec3::new(world.x, world.y, 0.5)),
                GlobalTransform::default(),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
            ));
        }
    }
}

// ── Status text ───────────────────────────────────────────────────────────────

fn spawn_status_text(mut commands: Commands) {
    // Board top is at BOARD_OFFSET_Y + 8*SQUARE_SIZE = -340 + 640 = 300.
    // Window half-height = 360. Gap above board: 60px. Place text midway at ~330.
    commands.spawn((
        StatusText,
        Text2d::new("White to move"),
        TextFont {
            font_size: 26.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Transform::from_translation(Vec3::new(0.0, 330.0, 1.0)),
    ));
}

fn update_status_text(
    state: Res<GameState>,
    mut text_query: Query<&mut Text2d, With<StatusText>>,
) {
    let Ok(mut text) = text_query.get_single_mut() else { return };

    let msg = match &state.status {
        GameStatus::Playing   => format!("{:?} to move", state.active_color),
        GameStatus::Check     => format!("{:?} is in CHECK!", state.active_color),
        GameStatus::Checkmate => {
            let winner = state.active_color.opposite();
            format!("Checkmate! {:?} wins!", winner)
        }
        GameStatus::Stalemate => "Stalemate — Draw!".to_string(),
        GameStatus::Draw      => "Draw!".to_string(),
    };

    **text = msg;
}
