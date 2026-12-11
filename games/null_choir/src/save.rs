//! What a save slot holds: dialogue flags, what has been read, the best
//! scores, and the working board for every commission.

use dust_engine::dialogue::Flags;
use dust_engine::save::{SaveSlots, SlotInfo};
use serde::{Deserialize, Serialize};

use crate::circuit::{idx, Board, Cell, Kind, BH, BW, EMPTY};
use crate::levels::COUNT;
use crate::settings::data_dir;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best {
    pub cycles: u32,
    pub cost: u32,
    pub area: u32,
}

/// A board stored sparsely: only the cells the player placed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SBoard(pub Vec<(u8, u8, u8, u8)>);

impl SBoard {
    pub fn from_board(b: &Board) -> Self {
        let mut v = Vec::new();
        for y in 0..BH {
            for x in 0..BW {
                let c = b.get(x, y);
                if !matches!(c.kind, Kind::Empty | Kind::PortIn(_) | Kind::PortOut(_)) {
                    v.push((x as u8, y as u8, c.kind.code(), c.rot));
                }
            }
        }
        SBoard(v)
    }

    /// Lays the stored cells over `fresh` (ports already placed).
    pub fn apply(&self, mut fresh: Board) -> Board {
        for (x, y, kind, rot) in &self.0 {
            let (x, y) = (*x as usize, *y as usize);
            if x < BW && y < BH && matches!(fresh.cells[idx(x, y)].kind, Kind::Empty) {
                fresh.cells[idx(x, y)] = Cell { kind: Kind::from_code(*kind), rot: *rot % 4 };
            }
        }
        let _ = EMPTY;
        fresh
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub flags: Flags,
    pub seen: Vec<String>,
    pub solved: Vec<Option<Best>>,
    pub boards: Vec<SBoard>,
    pub sandbox: SBoard,
    /// The player's own voice (the thirteenth stall), one period.
    pub voice: Vec<u8>,
    pub ending: Option<String>,
    pub secs: f32,
    pub cursor: usize,
    pub started: bool,
}

impl Default for Save {
    fn default() -> Self {
        Self { flags: Flags::default(), seen: Vec::new(), solved: vec![None; COUNT], boards: vec![SBoard::default(); COUNT], sandbox: SBoard::default(), voice: Vec::new(), ending: None, secs: 0.0, cursor: 0, started: false }
    }
}

impl Save {
    /// Number of commissions open to the player.
    pub fn unlocked(&self) -> usize {
        let done = self.solved.iter().take_while(|s| s.is_some()).count();
        (done + 1).min(COUNT)
    }

    pub fn solved_count(&self) -> usize {
        self.solved.iter().filter(|s| s.is_some()).count()
    }

    pub fn stop_done(&self, stop: usize) -> bool {
        (0..COUNT).filter(|i| crate::levels::DEFS[*i].stop == stop).all(|i| self.solved[i].is_some())
    }

    /// Choristers awake: three per finished stop, plus the player's own.
    pub fn voices(&self) -> usize {
        (0..4).filter(|s| self.stop_done(*s)).count() * 3 + usize::from(self.solved[COUNT - 1].is_some())
    }

    pub fn sandbox_open(&self) -> bool {
        self.stop_done(0)
    }
}

pub const COUNT_SLOTS: u32 = 3;
pub const VERSION: u32 = 1;

pub fn store() -> SaveSlots {
    SaveSlots::new(data_dir().join("slots"), VERSION)
}

pub fn migrate(_from: u32, value: ron::Value) -> Result<ron::Value, String> {
    Ok(value)
}

pub fn load(store: &SaveSlots, slot: u32) -> Option<Save> {
    store.load::<Save, _>(slot, migrate).ok().map(|e| e.data)
}

pub fn latest(list: &[SlotInfo]) -> Option<u32> {
    list.iter().max_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)
}

pub fn slot_for_new_game(list: &[SlotInfo]) -> u32 {
    (1..=COUNT_SLOTS).find(|s| !list.iter().any(|i| i.slot == *s)).or_else(|| list.iter().min_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)).unwrap_or(1)
}

pub fn ago(saved_at_unix: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let s = now.saturating_sub(saved_at_unix);
    match s {
        0..=59 => "JUST NOW".into(),
        60..=3599 => format!("{} MIN AGO", s / 60),
        3600..=86399 => format!("{} H AGO", s / 3600),
        86400..=172799 => "YESTERDAY".into(),
        _ => format!("{} DAYS AGO", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::levels;
    use crate::spec::fresh_board;

    fn info(slot: u32, at: u64) -> SlotInfo {
        SlotInfo { slot, version: VERSION, saved_at_unix: at, label: String::new() }
    }

    #[test]
    fn slot_choice() {
        assert_eq!(slot_for_new_game(&[]), 1);
        assert_eq!(slot_for_new_game(&[info(1, 10), info(3, 5)]), 2);
        assert_eq!(slot_for_new_game(&[info(1, 30), info(2, 10), info(3, 20)]), 2);
        assert_eq!(latest(&[info(1, 30), info(2, 50)]), Some(2));
    }

    #[test]
    fn a_save_round_trips() {
        let dir = std::env::temp_dir().join(format!("nc_slots_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = SaveSlots::new(&dir, VERSION);
        let mut save = Save::default();
        let spec = levels::spec(1);
        let mut b = fresh_board(&spec);
        b.set(3, 4, Cell { kind: Kind::Not, rot: 2 });
        save.boards[1] = SBoard::from_board(&b);
        save.solved[0] = Some(Best { cycles: 1, cost: 2, area: 3 });
        save.flags.set("dean", 2);
        store.save(2, "x", &save).unwrap();
        let back = store.load::<Save, _>(2, migrate).map_err(|e| format!("{e:?}")).unwrap().data;
        assert_eq!(back.solved[0], Some(Best { cycles: 1, cost: 2, area: 3 }));
        assert_eq!(back.flags.get("dean"), 2);
        assert_eq!(back.boards[1].apply(fresh_board(&spec)), b);
        assert_eq!(back.unlocked(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
