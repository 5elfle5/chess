use bevy::prelude::*;
use std::collections::HashMap;
use crate::board::{Board, Position, SQUARE_SIZE};

// ── Piece types ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceColor {
    White,
    Black,
}

impl PieceColor {
    pub fn opposite(self) -> PieceColor {
        match self {
            PieceColor::White => PieceColor::Black,
            PieceColor::Black => PieceColor::White,
        }
    }
}

// ── Component ─────────────────────────────────────────────────────────────────

#[derive(Component, Clone, Copy)]
#[allow(dead_code)]
pub struct Piece {
    pub piece_type: PieceType,
    pub color: PieceColor,
    pub position: Position,
}

// ── Texture resource ──────────────────────────────────────────────────────────

#[derive(Resource)]
pub struct PieceTextures {
    handles: HashMap<(PieceType, PieceColor), Handle<Image>>,
}

impl PieceTextures {
    pub fn get(&self, piece_type: PieceType, color: PieceColor) -> Handle<Image> {
        self.handles[&(piece_type, color)].clone()
    }
}

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct PiecesPlugin;

impl Plugin for PiecesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load_textures, spawn_pieces).chain());
    }
}

fn load_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    let entries: &[(PieceType, PieceColor, &str)] = &[
        (PieceType::King,   PieceColor::White, "pieces/wK.png"),
        (PieceType::Queen,  PieceColor::White, "pieces/wQ.png"),
        (PieceType::Rook,   PieceColor::White, "pieces/wR.png"),
        (PieceType::Bishop, PieceColor::White, "pieces/wB.png"),
        (PieceType::Knight, PieceColor::White, "pieces/wN.png"),
        (PieceType::Pawn,   PieceColor::White, "pieces/wP.png"),
        (PieceType::King,   PieceColor::Black, "pieces/bK.png"),
        (PieceType::Queen,  PieceColor::Black, "pieces/bQ.png"),
        (PieceType::Rook,   PieceColor::Black, "pieces/bR.png"),
        (PieceType::Bishop, PieceColor::Black, "pieces/bB.png"),
        (PieceType::Knight, PieceColor::Black, "pieces/bN.png"),
        (PieceType::Pawn,   PieceColor::Black, "pieces/bP.png"),
    ];

    let mut handles = HashMap::new();
    for &(pt, color, path) in entries {
        handles.insert((pt, color), asset_server.load(path));
    }
    commands.insert_resource(PieceTextures { handles });
}

pub fn spawn_pieces(
    mut commands: Commands,
    mut board: ResMut<Board>,
    textures: Res<PieceTextures>,
) {
    board.setup_initial_position();

    for rank in 0..8usize {
        for file in 0..8usize {
            let pos = Position::new(file, rank);
            if let Some((piece_type, color)) = board.get(pos) {
                spawn_piece_at(&mut commands, piece_type, color, pos, &textures);
            }
        }
    }
}

pub fn spawn_piece_at(
    commands: &mut Commands,
    piece_type: PieceType,
    color: PieceColor,
    position: Position,
    textures: &PieceTextures,
) {
    let world = position.to_world();

    commands.spawn((
        Piece { piece_type, color, position },
        Sprite {
            image: textures.get(piece_type, color),
            custom_size: Some(Vec2::splat(SQUARE_SIZE * 0.85)),
            ..default()
        },
        Transform::from_translation(Vec3::new(world.x, world.y, 1.0)),
    ));
}
