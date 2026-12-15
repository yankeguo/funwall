use std::collections::VecDeque;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const LEVELS: &[&str] = &[
    // Level 1: Warm-up (2 boxes)
    "\
#######
#  .  #
#  $  #
#. $@ #
#     #
#######",
    // Level 2: Corridor order (3 boxes)
    "\
########
#   .  #
#  #$  #
# .@$. #
#  $   #
#      #
########",
    // Level 3: Pillar routing (3 boxes)
    "\
#########
# .   . #
#  $#$  #
#   @   #
#  #$   #
#  .    #
#########",
    // Level 4: Hallway ordering (3 boxes)
    "\
########
#   .  #
# $$#  #
# .@$. #
#   #  #
#      #
########",
    // Level 5: Split-chamber logistics (4 boxes)
    "\
#########
#  ..   #
# $$#   #
#  @#   #
#  $ $  #
#   ..  #
#########",
    // Level 6: Diamond vault (4 boxes)
    "\
#########
##  #  ##
# $ . $ #
#  .@.  #
# $ . $ #
##  #  ##
#########",
];

#[derive(Debug, Clone)]
struct UndoState {
    player: (usize, usize),
    boxes: Vec<(usize, usize)>,
    moves: u32,
    pushes: u32,
}

pub struct SokobanGame {
    level_idx: usize,
    levels_required: usize,
    width: usize,
    height: usize,
    walls: Vec<Vec<bool>>,
    goals: Vec<(usize, usize)>,
    boxes: Vec<(usize, usize)>,
    player: (usize, usize),
    moves: u32,
    pushes: u32,
    history: VecDeque<UndoState>,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl SokobanGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let levels_required = match difficulty {
            Difficulty::Easy => 2,
            Difficulty::Normal => 4,
            Difficulty::Hard => LEVELS.len(),
        };
        let target_score = (levels_required as u32) * 150;
        let mut game = Self {
            level_idx: 0,
            levels_required,
            width: 0,
            height: 0,
            walls: Vec::new(),
            goals: Vec::new(),
            boxes: Vec::new(),
            player: (1, 1),
            moves: 0,
            pushes: 0,
            history: VecDeque::new(),
            score: 0,
            target_score,
            status: GameStatus::Playing,
        };
        game.load_level(0);
        game
    }

    fn load_level(&mut self, idx: usize) {
        let raw = LEVELS[idx % LEVELS.len()];
        let lines: Vec<&str> = raw.lines().collect();
        self.height = lines.len();
        self.width = lines.iter().map(|l| l.len()).max().unwrap_or(0);
        self.walls = vec![vec![false; self.width]; self.height];
        self.goals.clear();
        self.boxes.clear();
        self.history.clear();
        self.moves = 0;
        self.pushes = 0;

        for (y, line) in lines.iter().enumerate() {
            for (x, ch) in line.chars().enumerate() {
                match ch {
                    '#' => self.walls[y][x] = true,
                    '.' => self.goals.push((x, y)),
                    '$' => self.boxes.push((x, y)),
                    '*' => {
                        self.goals.push((x, y));
                        self.boxes.push((x, y));
                    }
                    '@' => self.player = (x, y),
                    '+' => {
                        self.goals.push((x, y));
                        self.player = (x, y);
                    }
                    _ => {}
                }
            }
        }
        self.boxes.sort_unstable();
        self.goals.sort_unstable();
    }

    fn is_wall(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return true;
        }
        self.walls[y as usize][x as usize]
    }

    fn boxes_on_goals(&self) -> usize {
        self.boxes.iter().filter(|b| self.goals.contains(b)).count()
    }

    fn is_corner_deadlock_pos(&self, pos: (usize, usize)) -> bool {
        if self.goals.contains(&pos) {
            return false;
        }
        let (x, y) = (pos.0 as i32, pos.1 as i32);
        let up = self.is_wall(x, y - 1);
        let down = self.is_wall(x, y + 1);
        let left = self.is_wall(x - 1, y);
        let right = self.is_wall(x + 1, y);
        (up || down) && (left || right)
    }

    fn has_corner_deadlock(&self) -> bool {
        self.boxes
            .iter()
            .any(|&pos| self.is_corner_deadlock_pos(pos))
    }

    fn try_step(&mut self, dx: i32, dy: i32) {
        let nx = self.player.0 as i32 + dx;
        let ny = self.player.1 as i32 + dy;
        if self.is_wall(nx, ny) {
            return;
        }
        let next = (nx as usize, ny as usize);

        if let Some(box_idx) = self.boxes.iter().position(|&b| b == next) {
            let bx = nx + dx;
            let by = ny + dy;
            if self.is_wall(bx, by) {
                return;
            }
            let box_dest = (bx as usize, by as usize);
            if self.boxes.contains(&box_dest) {
                return;
            }
            self.push_undo();
            self.boxes[box_idx] = box_dest;
            self.boxes.sort_unstable();
            self.player = next;
            self.moves += 1;
            self.pushes += 1;
        } else {
            self.push_undo();
            self.player = next;
            self.moves += 1;
        }

        if !self.boxes.is_empty() && self.boxes_on_goals() == self.boxes.len() {
            self.score += 150;
            if self.level_idx + 1 >= self.levels_required {
                self.status = GameStatus::Won;
            } else {
                self.level_idx += 1;
                self.load_level(self.level_idx);
            }
        }
    }

    fn push_undo(&mut self) {
        if self.history.len() >= 512 {
            self.history.pop_front();
        }
        self.history.push_back(UndoState {
            player: self.player,
            boxes: self.boxes.clone(),
            moves: self.moves,
            pushes: self.pushes,
        });
    }

    fn undo(&mut self) {
        if let Some(prev) = self.history.pop_back() {
            self.player = prev.player;
            self.boxes = prev.boxes;
            self.moves = prev.moves;
            self.pushes = prev.pushes;
        }
    }
}

