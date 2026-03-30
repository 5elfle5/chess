use crate::board::{Board, Position};
use crate::pieces::{PieceColor, PieceType};
use crate::game::GameState;

// ── Move representation ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChessMove {
    pub from: Position,
    pub to: Position,
    pub promotion: Option<PieceType>,
    pub is_en_passant: bool,
    pub is_castling: bool,
}

impl ChessMove {
    pub fn normal(from: Position, to: Position) -> Self {
        Self { from, to, promotion: None, is_en_passant: false, is_castling: false }
    }

    pub fn promotion(from: Position, to: Position, piece: PieceType) -> Self {
        Self { from, to, promotion: Some(piece), is_en_passant: false, is_castling: false }
    }

    pub fn en_passant(from: Position, to: Position) -> Self {
        Self { from, to, promotion: None, is_en_passant: true, is_castling: false }
    }

    pub fn castling(from: Position, to: Position) -> Self {
        Self { from, to, promotion: None, is_en_passant: false, is_castling: true }
    }
}

// ── Move generation ───────────────────────────────────────────────────────────

/// Generate pseudo-legal moves for the piece at `pos` (does not check for self-check).
pub fn pseudo_legal_moves(board: &Board, state: &GameState, pos: Position) -> Vec<ChessMove> {
    let Some((piece_type, color)) = board.get(pos) else { return vec![] };

    match piece_type {
        PieceType::Pawn   => pawn_moves(board, state, pos, color),
        PieceType::Knight => knight_moves(board, pos, color),
        PieceType::Bishop => sliding_moves(board, pos, color, &BISHOP_DIRS),
        PieceType::Rook   => sliding_moves(board, pos, color, &ROOK_DIRS),
        PieceType::Queen  => sliding_moves(board, pos, color, &QUEEN_DIRS),
        PieceType::King   => king_moves(board, state, pos, color),
    }
}

/// Generate fully legal moves (filters out moves that leave own king in check).
pub fn legal_moves(board: &Board, state: &GameState, pos: Position) -> Vec<ChessMove> {
    let Some((_piece_type, color)) = board.get(pos) else { return vec![] };
    pseudo_legal_moves(board, state, pos)
        .into_iter()
        .filter(|mv| !move_leaves_king_in_check(board, state, mv, color))
        .collect()
}

/// Returns all legal moves for a given color.
pub fn all_legal_moves(board: &Board, state: &GameState, color: PieceColor) -> Vec<ChessMove> {
    let mut moves = Vec::new();
    for rank in 0..8usize {
        for file in 0..8usize {
            let pos = Position::new(file, rank);
            if let Some((_, c)) = board.get(pos) {
                if c == color {
                    moves.extend(legal_moves(board, state, pos));
                }
            }
        }
    }
    moves
}

// ── Apply move ────────────────────────────────────────────────────────────────

/// Apply a move to the board and update game state. Returns a new (Board, GameState).
pub fn apply_move(board: &Board, state: &GameState, mv: &ChessMove) -> (Board, GameState) {
    let mut new_board = board.clone();
    let mut new_state = state.clone();

    let (piece_type, color) = new_board.get(mv.from).unwrap();

    // En passant capture
    if mv.is_en_passant {
        let captured_rank = mv.from.rank; // same rank as the moving pawn
        let captured_pos = Position::new(mv.to.file, captured_rank);
        new_board.set(captured_pos, None);
    }

    // Castling: move the rook as well
    if mv.is_castling {
        let rank = mv.from.rank;
        let (rook_from_file, rook_to_file) = if mv.to.file > mv.from.file {
            (7, 5) // kingside
        } else {
            (0, 3) // queenside
        };
        let rook = new_board.get(Position::new(rook_from_file, rank));
        new_board.set(Position::new(rook_from_file, rank), None);
        new_board.set(Position::new(rook_to_file, rank), rook);
    }

    // Move the piece
    new_board.set(mv.from, None);
    let placed = if let Some(promo) = mv.promotion {
        Some((promo, color))
    } else {
        Some((piece_type, color))
    };
    new_board.set(mv.to, placed);

    // Update castling rights
    update_castling_rights(&mut new_state, mv, piece_type, color);

    // Update en passant target
    new_state.en_passant_target = None;
    if piece_type == PieceType::Pawn {
        let rank_diff = mv.to.rank as i32 - mv.from.rank as i32;
        if rank_diff.abs() == 2 {
            let ep_rank = ((mv.from.rank + mv.to.rank) / 2) as usize;
            new_state.en_passant_target = Some(Position::new(mv.to.file, ep_rank));
        }
    }

    // Switch turn
    new_state.active_color = color.opposite();

    (new_board, new_state)
}

