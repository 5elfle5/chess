use bevy::prelude::*;
use crate::pieces::{PieceColor, PieceType};

pub const BOARD_SIZE: usize = 8;
pub const SQUARE_SIZE: f32 = 80.0;
/// Left edge of the board in world space (centers 640px board in 720px window)
pub const BOARD_OFFSET_X: f32 = -320.0;
/// Bottom edge of the board in world space (shifts board down to leave ~60px header above)
pub const BOARD_OFFSET_Y: f32 = -340.0;

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    pub file: usize, // 0 = a-file
    pub rank: usize, // 0 = rank 1 (white back rank)
}

impl Position {
    pub fn new(file: usize, rank: usize) -> Self {
        Self { file, rank }
    }

    pub fn is_valid(file: i32, rank: i32) -> bool {
        file >= 0 && file < 8 && rank >= 0 && rank < 8
    }

    pub fn from_i32(file: i32, rank: i32) -> Option<Self> {
        if Self::is_valid(file, rank) {
            Some(Self { file: file as usize, rank: rank as usize })
        } else {
            None
        }
    }

    /// Convert board position to world translation.
    pub fn to_world(self) -> Vec3 {
        let x = BOARD_OFFSET_X + self.file as f32 * SQUARE_SIZE + SQUARE_SIZE / 2.0;
        let y = BOARD_OFFSET_Y + self.rank as f32 * SQUARE_SIZE + SQUARE_SIZE / 2.0;
        Vec3::new(x, y, 0.0)
    }
}

// ── Board resource ────────────────────────────────────────────────────────────

pub type Square = Option<(PieceType, PieceColor)>;

#[derive(Resource, Clone)]
pub struct Board {
    /// squares[rank][file]
    pub squares: [[Square; BOARD_SIZE]; BOARD_SIZE],
}

impl Default for Board {
    fn default() -> Self {
        Self { squares: [[None; BOARD_SIZE]; BOARD_SIZE] }
    }
}

impl Board {
    pub fn get(&self, pos: Position) -> Square {
        self.squares[pos.rank][pos.file]
    }

    pub fn set(&mut self, pos: Position, square: Square) {
        self.squares[pos.rank][pos.file] = square;
    }

    #[allow(dead_code)]
    pub fn move_piece(&mut self, from: Position, to: Position) {
        let piece = self.squares[from.rank][from.file].take();
        self.squares[to.rank][to.file] = piece;
    }

    pub fn setup_initial_position(&mut self) {
        // Back-rank piece order
        let back_rank = [
            PieceType::Rook,
            PieceType::Knight,
            PieceType::Bishop,
            PieceType::Queen,
            PieceType::King,
            PieceType::Bishop,
            PieceType::Knight,
            PieceType::Rook,
        ];

        for file in 0..BOARD_SIZE {
            // White back rank (rank 0)
            self.squares[0][file] = Some((back_rank[file], PieceColor::White));
            // White pawns (rank 1)
            self.squares[1][file] = Some((PieceType::Pawn, PieceColor::White));
            // Black pawns (rank 6)
            self.squares[6][file] = Some((PieceType::Pawn, PieceColor::Black));
            // Black back rank (rank 7)
            self.squares[7][file] = Some((back_rank[file], PieceColor::Black));
        }
    }
}

// ── Components ────────────────────────────────────────────────────────────────

#[derive(Component)]
pub struct BoardSquare {
    pub position: Position,
}

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Board::default())
            .add_systems(Startup, setup_board);
    }
}

fn setup_board(mut commands: Commands) {
    for rank in 0..BOARD_SIZE {
        for file in 0..BOARD_SIZE {
            let pos = Position::new(file, rank);
            let is_light = (file + rank) % 2 == 1;
            let color = if is_light {
                Color::srgb(0.93, 0.86, 0.71) // light square
            } else {
                Color::srgb(0.71, 0.53, 0.39) // dark square
            };
            let world = pos.to_world();

            commands.spawn((
                BoardSquare { position: pos },
                Sprite {
                    color,
                    custom_size: Some(Vec2::splat(SQUARE_SIZE)),
                    ..default()
                },
                Transform::from_translation(Vec3::new(world.x, world.y, 0.0)),
                GlobalTransform::default(),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
            ));
        }
    }
}
