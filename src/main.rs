use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode},
    execute, queue,
    style::{
        Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor,
        SetForegroundColor,
    },
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use rand::Rng;
use std::collections::VecDeque;
use std::io::{self, Write, stdout};

const W: usize = 20;
const H: usize = 14;
const MINES: usize = 35;
const ITEM_CHANCE: u32 = 28;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Hidden,
    Revealed,
    Flagged,
}

#[derive(Clone, Copy, PartialEq)]
enum Content {
    Safe(u8),
    Mine,
}

#[derive(Clone)]
struct Cell {
    content: Content,
    state: State,
}

impl Cell {
    fn blank() -> Self {
        Cell {
            content: Content::Safe(0),
            state: State::Hidden,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Shield,
    Probe,
    Radar,
    DefuseKit,
}

const ALL_ITEMS: [Item; 4] = [Item::Shield, Item::Probe, Item::Radar, Item::DefuseKit];

impl Item {
    fn name(self) -> &'static str {
        match self {
            Item::Shield => "Escudo",
            Item::Probe => "Sonda",
            Item::Radar => "Radar",
            Item::DefuseKit => "Kit Defuse",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            Item::Shield => "Sobrevive 1 mina",
            Item::Probe => "Revela celula segura",
            Item::Radar => "Minas na area 5x5",
            Item::DefuseKit => "Desativa mina no cursor",
        }
    }
}

#[derive(PartialEq)]
enum Phase {
    Playing,
    Won,
    Lost,
}

struct Game {
    grid: Vec<Vec<Cell>>,
    cx: usize,
    cy: usize,
    inv: [u32; 4],
    log: VecDeque<String>,
    phase: Phase,
    first: bool,
    shield: bool,
    radar_cells: Vec<(usize, usize)>,
    radar_moves: u8,
    defuse_mode: bool,
    score: u32,
    safe_count: usize,
}

impl Game {
    fn new() -> Self {
        let safe_count = W * H - MINES;
        Game {
            grid: vec![vec![Cell::blank(); W]; H],
            cx: W / 2,
            cy: H / 2,
            inv: [0; 4],
            log: VecDeque::new(),
            phase: Phase::Playing,
            first: true,
            shield: false,
            radar_cells: Vec::new(),
            radar_moves: 0,
            defuse_mode: false,
            score: 0,
            safe_count,
        }
    }

    fn place_mines(&mut self, sx: usize, sy: usize) {
        let mut rng = rand::thread_rng();
        let mut placed = 0;
        while placed < MINES {
            let x = rng.gen_range(0..W);
            let y = rng.gen_range(0..H);
            if (x as i32 - sx as i32).abs() <= 1 && (y as i32 - sy as i32).abs() <= 1 {
                continue;
            }
            if self.grid[y][x].content == Content::Mine {
                continue;
            }
            self.grid[y][x].content = Content::Mine;
            placed += 1;
        }
        self.recalc();
    }

    fn recalc(&mut self) {
        for y in 0..H {
            for x in 0..W {
                if self.grid[y][x].content == Content::Mine {
                    continue;
                }
                let n = self.adj_mines(x, y);
                self.grid[y][x].content = Content::Safe(n);
            }
        }
    }