impl Game for SokobanGame {
    fn kind(&self) -> GameKind {
        GameKind::Sokoban
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD:Push | U:Undo"
    }

    fn objective(&self) -> String {
        format!(
            "Push all boxes ($$) onto targets (..) across {} chambers ({} pts).",
            self.levels_required, self.target_score
        )
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn target_score(&self) -> u32 {
        self.target_score
    }

    fn status(&self) -> GameStatus {
        self.status
    }

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Up => self.try_step(0, -1),
            GameInput::Down => self.try_step(0, 1),
            GameInput::Left => self.try_step(-1, 0),
            GameInput::Right => self.try_step(1, 0),
            GameInput::Undo | GameInput::Backspace => self.undo(),
            GameInput::Restart => self.load_level(self.level_idx),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.level_idx = 0;
        self.score = 0;
        self.status = GameStatus::Playing;
        self.load_level(0);
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // Left arena box: x=1, y=1, w=42, h=14
        let ax = 1usize;
        let ay = 1usize;
        let aw = 42usize;
        let ah = 14usize;
        canvas.draw_box(ax, ay, aw, ah, Color::Cyan);
        canvas.put_str(
            ax + 2,
            ay,
            &format!(
                "[ CHAMBER {}/{} ]",
                self.level_idx + 1,
                self.levels_required
            ),
            Color::Cyan,
            true,
        );

        let map_w = self.width * 2;
        let map_h = self.height;
        let ox = ax + 1 + (aw - 2).saturating_sub(map_w) / 2;
        let oy = ay + 1 + (ah - 2).saturating_sub(map_h) / 2;

        for y in 0..self.height {
            for x in 0..self.width {
                let cx = ox + x * 2;
                let cy = oy + y;
                let pos = (x, y);
                let is_goal = self.goals.contains(&pos);
                let is_box = self.boxes.contains(&pos);
                let is_player = self.player == pos;

                let (glyph, fg, bold) = if self.walls[y][x] {
                    ("##", Color::Blue, false)
                } else if is_player {
                    (if is_goal { "@+" } else { "@@" }, Color::Cyan, true)
                } else if is_box && is_goal {
                    ("**", Color::Green, true)
                } else if is_box {
                    ("$$", Color::Yellow, true)
                } else if is_goal {
                    ("..", Color::Magenta, true)
                } else {
                    ("  ", Color::Default, false)
                };
                canvas.put_str(cx, cy, glyph, fg, bold);
            }
        }

        // Right telemetry box: x=45, y=1, w=30, h=14
        let px = 45usize;
        let py = 1usize;
        canvas.draw_box(px, py, 30, 14, Color::DarkGrey);
        canvas.put_str(px + 2, py, "[ CARGO TELEMETRY ]", Color::White, true);

        canvas.put_str(
            px + 2,
            py + 2,
            &format!(
                "CHAMBER : {:>2} / {:<2}",
                self.level_idx + 1,
                self.levels_required
            ),
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 3,
            &format!(
                "ALIGNED : {:>2} / {:<2}",
                self.boxes_on_goals(),
                self.boxes.len()
            ),
            Color::Green,
            true,
        );
        canvas.put_str_clipped(
            px + 2,
            py + 4,
            26,
            &format!("MOVES   : {:>4} PUSH:{:<4}", self.moves, self.pushes),
            Color::White,
            false,
        );
        if self.has_corner_deadlock() {
            canvas.put_str(
                px + 2,
                py + 5,
                "STATUS  : BOX STUCK! (U/R)",
                Color::Red,
                true,
            );
        } else {
            canvas.put_str(px + 2, py + 5, "STATUS  : ACTIVE", Color::Green, false);
        }

        canvas.put_str(
            px + 2,
            py + 7,
            "------- LEGEND -------",
            Color::DarkGrey,
            false,
        );
        canvas.put_str(px + 2, py + 8, "@@  Operator (You)", Color::Cyan, true);
        canvas.put_str(px + 2, py + 9, "$$  Unaligned crate", Color::Yellow, true);
        canvas.put_str(px + 2, py + 10, "..  Target dock", Color::Magenta, true);
        canvas.put_str(
            px + 2,
            py + 11,
            "**  Crate locked on dock",
            Color::Green,
            true,
        );
        canvas.put_str(
            px + 2,
            py + 12,
            "##  Wall | U:Undo R:Reset",
            Color::DarkGrey,
            false,
        );
    }

