//! MCP (Model Context Protocol) HTTP server embedded in the chess app.
//!
//! Exposes the running game to Claude Code (or any MCP HTTP client) on
//! `http://127.0.0.1:9090/mcp`.
//!
//! Architecture:
//! - A background thread runs a tiny_http server.
//! - `SharedState` holds an `Arc<Mutex<Snapshot>>` (Bevy writes each frame,
//!   HTTP reads) and an `Arc<Mutex<VecDeque<PendingMove>>>` (HTTP pushes,
//!   Bevy drains each frame).
//! - The HTTP thread blocks on a oneshot reply channel per move so the
//!   client sees the move outcome synchronously.

use bevy::prelude::*;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use crate::board::{Board, Position, BOARD_SIZE};
use crate::game::{GameState, GameStatus, MoveExecutedEvent};
use crate::input::execute_move;
use crate::moves::{all_legal_moves, ChessMove};
use crate::pieces::{Piece, PieceColor, PieceTextures, PieceType};

pub const MCP_BIND_ADDR: &str = "127.0.0.1:9090";

// ── Shared state ──────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct Snapshot {
    board_text: String,
    active_color: String,
    status: String,
    legal_moves: Vec<String>,
}

struct PendingMove {
    from: Position,
    to: Position,
    promotion: Option<PieceType>,
    reply: mpsc::SyncSender<Result<String, String>>,
}

#[derive(Resource, Clone)]
pub struct McpShared {
    snapshot: Arc<Mutex<Snapshot>>,
    pending: Arc<Mutex<VecDeque<PendingMove>>>,
}

// ── Plugin ────────────────────────────────────────────────────────────────────

pub struct McpPlugin;

impl Plugin for McpPlugin {
    fn build(&self, app: &mut App) {
        let shared = McpShared {
            snapshot: Arc::new(Mutex::new(Snapshot::default())),
            pending: Arc::new(Mutex::new(VecDeque::new())),
        };

        // Spawn the HTTP server thread.
        let server_shared = shared.clone();
        thread::spawn(move || {
            if let Err(e) = run_http_server(server_shared) {
                eprintln!("[mcp] server error: {e}");
            }
        });

        app.insert_resource(shared).add_systems(
            Update,
            (publish_snapshot, process_pending_moves).after(crate::input::InputSet),
        );
    }
}

// ── Bevy systems ──────────────────────────────────────────────────────────────

fn publish_snapshot(shared: Res<McpShared>, board: Res<Board>, state: Res<GameState>) {
    let snap = build_snapshot(&board, &state);
    if let Ok(mut guard) = shared.snapshot.lock() {
        *guard = snap;
    }
}

fn process_pending_moves(
    shared: Res<McpShared>,
    mut board: ResMut<Board>,
    mut state: ResMut<GameState>,
    mut move_events: EventWriter<MoveExecutedEvent>,
    pieces_query: Query<(Entity, &Piece)>,
    mut commands: Commands,
    textures: Res<PieceTextures>,
) {
    // Drain the queue.
    let pending: Vec<PendingMove> = {
        let Ok(mut q) = shared.pending.lock() else { return };
        q.drain(..).collect()
    };

    for req in pending {
        let result = try_apply_move(
            &req,
            board.as_mut(),
            state.as_mut(),
            &mut move_events,
            &pieces_query,
            &mut commands,
            &textures,
        );
        let _ = req.reply.send(result);
    }
}

