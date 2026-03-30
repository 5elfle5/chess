use bevy::prelude::*;
use crate::board::{Board, Position};
use crate::pieces::PieceColor;
use crate::moves::{all_legal_moves, is_in_check};

// ── Game state resource ───────────────────────────────────────────────────────

#[derive(Resource, Clone)]
pub struct GameState {
    pub active_color: PieceColor,
    pub en_passant_target: Option<Position>,
    pub white_can_castle_kingside: bool,
    pub white_can_castle_queenside: bool,
    pub black_can_castle_kingside: bool,
    pub black_can_castle_queenside: bool,
    pub status: GameStatus,
    #[allow(dead_code)]
    pub halfmove_clock: u32,
    #[allow(dead_code)]
    pub fullmove_number: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameStatus {
    Playing,
    Check,
    Checkmate,
    Stalemate,
    #[allow(dead_code)]
    Draw,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            active_color: PieceColor::White,
            en_passant_target: None,
            white_can_castle_kingside: true,
            white_can_castle_queenside: true,
            black_can_castle_kingside: true,
            black_can_castle_queenside: true,
            status: GameStatus::Playing,
            halfmove_clock: 0,
            fullmove_number: 1,
        }
    }
}

impl GameState {
    /// Recompute check/checkmate/stalemate after a move has been applied.
    pub fn update_status(&mut self, board: &Board) {
        let color = self.active_color;
        let in_check = is_in_check(board, self, color);
        let has_moves = !all_legal_moves(board, self, color).is_empty();

        self.status = match (in_check, has_moves) {
            (true,  false) => GameStatus::Checkmate,
            (false, false) => GameStatus::Stalemate,
            (true,  true)  => GameStatus::Check,
            (false, true)  => GameStatus::Playing,
        };
    }
}

// ── Status events ─────────────────────────────────────────────────────────────

#[derive(Event)]
pub struct MoveExecutedEvent;

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameState::default())
            .add_event::<MoveExecutedEvent>()
            .add_systems(Update, update_game_status.after(crate::input::InputSet));
    }
}

fn update_game_status(
    mut state: ResMut<GameState>,
    board: Res<Board>,
    mut events: EventReader<MoveExecutedEvent>,
) {
    for _ in events.read() {
        state.update_status(&board);
        match &state.status {
            GameStatus::Checkmate => {
                let winner = state.active_color.opposite();
                info!("Checkmate! {:?} wins.", winner);
            }
            GameStatus::Stalemate => info!("Stalemate! The game is a draw."),
            GameStatus::Check     => info!("{:?} is in check!", state.active_color),
            GameStatus::Playing   => {}
            GameStatus::Draw      => {}
        }
    }
}