    fn adj_mines(&self, x: usize, y: usize) -> u8 {
        let mut n = 0u8;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32 {
                    if self.grid[ny as usize][nx as usize].content == Content::Mine {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    fn reveal(&mut self, x: usize, y: usize) {
        if self.grid[y][x].state != State::Hidden {
            return;
        }
        if self.first {
            self.place_mines(x, y);
            self.first = false;
        }
        match self.grid[y][x].content {
            Content::Mine => {
                if self.shield {
                    self.shield = false;
                    self.grid[y][x].content = Content::Safe(self.adj_mines(x, y));
                    self.grid[y][x].state = State::Revealed;
                    self.recalc();
                    self.safe_count -= 1;
                    self.score += 60;
                    self.push_log("ESCUDO absorveu a explosao!".into());
                    self.maybe_drop();
                    self.tick_radar();
                    self.check_win();
                } else {
                    self.grid[y][x].state = State::Revealed;
                    self.phase = Phase::Lost;
                    for row in &mut self.grid {
                        for c in row {
                            if c.content == Content::Mine {
                                c.state = State::Revealed;
                            }
                        }
                    }
                }
            }
            Content::Safe(0) => {
                self.grid[y][x].state = State::Revealed;
                self.safe_count = self.safe_count.saturating_sub(1);
                self.score += 10;
                self.maybe_drop();
                self.flood(x, y);
                self.tick_radar();
                self.check_win();
            }
            Content::Safe(_) => {
                self.grid[y][x].state = State::Revealed;
                self.safe_count = self.safe_count.saturating_sub(1);
                self.score += 10;
                self.maybe_drop();
                self.tick_radar();
                self.check_win();
            }
        }
    }

    fn flood(&mut self, x: usize, y: usize) {
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32 {
                        let (nx, ny) = (nx as usize, ny as usize);
                        if self.grid[ny][nx].state == State::Hidden {
                            self.grid[ny][nx].state = State::Revealed;
                            self.safe_count = self.safe_count.saturating_sub(1);
                            self.score += 10;
                            self.maybe_drop();
                            if self.grid[ny][nx].content == Content::Safe(0) {
                                stack.push((nx, ny));
                            }
                        }
                    }
                }
            }
        }
    }

    fn tick_radar(&mut self) {
        if self.radar_moves > 0 {
            self.radar_moves -= 1;
            if self.radar_moves == 0 {
                self.radar_cells.clear();
            }
        }
    }

    fn maybe_drop(&mut self) {
        let mut rng = rand::thread_rng();
        if rng.gen_range(0..100) < ITEM_CHANCE {
            let i = rng.gen_range(0..4usize);
            self.inv[i] += 1;
            self.push_log(format!("+1 {}!", ALL_ITEMS[i].name()));
        }
    }

    fn check_win(&mut self) {
        let remaining = self.grid.iter().flatten()
            .filter(|c| c.content != Content::Mine && c.state == State::Hidden)
            .count();
        if remaining == 0 {
            self.phase = Phase::Won;
            self.score += 300;
            self.push_log(format!("VITORIA! Pontos finais: {}", self.score));
        }
    }