fn try_apply_move(
    req: &PendingMove,
    board: &mut Board,
    state: &mut GameState,
    move_events: &mut EventWriter<MoveExecutedEvent>,
    pieces_query: &Query<(Entity, &Piece)>,
    commands: &mut Commands,
    textures: &PieceTextures,
) -> Result<String, String> {
    if matches!(state.status, GameStatus::Checkmate | GameStatus::Stalemate) {
        return Err(format!("Game is over ({:?})", state.status));
    }

    // Find the matching legal move.
    let legal = all_legal_moves(board, state, state.active_color);
    let mut candidates: Vec<ChessMove> = legal
        .into_iter()
        .filter(|m| m.from == req.from && m.to == req.to)
        .collect();

    if candidates.is_empty() {
        return Err(format!(
            "Illegal move: {}{} is not a legal move for {:?}",
            algebraic(req.from),
            algebraic(req.to),
            state.active_color
        ));
    }

    // Handle promotion disambiguation.
    let mv = if candidates.len() > 1 {
        // Promotion: multiple moves share from/to, differ in promotion piece.
        let promo = req
            .promotion
            .ok_or_else(|| "Promotion required; specify `promotion` as q/r/b/n".to_string())?;
        candidates
            .into_iter()
            .find(|m| m.promotion == Some(promo))
            .ok_or_else(|| format!("No legal promotion to {:?}", promo))?
    } else {
        candidates.remove(0)
    };

    execute_move(
        board,
        state,
        &mv,
        move_events,
        pieces_query,
        commands,
        textures,
    );

    // Build confirmation text from the snapshot we can rebuild fresh.
    // Note: update_status runs in a later system, so `status` here reflects the
    // pre-move state (about to be recomputed). We report the move itself.
    Ok(format!(
        "Move applied: {}{}{}",
        algebraic(mv.from),
        algebraic(mv.to),
        match mv.promotion {
            Some(PieceType::Queen) => "q",
            Some(PieceType::Rook) => "r",
            Some(PieceType::Bishop) => "b",
            Some(PieceType::Knight) => "n",
            _ => "",
        }
    ))
}

// ── Snapshot rendering ────────────────────────────────────────────────────────

fn build_snapshot(board: &Board, state: &GameState) -> Snapshot {
    Snapshot {
        board_text: render_board(board),
        active_color: format!("{:?}", state.active_color),
        status: format!("{:?}", state.status),
        legal_moves: all_legal_moves(board, state, state.active_color)
            .iter()
            .map(move_to_string)
            .collect(),
    }
}

fn render_board(board: &Board) -> String {
    let mut out = String::new();
    out.push_str("  a b c d e f g h\n");
    for rank in (0..BOARD_SIZE).rev() {
        out.push_str(&format!("{} ", rank + 1));
        for file in 0..BOARD_SIZE {
            let ch = match board.get(Position::new(file, rank)) {
                None => '.',
                Some((pt, color)) => piece_char(pt, color),
            };
            out.push(ch);
            out.push(' ');
        }
        out.push_str(&format!("{}\n", rank + 1));
    }
    out.push_str("  a b c d e f g h\n");
    out
}

fn piece_char(pt: PieceType, color: PieceColor) -> char {
    let c = match pt {
        PieceType::King => 'k',
        PieceType::Queen => 'q',
        PieceType::Rook => 'r',
        PieceType::Bishop => 'b',
        PieceType::Knight => 'n',
        PieceType::Pawn => 'p',
    };
    if color == PieceColor::White {
        c.to_ascii_uppercase()
    } else {
        c
    }
}

fn algebraic(p: Position) -> String {
    let file = (b'a' + p.file as u8) as char;
    let rank = (b'1' + p.rank as u8) as char;
    format!("{file}{rank}")
}

fn move_to_string(mv: &ChessMove) -> String {
    let mut s = format!("{}{}", algebraic(mv.from), algebraic(mv.to));
    if let Some(pt) = mv.promotion {
        s.push(match pt {
            PieceType::Queen => 'q',
            PieceType::Rook => 'r',
            PieceType::Bishop => 'b',
            PieceType::Knight => 'n',
            _ => '?',
        });
    }
    s
}

fn parse_square(s: &str) -> Option<Position> {
    let bytes = s.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let file = bytes[0].to_ascii_lowercase();
    let rank = bytes[1];
    if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
        return None;
    }
    Some(Position::new((file - b'a') as usize, (rank - b'1') as usize))
}

fn parse_promotion(s: &str) -> Option<PieceType> {
    match s.chars().next()?.to_ascii_lowercase() {
        'q' => Some(PieceType::Queen),
        'r' => Some(PieceType::Rook),
        'b' => Some(PieceType::Bishop),
        'n' => Some(PieceType::Knight),
        _ => None,
    }
}

// ── HTTP / MCP server ─────────────────────────────────────────────────────────

