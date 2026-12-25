//! A street as text. Levels live in `levels/*.txt`: `@` header lines, then a grid.
//!
//! Grid legend (one character = one 8 px tile):
//! `#` stone · `r` grippy brick (wall-jump) · `:` back wall (walk in front) · `=` one-way plank ·
//! `h` ladder · `~` canal water · `x` hush-ooze · `u` awning (bounces) · `s` steam vent ·
//! `1 2 3` doors (open with lever n) · `D` dawn gate (opens at the street's lamp quota) ·
//! `!` lever · `L` lamp post · `l` hanging lamp · `P` start · `E` exit arch · `m` kept evening ·
//! `o` oil flask · `n` note · `N` person · `T` story zone · `H` creeper · `W` wisp · `B` hollow (boss) ·
//! `C` chase trigger.

pub const T: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Air,
    Solid,
    /// Brick the wall-jump ability can grip. Solid like stone.
    Grip,
    OneWay,
    Ladder,
    Water,
    Ooze,
    Bounce,
    Vent,
    Door(u8),
    Gate,
    Back,
}

#[derive(Clone, Debug)]
pub struct LampDef {
    pub tx: i32,
    pub ty: i32,
    pub hang: bool,
}

impl LampDef {
    /// Where the flame sits, in pixels.
    pub fn pos(&self) -> (f32, f32) {
        let x = self.tx as f32 * T as f32 + 4.0;
        if self.hang {
            (x, self.ty as f32 * T as f32 + 4.0)
        } else {
            (x, (self.ty + 1) as f32 * T as f32 - 21.0)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Spot {
    pub tx: i32,
    pub ty: i32,
}

#[derive(Clone, Debug)]
pub struct Person {
    pub tx: i32,
    pub ty: i32,
    pub scene: String,
    pub name: String,
    pub look: String,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub tx: i32,
    pub ty: i32,
    /// Height in tiles (vertically stacked `T`s are one zone).
    pub th: i32,
    pub scene: String,
}

#[derive(Clone, Debug)]
pub struct MoverDef {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub dx: f32,
    pub dy: f32,
    pub period: f32,
    pub phase: f32,
}

#[derive(Clone, Debug)]
pub struct LeverDef {
    pub tx: i32,
    pub ty: i32,
    pub door: u8,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub index: usize,
    pub name: String,
    pub sub: String,
    pub clock: String,
    pub sky: String,
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<Tile>,
    pub lamps: Vec<LampDef>,
    pub evenings: Vec<Spot>,
    pub oils: Vec<Spot>,
    pub notes: Vec<(Spot, String)>,
    pub people: Vec<Person>,
    pub zones: Vec<Zone>,
    pub creepers: Vec<Spot>,
    pub wisps: Vec<Spot>,
    pub boss: Option<Spot>,
    pub movers: Vec<MoverDef>,
    pub levers: Vec<LeverDef>,
    pub start: Spot,
    pub exit: Spot,
    pub chase: Option<(Spot, f32, i32)>,
    /// Lamps that must burn before the gate and the exit open.
    pub need: usize,
    /// Abilities handed to the lamplighter when the street begins.
    pub grants: Vec<String>,
    /// Scenes played when the street begins and ends.
    pub intro: String,
    pub outro: String,
}

fn num<T: std::str::FromStr>(s: Option<&&str>, what: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.unwrap_or_else(|| panic!("level header: missing {what}")).parse().unwrap_or_else(|e| panic!("level header: bad {what}: {e:?}"))
}

impl Level {
    pub fn parse(index: usize, src: &str) -> Level {
        let mut lv = Level {
            index,
            name: String::new(),
            sub: String::new(),
            clock: String::new(),
            sky: "cobbler".into(),
            w: 0,
            h: 0,
            tiles: Vec::new(),
            lamps: vec![],
            evenings: vec![],
            oils: vec![],
            notes: vec![],
            people: vec![],
            zones: vec![],
            creepers: vec![],
            wisps: vec![],
            boss: None,
            movers: vec![],
            levers: vec![],
            start: Spot { tx: 2, ty: 2 },
            exit: Spot { tx: 2, ty: 2 },
            chase: None,
            need: 1,
            grants: vec![],
            intro: String::new(),
            outro: String::new(),
        };
        let mut rows: Vec<Vec<char>> = Vec::new();
        let mut npc_heads: Vec<(String, String, String)> = Vec::new();
        let mut note_heads: Vec<String> = Vec::new();
        let mut trig_heads: Vec<String> = Vec::new();
        let mut lever_heads: Vec<u8> = Vec::new();
        let mut chase_head: Option<(f32, i32)> = None;
        for line in src.lines() {
            if let Some(h) = line.strip_prefix('@') {
                let (key, rest) = h.split_once(' ').unwrap_or((h, ""));
                let parts: Vec<&str> = rest.split_whitespace().collect();
                match key {
                    "name" => lv.name = rest.trim().to_string(),
                    "sub" => lv.sub = rest.trim().to_string(),
                    "clock" => lv.clock = rest.trim().to_string(),
                    "sky" => lv.sky = rest.trim().to_string(),
                    "need" => lv.need = num(parts.first(), "need"),
                    "grant" => lv.grants = parts.iter().map(|s| s.to_string()).collect(),
                    "intro" => lv.intro = rest.trim().to_string(),
                    "outro" => lv.outro = rest.trim().to_string(),
                    "npc" => {
                        // @npc scene Name_With_Underscores look
                        npc_heads.push((parts[0].to_string(), parts.get(1).unwrap_or(&"").replace('_', " "), parts.get(2).unwrap_or(&"mags").to_string()));
                    }
                    "note" => note_heads.push(parts[0].to_string()),
                    "trigger" => trig_heads.push(parts[0].to_string()),
                    "lever" => lever_heads.push(num(parts.first(), "lever door")),
                    "mover" => lv.movers.push(MoverDef {
                        x: num(parts.first(), "x"),
                        y: num(parts.get(1), "y"),
                        w: num(parts.get(2), "w"),
                        dx: num(parts.get(3), "dx"),
                        dy: num(parts.get(4), "dy"),
                        period: num(parts.get(5), "period"),
                        phase: parts.get(6).map(|s| s.parse().unwrap_or(0.0)).unwrap_or(0.0),
                    }),
                    "chase" => chase_head = Some((num(parts.first(), "speed"), num(parts.get(1), "stop"))),
                    other => panic!("level header: unknown @{other}"),
                }
            } else {
                rows.push(line.chars().collect());
            }
        }
        while rows.last().map_or(false, |r| r.iter().all(|c| c.is_whitespace())) {
            rows.pop();
        }
        lv.h = rows.len() as i32;
        lv.w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        lv.tiles = vec![Tile::Air; (lv.w * lv.h) as usize];
        let (mut ni, mut nn, mut nt, mut nl) = (0, 0, 0, 0);
        for (ty, row) in rows.iter().enumerate() {
            for (tx, &ch) in row.iter().enumerate() {
                let (tx, ty) = (tx as i32, ty as i32);
                let sp = Spot { tx, ty };
                let tile = match ch {
                    '#' => Tile::Solid,
                    'r' => Tile::Grip,
                    ':' => Tile::Back,
                    '=' => Tile::OneWay,
                    'h' => Tile::Ladder,
                    '~' => Tile::Water,
                    'x' => Tile::Ooze,
                    'u' => Tile::Bounce,
                    's' => Tile::Vent,
                    '1'..='3' => Tile::Door(ch as u8 - b'0'),
                    'D' => Tile::Gate,
                    _ => Tile::Air,
                };
                lv.tiles[(ty * lv.w + tx) as usize] = tile;
                match ch {
                    'L' => lv.lamps.push(LampDef { tx, ty, hang: false }),
                    'l' => lv.lamps.push(LampDef { tx, ty, hang: true }),
                    'P' => lv.start = sp,
                    'E' => lv.exit = sp,
                    'm' => lv.evenings.push(sp),
                    'o' => lv.oils.push(sp),
                    'n' => {
                        let id = note_heads.get(nn).cloned().unwrap_or_else(|| panic!("{}: note #{} has no @note", lv.name, nn + 1));
                        lv.notes.push((sp, id));
                        nn += 1;
                    }
                    'N' => {
                        let (scene, name, look) = npc_heads.get(ni).cloned().unwrap_or_else(|| panic!("{}: person #{} has no @npc", lv.name, ni + 1));
                        lv.people.push(Person { tx, ty, scene, name, look });
                        ni += 1;
                    }
                    'T' => {
                        if let Some(z) = lv.zones.iter_mut().find(|z| z.tx == tx && z.ty + z.th == ty) {
                            z.th += 1;
                        } else {
                            let scene = trig_heads.get(nt).cloned().unwrap_or_else(|| panic!("{}: zone #{} has no @trigger", lv.name, nt + 1));
                            lv.zones.push(Zone { tx, ty, th: 1, scene });
                            nt += 1;
                        }
                    }
                    '!' => {
                        let door = lever_heads.get(nl).copied().unwrap_or_else(|| panic!("{}: lever #{} has no @lever", lv.name, nl + 1));
                        lv.levers.push(LeverDef { tx, ty, door });
                        nl += 1;
                    }
                    'H' => lv.creepers.push(sp),
                    'W' => lv.wisps.push(sp),
                    'B' => lv.boss = Some(sp),
                    'C' => lv.chase = chase_head.map(|(s, e)| (sp, s, e)),
                    _ => {}
                }
            }
        }
        lv
    }

    pub fn tile(&self, tx: i32, ty: i32) -> Tile {
        if tx < 0 || tx >= self.w {
            return Tile::Solid;
        }
        if ty < 0 || ty >= self.h {
            return Tile::Air;
        }
        self.tiles[(ty * self.w + tx) as usize]
    }

    pub fn px_w(&self) -> f32 {
        (self.w * T) as f32
    }
    pub fn px_h(&self) -> f32 {
        (self.h * T) as f32
    }
}

pub const SOURCES: [&str; 7] = [
    include_str!("../levels/01_cobblers_row.txt"),
    include_str!("../levels/02_wash_steps.txt"),
    include_str!("../levels/03_gasworks.txt"),
    include_str!("../levels/04_canal_locks.txt"),
    include_str!("../levels/05_clock_spine.txt"),
    include_str!("../levels/06_glasshouse.txt"),
    include_str!("../levels/07_lantern_hill.txt"),
];

pub fn load(index: usize) -> Level {
    Level::parse(index, SOURCES[index])
}

pub fn load_all() -> Vec<Level> {
    (0..SOURCES.len()).map(load).collect()
}