    fn use_item(&mut self, slot: usize) {
        if self.inv[slot] == 0 {
            self.push_log(format!("Sem {} no inventario.", ALL_ITEMS[slot].name()));
            return;
        }
        match ALL_ITEMS[slot] {
            Item::Shield => {
                if self.shield {
                    self.push_log("Escudo ja esta ativo.".into());
                    return;
                }
                self.inv[slot] -= 1;
                self.shield = true;
                self.push_log("Escudo ativado! Proxima mina sera absorvida.".into());
            }
            Item::Probe => {
                if let Some((px, py)) = self.probe_target() {
                    self.inv[slot] -= 1;
                    self.reveal(px, py);
                    self.push_log(format!("Sonda revelou ({}, {}).", px + 1, py + 1));
                } else {
                    self.push_log("Nenhum alvo seguro encontrado.".into());
                }
            }
            Item::Radar => {
                self.inv[slot] -= 1;
                self.radar_cells.clear();
                let (cx, cy) = (self.cx as i32, self.cy as i32);
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let nx = cx + dx;
                        let ny = cy + dy;
                        if nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32 {
                            let (nx, ny) = (nx as usize, ny as usize);
                            if self.grid[ny][nx].content == Content::Mine {
                                self.radar_cells.push((nx, ny));
                            }
                        }
                    }
                }
                self.radar_moves = 3;
                let count = self.radar_cells.len();
                self.push_log(format!("Radar: {} minas detectadas. Dura 3 jogadas.", count));
            }
            Item::DefuseKit => {
                self.inv[slot] -= 1;
                self.defuse_mode = true;
                self.push_log("Modo defuse: mova o cursor e pressione Space.".into());
            }
        }
    }

    fn probe_target(&self) -> Option<(usize, usize)> {
        let mut best: Vec<(usize, usize)> = Vec::new();
        for y in 0..H {
            for x in 0..W {
                let c = &self.grid[y][x];
                if c.state != State::Hidden || c.content == Content::Mine {
                    continue;
                }
                let near_revealed = (-1i32..=1).any(|dy| {
                    (-1i32..=1).any(|dx| {
                        if dx == 0 && dy == 0 {
                            return false;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        nx >= 0
                            && ny >= 0
                            && nx < W as i32
                            && ny < H as i32
                            && self.grid[ny as usize][nx as usize].state == State::Revealed
                    })
                });
                if near_revealed {
                    best.push((x, y));
                }
            }
        }
        if best.is_empty() {
            return self
                .grid
                .iter()
                .enumerate()
                .flat_map(|(y, row)| {
                    row.iter()
                        .enumerate()
                        .map(move |(x, c)| (x, y, c))
                })
                .find(|(_, _, c)| {
                    c.state == State::Hidden && c.content != Content::Mine
                })
                .map(|(x, y, _)| (x, y));
        }
        let mut rng = rand::thread_rng();
        Some(best[rng.gen_range(0..best.len())])
    }

    fn do_defuse(&mut self) {
        let (x, y) = (self.cx, self.cy);
        self.defuse_mode = false;
        if self.grid[y][x].state == State::Hidden && self.grid[y][x].content == Content::Mine {
            self.grid[y][x].content = Content::Safe(0);
            self.recalc();
            self.score += 40;
            self.push_log(format!("Mina em ({}, {}) desativada!", x + 1, y + 1));
            self.check_win();
        } else if self.grid[y][x].state == State::Revealed {
            self.push_log("Celula ja revelada. Kit desperdicado!".into());
        } else {
            self.push_log("Sem mina aqui. Kit desperdicado!".into());
        }
    }

    fn toggle_flag(&mut self) {
        let (x, y) = (self.cx, self.cy);
        match self.grid[y][x].state {
            State::Hidden => self.grid[y][x].state = State::Flagged,
            State::Flagged => self.grid[y][x].state = State::Hidden,
            State::Revealed => {}
        }
    }

    fn push_log(&mut self, msg: String) {
        if self.log.len() >= 5 {
            self.log.pop_front();
        }
        self.log.push_back(msg);
    }
}

// ── Rendering ────────────────────────────────────────────────────────────────

fn num_color(n: u8) -> Color {
    match n {
        1 => Color::Blue,
        2 => Color::Green,
        3 => Color::Red,
        4 => Color::DarkBlue,
        5 => Color::DarkRed,
        6 => Color::Cyan,
        7 => Color::Magenta,
        _ => Color::White,
    }
}