fn run_http_server(shared: McpShared) -> Result<(), Box<dyn std::error::Error>> {
    let server = tiny_http::Server::http(MCP_BIND_ADDR)
        .map_err(|e| format!("failed to bind {MCP_BIND_ADDR}: {e}"))?;
    info!("[mcp] listening on http://{MCP_BIND_ADDR}/mcp");

    for mut request in server.incoming_requests() {
        // Only accept POST to /mcp (per MCP streamable HTTP transport).
        let url = request.url().to_string();
        let method = request.method().clone();

        let is_mcp = url.starts_with("/mcp");
        let is_post = matches!(method, tiny_http::Method::Post);

        if !is_mcp {
            let _ = request.respond(tiny_http::Response::from_string("not found").with_status_code(404));
            continue;
        }
        if !is_post {
            // Some clients probe with GET; respond 405.
            let _ = request.respond(tiny_http::Response::from_string("method not allowed").with_status_code(405));
            continue;
        }

        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = request.respond(tiny_http::Response::from_string("bad request").with_status_code(400));
            continue;
        }

        let req_json: Value = match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("parse error: {e}") }
                });
                let _ = request.respond(json_response(&resp));
                continue;
            }
        };

        // Notifications (no "id") get 202 Accepted with empty body.
        if req_json.get("id").is_none() {
            let _ = request.respond(
                tiny_http::Response::from_string("").with_status_code(202),
            );
            continue;
        }

        let response = handle_rpc(&shared, &req_json);
        let _ = request.respond(json_response(&response));
    }

    Ok(())
}

fn json_response(v: &Value) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_string(v).unwrap_or_else(|_| "{}".into());
    tiny_http::Response::from_string(body)
        .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
}

fn handle_rpc(shared: &McpShared, req: &Value) -> Value {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);

    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "chess-mcp", "version": "0.1.0" }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": [
                    {
                        "name": "get_board",
                        "description": "Return the current chess board, active color, game status, and the list of all legal moves (in 'e2e4' form).",
                        "inputSchema": {
                            "type": "object",
                            "properties": {},
                            "additionalProperties": false
                        }
                    },
                    {
                        "name": "make_move",
                        "description": "Make a move for the side to move. Provide `from` and `to` as algebraic squares (e.g. 'e2', 'e4'). For pawn promotion include `promotion` as one of 'q','r','b','n'.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "from": { "type": "string", "description": "source square, e.g. 'e2'" },
                                "to":   { "type": "string", "description": "target square, e.g. 'e4'" },
                                "promotion": { "type": "string", "description": "optional: q|r|b|n" }
                            },
                            "required": ["from", "to"],
                            "additionalProperties": false
                        }
                    }
                ]
            }
        }),
        "tools/call" => handle_tool_call(shared, id, &params),
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method not found: {method}") }
        }),
    }
}

fn handle_tool_call(shared: &McpShared, id: Value, params: &Value) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));

    let text_result: Result<String, String> = match name {
        "get_board" => Ok(render_snapshot(shared)),
        "make_move" => handle_make_move(shared, &args),
        other => Err(format!("unknown tool: {other}")),
    };

    match text_result {
        Ok(text) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }
        }),
        Err(err) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": err }],
                "isError": true
            }
        }),
    }
}

fn render_snapshot(shared: &McpShared) -> String {
    let snap = shared
        .snapshot
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_default();
    format!(
        "{}\nActive: {}\nStatus: {}\nLegal moves ({}): {}\n",
        snap.board_text,
        snap.active_color,
        snap.status,
        snap.legal_moves.len(),
        snap.legal_moves.join(", ")
    )
}

fn handle_make_move(shared: &McpShared, args: &Value) -> Result<String, String> {
    let from_s = args
        .get("from")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing `from`".to_string())?;
    let to_s = args
        .get("to")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing `to`".to_string())?;
    let from = parse_square(from_s).ok_or_else(|| format!("bad square: {from_s}"))?;
    let to = parse_square(to_s).ok_or_else(|| format!("bad square: {to_s}"))?;
    let promotion = args
        .get("promotion")
        .and_then(|v| v.as_str())
        .and_then(parse_promotion);

    let (tx, rx) = mpsc::sync_channel::<Result<String, String>>(1);
    {
        let mut q = shared
            .pending
            .lock()
            .map_err(|_| "internal: lock poisoned".to_string())?;
        q.push_back(PendingMove {
            from,
            to,
            promotion,
            reply: tx,
        });
    }

    // Wait for Bevy to process. 5s is generous; normally this is one frame.
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "timed out waiting for game to process move".to_string())?
}