fn update_castling_rights(state: &mut GameState, mv: &ChessMove, piece: PieceType, color: PieceColor) {
    match color {
        PieceColor::White => {
            if piece == PieceType::King {
                state.white_can_castle_kingside = false;
                state.white_can_castle_queenside = false;
            }
            if mv.from.file == 7 && mv.from.rank == 0 { state.white_can_castle_kingside = false; }
            if mv.from.file == 0 && mv.from.rank == 0 { state.white_can_castle_queenside = false; }
        }
        PieceColor::Black => {
            if piece == PieceType::King {
                state.black_can_castle_kingside = false;
                state.black_can_castle_queenside = false;
            }
            if mv.from.file == 7 && mv.from.rank == 7 { state.black_can_castle_kingside = false; }
            if mv.from.file == 0 && mv.from.rank == 7 { state.black_can_castle_queenside = false; }
        }
    }
    // Also revoke if rook square is captured
    if mv.to.file == 7 && mv.to.rank == 0 { state.white_can_castle_kingside = false; }
    if mv.to.file == 0 && mv.to.rank == 0 { state.white_can_castle_queenside = false; }
    if mv.to.file == 7 && mv.to.rank == 7 { state.black_can_castle_kingside = false; }
    if mv.to.file == 0 && mv.to.rank == 7 { state.black_can_castle_queenside = false; }
}

// ── Check detection ───────────────────────────────────────────────────────────

pub fn is_in_check(board: &Board, state: &GameState, color: PieceColor) -> bool {
    let king_pos = find_king(board, color);
    let Some(king_pos) = king_pos else { return false };
    is_square_attacked(board, state, king_pos, color.opposite())
}

fn move_leaves_king_in_check(board: &Board, state: &GameState, mv: &ChessMove, color: PieceColor) -> bool {
    let (new_board, new_state) = apply_move(board, state, mv);
    is_in_check(&new_board, &new_state, color)
}

/// Returns true if `square` is attacked by any piece of `attacker_color`.
pub fn is_square_attacked(board: &Board, _state: &GameState, square: Position, attacker_color: PieceColor) -> bool {
    // Check pawn attacks
    let pawn_dir: i32 = if attacker_color == PieceColor::White { -1 } else { 1 };
    for df in [-1i32, 1] {
        let af = square.file as i32 + df;
        let ar = square.rank as i32 + pawn_dir;
        if let Some(p) = Position::from_i32(af, ar) {
            if let Some((PieceType::Pawn, c)) = board.get(p) {
                if c == attacker_color { return true; }
            }
        }
    }
    // Knight attacks
    for (df, dr) in [(-2,-1),(-2,1),(-1,-2),(-1,2),(1,-2),(1,2),(2,-1),(2,1)] {
        let af = square.file as i32 + df;
        let ar = square.rank as i32 + dr;
        if let Some(p) = Position::from_i32(af, ar) {
            if let Some((PieceType::Knight, c)) = board.get(p) {
                if c == attacker_color { return true; }
            }
        }
    }
    // Sliding pieces
    for (df, dr) in &BISHOP_DIRS {
        if ray_attack(board, square, *df, *dr, attacker_color, &[PieceType::Bishop, PieceType::Queen]) {
            return true;
        }
    }
    for (df, dr) in &ROOK_DIRS {
        if ray_attack(board, square, *df, *dr, attacker_color, &[PieceType::Rook, PieceType::Queen]) {
            return true;
        }
    }
    // King attacks
    for (df, dr) in &QUEEN_DIRS {
        let af = square.file as i32 + df;
        let ar = square.rank as i32 + dr;
        if let Some(p) = Position::from_i32(af, ar) {
            if let Some((PieceType::King, c)) = board.get(p) {
                if c == attacker_color { return true; }
            }
        }
    }
    false
}

fn ray_attack(board: &Board, from: Position, df: i32, dr: i32, attacker: PieceColor, types: &[PieceType]) -> bool {
    let mut f = from.file as i32 + df;
    let mut r = from.rank as i32 + dr;
    while let Some(p) = Position::from_i32(f, r) {
        if let Some((pt, c)) = board.get(p) {
            if c == attacker && types.contains(&pt) { return true; }
            return false; // blocked
        }
        f += df;
        r += dr;
    }
    false
}

fn find_king(board: &Board, color: PieceColor) -> Option<Position> {
    for rank in 0..8usize {
        for file in 0..8usize {
            let pos = Position::new(file, rank);
            if let Some((PieceType::King, c)) = board.get(pos) {
                if c == color { return Some(pos); }
            }
        }
    }
    None
}

// ── Direction tables ──────────────────────────────────────────────────────────

const BISHOP_DIRS: [(i32, i32); 4] = [(-1,-1),(-1,1),(1,-1),(1,1)];
const ROOK_DIRS:   [(i32, i32); 4] = [(-1,0),(1,0),(0,-1),(0,1)];
const QUEEN_DIRS:  [(i32, i32); 8] = [(-1,-1),(-1,1),(1,-1),(1,1),(-1,0),(1,0),(0,-1),(0,1)];

// ── Individual piece move generators ─────────────────────────────────────────