fn render(g: &Game, out: &mut impl Write) -> io::Result<()> {
    queue!(out, Clear(ClearType::All))?;

    // ── Header ────────────────────────────────────────────────────────────────
    queue!(
        out,
        MoveTo(0, 0),
        SetForegroundColor(Color::Yellow),
        SetAttribute(Attribute::Bold),
        Print("  CAMPO MINADO  "),
        ResetColor
    )?;

    let flags = g
        .grid
        .iter()
        .flatten()
        .filter(|c| c.state == State::Flagged)
        .count();
    let mines_left = g
        .grid
        .iter()
        .flatten()
        .filter(|c| c.content == Content::Mine && c.state == State::Hidden)
        .count();

    queue!(
        out,
        MoveTo(18, 0),
        SetForegroundColor(Color::White),
        Print(format!(
            "Minas:{:02}  Flags:{:02}  Score:{:04}",
            mines_left, flags, g.score
        )),
        ResetColor
    )?;

    if g.shield {
        queue!(
            out,
            MoveTo(54, 0),
            SetForegroundColor(Color::Cyan),
            SetAttribute(Attribute::Bold),
            Print("[ESCUDO]"),
            ResetColor
        )?;
    }
    if g.defuse_mode {
        queue!(
            out,
            MoveTo(54, 0),
            SetForegroundColor(Color::Magenta),
            SetAttribute(Attribute::Bold),
            Print("[DEFUSE]"),
            ResetColor
        )?;
    }

    // ── Grid ──────────────────────────────────────────────────────────────────
    let gx: u16 = 1;
    let gy: u16 = 2;

    queue!(
        out,
        MoveTo(gx, gy),
        SetForegroundColor(Color::DarkGrey),
        Print(format!("+{}+", "-".repeat(W * 2))),
        ResetColor
    )?;

    for y in 0..H {
        queue!(
            out,
            MoveTo(gx, gy + 1 + y as u16),
            SetForegroundColor(Color::DarkGrey),
            Print("|"),
            ResetColor
        )?;

        for x in 0..W {
            let cell = &g.grid[y][x];
            let is_cursor = x == g.cx && y == g.cy;
            let is_radar = g.radar_cells.contains(&(x, y));

            if is_cursor {
                queue!(out, SetBackgroundColor(Color::DarkGrey))?;
            }

            match cell.state {
                State::Hidden => {
                    if is_radar {
                        queue!(
                            out,
                            SetForegroundColor(Color::Red),
                            SetAttribute(Attribute::Bold),
                            Print("! "),
                            ResetColor
                        )?;
                    } else {
                        queue!(
                            out,
                            SetForegroundColor(Color::DarkGrey),
                            Print("# "),
                            ResetColor
                        )?;
                    }
                }
                State::Flagged => {
                    queue!(
                        out,
                        SetForegroundColor(Color::Red),
                        SetAttribute(Attribute::Bold),
                        Print("F "),
                        ResetColor
                    )?;
                }
                State::Revealed => match cell.content {
                    Content::Mine => {
                        queue!(
                            out,
                            SetForegroundColor(Color::Red),
                            SetAttribute(Attribute::Bold),
                            Print("* "),
                            ResetColor
                        )?;
                    }
                    Content::Safe(0) => {
                        queue!(
                            out,
                            SetForegroundColor(Color::DarkGrey),
                            Print(". "),
                            ResetColor
                        )?;
                    }
                    Content::Safe(n) => {
                        queue!(
                            out,
                            SetForegroundColor(num_color(n)),
                            Print(format!("{} ", n)),
                            ResetColor
                        )?;
                    }
                },
            }
        }

        queue!(
            out,
            SetForegroundColor(Color::DarkGrey),
            Print("|"),
            ResetColor
        )?;
    }

    queue!(
        out,
        MoveTo(gx, gy + 1 + H as u16),
        SetForegroundColor(Color::DarkGrey),
        Print(format!("+{}+", "-".repeat(W * 2))),
        ResetColor
    )?;

    // ── Inventory panel ───────────────────────────────────────────────────────
    let ix: u16 = gx + W as u16 * 2 + 4;
    let iy: u16 = gy;

    queue!(
        out,
        MoveTo(ix, iy),
        SetForegroundColor(Color::Yellow),
        SetAttribute(Attribute::Bold),
        Print("INVENTARIO"),
        ResetColor
    )?;
    queue!(
        out,
        MoveTo(ix, iy + 1),
        SetForegroundColor(Color::DarkGrey),
        Print("──────────────────"),
        ResetColor
    )?;

    for (i, &item) in ALL_ITEMS.iter().enumerate() {
        let count = g.inv[i];
        let (col, bold) = if count > 0 {
            (Color::White, true)
        } else {
            (Color::DarkGrey, false)
        };
        if bold {
            queue!(out, SetAttribute(Attribute::Bold))?;
        }
        queue!(
            out,
            MoveTo(ix, iy + 2 + i as u16),
            SetForegroundColor(col),
            Print(format!("[{}] {:<12} x{}", i + 1, item.name(), count)),
            ResetColor
        )?;
    }

    queue!(
        out,
        MoveTo(ix, iy + 7),
        SetForegroundColor(Color::DarkGrey),
        Print("──────────────────"),
        ResetColor
    )?;

    for (i, &item) in ALL_ITEMS.iter().enumerate() {
        queue!(
            out,
            MoveTo(ix, iy + 8 + i as u16),
            SetForegroundColor(Color::DarkGrey),
            Print(format!("{}: {}", item.name(), item.desc())),
            ResetColor
        )?;
    }

    // ── Log ───────────────────────────────────────────────────────────────────
    let ly: u16 = gy + H as u16 + 3;

    queue!(
        out,
        MoveTo(gx, ly - 1),
        SetForegroundColor(Color::Yellow),
        SetAttribute(Attribute::Bold),
        Print("LOG"),
        ResetColor
    )?;

    let msgs: Vec<_> = g.log.iter().collect();
    let total = msgs.len();
    for (i, msg) in msgs.iter().enumerate() {
        let col = if i + 1 == total {
            Color::White
        } else {
            Color::DarkGrey
        };
        queue!(
            out,
            MoveTo(gx, ly + i as u16),
            SetForegroundColor(col),
            Print(format!("> {}", msg)),
            ResetColor
        )?;
    }

    // ── Controls ──────────────────────────────────────────────────────────────
    let ctrl_y = ly + 6;
    queue!(
        out,
        MoveTo(gx, ctrl_y),
        SetForegroundColor(Color::DarkGrey),
        Print("Setas:Mover  Space/Enter:Revelar  F:Flag  1-4:Item  R:Reiniciar  Q:Sair"),
        ResetColor
    )?;

    // ── Win / Lose overlay ────────────────────────────────────────────────────
    match g.phase {
        Phase::Won => {
            let msg = "  VITORIA! Pressione R para jogar novamente  ";
            let ox = gx + 1;
            let oy = gy + 1 + H as u16 / 2;
            queue!(
                out,
                MoveTo(ox, oy),
                SetForegroundColor(Color::Black),
                SetBackgroundColor(Color::Green),
                SetAttribute(Attribute::Bold),
                Print(msg),
                ResetColor
            )?;
        }
        Phase::Lost => {
            let msg = "  BOOM! Pressione R para tentar novamente  ";
            let ox = gx + 1;
            let oy = gy + 1 + H as u16 / 2;
            queue!(
                out,
                MoveTo(ox, oy),
                SetForegroundColor(Color::White),
                SetBackgroundColor(Color::Red),
                SetAttribute(Attribute::Bold),
                Print(msg),
                ResetColor
            )?;
        }
        Phase::Playing => {}
    }

    out.flush()
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() -> io::Result<()> {
    let mut out = stdout();
    terminal::enable_raw_mode()?;
    execute!(out, EnterAlternateScreen, Hide)?;

    let result = run(&mut out);

    execute!(out, LeaveAlternateScreen, Show)?;
    terminal::disable_raw_mode()?;

    result
}

fn run(out: &mut impl Write) -> io::Result<()> {
    let mut g = Game::new();
    g.push_log("Bem-vindo! Revele todas as celulas seguras para vencer.".into());
    g.push_log("Itens caem ao revelar celulas. Use 1-4 para ativa-los.".into());

    loop {
        render(&g, out)?;

        if let Event::Key(key) = event::read()? {
            match g.phase {
                Phase::Playing => match key.code {
                    KeyCode::Up => {
                        if g.cy > 0 {
                            g.cy -= 1;
                        }
                    }
                    KeyCode::Down => {
                        if g.cy < H - 1 {
                            g.cy += 1;
                        }
                    }
                    KeyCode::Left => {
                        if g.cx > 0 {
                            g.cx -= 1;
                        }
                    }
                    KeyCode::Right => {
                        if g.cx < W - 1 {
                            g.cx += 1;
                        }
                    }
                    KeyCode::Char(' ') | KeyCode::Enter => {
                        if g.defuse_mode {
                            g.do_defuse();
                        } else {
                            let (x, y) = (g.cx, g.cy);
                            g.reveal(x, y);
                        }
                    }
                    KeyCode::Char('f') | KeyCode::Char('F') => g.toggle_flag(),
                    KeyCode::Char('1') => g.use_item(0),
                    KeyCode::Char('2') => g.use_item(1),
                    KeyCode::Char('3') => g.use_item(2),
                    KeyCode::Char('4') => g.use_item(3),
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        g = Game::new();
                        g.push_log("Nova partida!".into());
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => break,
                    _ => {}
                },
                Phase::Won | Phase::Lost => match key.code {
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        g = Game::new();
                        g.push_log("Nova partida!".into());
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => break,
                    _ => {}
                },
            }
        }
    }

    Ok(())
}
