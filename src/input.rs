use bevy::prelude::*;
use crate::board::{Board, Position, BOARD_OFFSET_X, BOARD_OFFSET_Y, SQUARE_SIZE};
use crate::game::{GameState, GameStatus, MoveExecutedEvent};
use crate::moves::{apply_move, legal_moves, ChessMove};
use crate::pieces::{Piece, PieceTextures, spawn_piece_at};
use crate::ui::SelectionState;

// ── System set label so other plugins can order after input ───────────────────

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputSet;

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, handle_mouse_input.in_set(InputSet));
    }
}

// ── System ────────────────────────────────────────────────────────────────────

fn handle_mouse_input(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    mut board: ResMut<Board>,
    mut state: ResMut<GameState>,
    mut selection: ResMut<SelectionState>,
    mut move_events: EventWriter<MoveExecutedEvent>,
    pieces_query: Query<(Entity, &Piece)>,
    mut commands: Commands,
    textures: Res<PieceTextures>,
) {
    if !mouse.just_pressed(MouseButton::Left) { return; }
    if state.status == GameStatus::Checkmate || state.status == GameStatus::Stalemate { return; }

    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor) = window.cursor_position() else { return };

    let Ok(world_pos) = camera.viewport_to_world_2d(cam_transform, cursor) else { return };

    let Some(clicked) = world_to_board(world_pos) else {
        // Clicked outside board - deselect
        selection.selected = None;
        selection.valid_moves.clear();
        return;
    };

    if let Some(_selected) = selection.selected {
        // Try to execute a move to `clicked`
        let mv = selection.valid_moves.iter().find(|m| m.to == clicked).copied();

        if let Some(mv) = mv {
            execute_move(
                &mut board,
                &mut state,
                &mv,
                &mut move_events,
                &pieces_query,
                &mut commands,
                &textures,
            );
            selection.selected = None;
            selection.valid_moves.clear();
            return;
        }

        // Clicked a different square — maybe select a new piece of ours
        if let Some((_, color)) = board.get(clicked) {
            if color == state.active_color {
                selection.selected = Some(clicked);
                selection.valid_moves = legal_moves(&board, &state, clicked);
                return;
            }
        }

        // Deselect
        selection.selected = None;
        selection.valid_moves.clear();
    } else {
        // Select a piece
        if let Some((_, color)) = board.get(clicked) {
            if color == state.active_color {
                selection.selected = Some(clicked);
                selection.valid_moves = legal_moves(&board, &state, clicked);
            }
        }
    }
}

fn execute_move(
    board: &mut ResMut<Board>,
    state: &mut ResMut<GameState>,
    mv: &ChessMove,
    move_events: &mut EventWriter<MoveExecutedEvent>,
    pieces_query: &Query<(Entity, &Piece)>,
    commands: &mut Commands,
    textures: &PieceTextures,
) {
    // Apply to the logical board + state
    let (new_board, new_state) = apply_move(board, state, mv);
    **board = new_board;
    **state = new_state;

    // Remove all piece entities and re-spawn from board state.
    // This is the simplest correct approach: no stale entity vs. board drift.
    for (entity, _) in pieces_query.iter() {
        commands.entity(entity).despawn_recursive();
    }

    for rank in 0..8usize {
        for file in 0..8usize {
            let pos = Position::new(file, rank);
            if let Some((pt, color)) = board.get(pos) {
                spawn_piece_at(commands, pt, color, pos, textures);
            }
        }
    }

    move_events.send(MoveExecutedEvent);
}

// ── Coordinate helpers ────────────────────────────────────────────────────────

pub fn world_to_board(world: Vec2) -> Option<Position> {
    let f = ((world.x - BOARD_OFFSET_X) / SQUARE_SIZE).floor() as i32;
    let r = ((world.y - BOARD_OFFSET_Y) / SQUARE_SIZE).floor() as i32;
    Position::from_i32(f, r)
}