    fn extra_status(&self) -> String {
        format!(
            "CH:{}/{} BOX:{}/{}",
            self.level_idx + 1,
            self.levels_required,
            self.boxes_on_goals(),
            self.boxes.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    type SearchState = ((usize, usize), Vec<(usize, usize)>);

    fn is_level_solvable(idx: usize) -> Option<usize> {
        let mut game = SokobanGame::new(Difficulty::Hard);
        game.load_level(idx);
        let start: SearchState = (game.player, game.boxes.clone());
        let mut visited: HashSet<SearchState> = HashSet::new();
        let mut queue = VecDeque::new();
        visited.insert(start.clone());
        queue.push_back((start, 0usize));

        while let Some(((player, boxes), dist)) = queue.pop_front() {
            if boxes.iter().all(|b| game.goals.contains(b)) {
                return Some(dist);
            }
            if visited.len() > 400_000 {
                return None;
            }
            for (dx, dy) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
                let nx = player.0 as i32 + dx;
                let ny = player.1 as i32 + dy;
                if game.is_wall(nx, ny) {
                    continue;
                }
                let next_p = (nx as usize, ny as usize);
                let mut next_boxes = boxes.clone();
                if let Some(bi) = next_boxes.iter().position(|&b| b == next_p) {
                    let bx = nx + dx;
                    let by = ny + dy;
                    if game.is_wall(bx, by) {
                        continue;
                    }
                    let bdest = (bx as usize, by as usize);
                    if next_boxes.contains(&bdest) || game.is_corner_deadlock_pos(bdest) {
                        continue;
                    }
                    next_boxes[bi] = bdest;
                    next_boxes.sort_unstable();
                }
                let state = (next_p, next_boxes);
                if visited.insert(state.clone()) {
                    queue.push_back((state, dist + 1));
                }
            }
        }
        None
    }

    #[test]
    fn all_sokoban_levels_are_valid_and_solvable() {
        for idx in 0..LEVELS.len() {
            let mut game = SokobanGame::new(Difficulty::Hard);
            game.load_level(idx);
            assert_ne!(game.boxes.len(), 0);
            assert_eq!(game.boxes.len(), game.goals.len());
            assert!(!game.is_wall(game.player.0 as i32, game.player.1 as i32));
            assert!(!game.boxes.contains(&game.player));

            let steps = is_level_solvable(idx);
            assert!(
                steps.is_some_and(|s| s >= 4),
                "Sokoban level {} must be solvable (got {steps:?})",
                idx + 1
            );
        }
    }

    #[test]
    fn undo_restores_previous_state_and_detects_corner_deadlock() {
        let mut game = SokobanGame::new(Difficulty::Easy);
        let start_player = game.player;
        let start_boxes = game.boxes.clone();
        assert!(!game.has_corner_deadlock());

        game.handle_input(GameInput::Left);
        assert_ne!(game.player, start_player);
        game.handle_input(GameInput::Undo);
        assert_eq!(game.player, start_player);
        assert_eq!(game.boxes, start_boxes);

        // Place a box in top-left corner (1, 1) which is not a goal
        game.boxes[0] = (1, 1);
        assert!(game.has_corner_deadlock());
    }
}
