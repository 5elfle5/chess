# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
# Build
cargo build

# Run the game
cargo run

# Run with optimizations (much faster rendering)
cargo run --release

# Check for errors without linking
cargo check

# Lint
cargo clippy

# Run tests
cargo test

# Run a single test
cargo test <test_name>
```

## Architecture

This is a Bevy ECS chess game. All game logic is organized as Bevy plugins, each in its own module.

### ECS Data Model

**Resources** (global singletons):
- `Board` (`board.rs`) — authoritative game board: `[[Option<(PieceType, PieceColor)>; 8]; 8]`. All move logic reads/writes this.
- `GameState` (`game.rs`) — active color, en passant target square, castling rights (4 booleans), game status, halfmove/fullmove clocks.
- `SelectionState` (`ui.rs`) — currently selected square and the list of legal moves for that piece.

**Components**:
- `BoardSquare` (`board.rs`) — marks the 64 background square sprites.
- `Piece` (`pieces.rs`) — marks piece sprites; carries `PieceType` and `PieceColor`.
- `HighlightDot` (`ui.rs`) — semi-transparent overlay sprites showing valid move targets.

**Events**:
- `MoveExecutedEvent` — fired by `InputPlugin` after a move is applied; consumed by `GamePlugin` to update game status and by `PiecesPlugin` to re-render pieces.

### Module Responsibilities

| Module | Plugin | Responsibility |
|--------|--------|----------------|
| `board.rs` | `BoardPlugin` | Spawn 64 square sprites, `Position ↔ world coords`, `Board` resource |
| `pieces.rs` | `PiecesPlugin` | Spawn/despawn piece sprites; listens to `MoveExecutedEvent` to re-render |
| `moves.rs` | — | Pure logic: move generation, `apply_move`, `is_in_check`, `all_legal_moves` |
| `game.rs` | `GamePlugin` | `GameState` resource; detect check/checkmate/stalemate on `MoveExecutedEvent` |
| `input.rs` | `InputPlugin` | Mouse clicks → select piece → execute move → fire `MoveExecutedEvent` |
| `ui.rs` | `UiPlugin` | `SelectionState`; highlight selected square (green) and valid targets (blue dots); status bar text |

### Move Flow

1. Player clicks → `InputPlugin` detects click on a `BoardSquare`
2. If a friendly piece is there, compute `all_legal_moves` and store in `SelectionState`
3. Player clicks a valid target square → `InputPlugin` calls `apply_move` (returns new `Board` + `GameState`), despawns all pieces, fires `MoveExecutedEvent`
4. `PiecesPlugin` re-spawns all pieces from the new `Board`
5. `GamePlugin` checks for check/checkmate/stalemate and updates `GameState.status`
6. `UiPlugin` updates highlights and status bar text

### Coordinate System

- Board positions: `Position { file: 0–7, rank: 0–7 }` where file 0 = a-file, rank 0 = rank 1 (White's back rank)
- World coords: `Position::to_world()` maps to pixel coordinates centered on screen (720×720 window, 80px per square)

### Special Move Handling

All special moves are implemented in `moves.rs`:
- **En passant**: tracked via `GameState.en_passant_target`
- **Castling**: rights tracked as four booleans; `apply_move` moves both king and rook
- **Promotion**: always promotes to Queen currently (extend in `moves.rs` → `apply_move`)