fn pawn_moves(board: &Board, state: &GameState, pos: Position, color: PieceColor) -> Vec<ChessMove> {
    let mut moves = Vec::new();
    let dir: i32 = if color == PieceColor::White { 1 } else { -1 };
    let start_rank: usize = if color == PieceColor::White { 1 } else { 6 };
    let promo_rank: usize = if color == PieceColor::White { 7 } else { 0 };

    let f = pos.file as i32;
    let r = pos.rank as i32;

    // Single push
    if let Some(to) = Position::from_i32(f, r + dir) {
        if board.get(to).is_none() {
            if to.rank == promo_rank {
                for pt in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                    moves.push(ChessMove::promotion(pos, to, pt));
                }
            } else {
                moves.push(ChessMove::normal(pos, to));
            }
            // Double push from start
            if pos.rank == start_rank {
                if let Some(to2) = Position::from_i32(f, r + dir * 2) {
                    if board.get(to2).is_none() {
                        moves.push(ChessMove::normal(pos, to2));
                    }
                }
            }
        }
    }

    // Captures
    for df in [-1i32, 1] {
        let Some(to) = Position::from_i32(f + df, r + dir) else { continue };
        let is_ep = state.en_passant_target == Some(to);

        if let Some((_, cap_color)) = board.get(to) {
            if cap_color != color {
                if to.rank == promo_rank {
                    for pt in [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight] {
                        moves.push(ChessMove::promotion(pos, to, pt));
                    }
                } else {
                    moves.push(ChessMove::normal(pos, to));
                }
            }
        } else if is_ep {
            moves.push(ChessMove::en_passant(pos, to));
        }
    }

    moves
}

fn knight_moves(board: &Board, pos: Position, color: PieceColor) -> Vec<ChessMove> {
    let mut moves = Vec::new();
    let f = pos.file as i32;
    let r = pos.rank as i32;
    for (df, dr) in [(-2,-1),(-2,1),(-1,-2),(-1,2),(1,-2),(1,2),(2,-1),(2,1)] {
        if let Some(to) = Position::from_i32(f + df, r + dr) {
            if board.get(to).map_or(true, |(_, c)| c != color) {
                moves.push(ChessMove::normal(pos, to));
            }
        }
    }
    moves
}

fn sliding_moves(board: &Board, pos: Position, color: PieceColor, dirs: &[(i32, i32)]) -> Vec<ChessMove> {
    let mut moves = Vec::new();
    for (df, dr) in dirs {
        let mut f = pos.file as i32 + df;
        let mut r = pos.rank as i32 + dr;
        while let Some(to) = Position::from_i32(f, r) {
            match board.get(to) {
                None => { moves.push(ChessMove::normal(pos, to)); }
                Some((_, c)) if c != color => { moves.push(ChessMove::normal(pos, to)); break; }
                _ => break,
            }
            f += df;
            r += dr;
        }
    }
    moves
}

fn king_moves(board: &Board, state: &GameState, pos: Position, color: PieceColor) -> Vec<ChessMove> {
    let mut moves = Vec::new();
    let f = pos.file as i32;
    let r = pos.rank as i32;

    for (df, dr) in &QUEEN_DIRS {
        if let Some(to) = Position::from_i32(f + df, r + dr) {
            if board.get(to).map_or(true, |(_, c)| c != color) {
                moves.push(ChessMove::normal(pos, to));
            }
        }
    }

    // Castling
    let back_rank = if color == PieceColor::White { 0 } else { 7 };
    let in_check = is_in_check(board, state, color);

    if !in_check && pos.rank == back_rank && pos.file == 4 {
        // Kingside
        let can_ks = if color == PieceColor::White { state.white_can_castle_kingside } else { state.black_can_castle_kingside };
        if can_ks {
            let f5 = Position::new(5, back_rank);
            let f6 = Position::new(6, back_rank);
            let rook_sq = Position::new(7, back_rank);
            if board.get(f5).is_none() && board.get(f6).is_none()
                && matches!(board.get(rook_sq), Some((PieceType::Rook, _)))
                && !is_square_attacked(board, state, f5, color.opposite())
                && !is_square_attacked(board, state, f6, color.opposite())
            {
                moves.push(ChessMove::castling(pos, f6));
            }
        }
        // Queenside
        let can_qs = if color == PieceColor::White { state.white_can_castle_queenside } else { state.black_can_castle_queenside };
        if can_qs {
            let f3 = Position::new(3, back_rank);
            let f2 = Position::new(2, back_rank);
            let f1 = Position::new(1, back_rank);
            let rook_sq = Position::new(0, back_rank);
            if board.get(f3).is_none() && board.get(f2).is_none() && board.get(f1).is_none()
                && matches!(board.get(rook_sq), Some((PieceType::Rook, _)))
                && !is_square_attacked(board, state, f3, color.opposite())
                && !is_square_attacked(board, state, f2, color.opposite())
            {
                moves.push(ChessMove::castling(pos, f2));
            }
        }
    }

    moves
}
