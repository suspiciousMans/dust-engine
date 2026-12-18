//! One tiny save: where you are, what you chose, the endings you have seen.

use std::path::PathBuf;

use crate::sim::Sim;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Save {
    pub night: usize,
    pub obey: u32,
    pub mercy: u32,
    pub idle: u32,
    pub deaths: u32,
    pub notes: [bool; 6],
    pub endings: [bool; 4],
    pub has_run: bool,
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("SCALD_SAVE_DIR").map(PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("scald"))).or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share/scald"))).unwrap_or_else(|| PathBuf::from("."));
    base.join("save.txt")
}

impl Save {
    pub fn encode(&self) -> String {
        let bits = |b: &[bool]| b.iter().map(|x| if *x { '1' } else { '0' }).collect::<String>();
        format!("run={}\nnight={}\nobey={}\nmercy={}\nidle={}\ndeaths={}\nnotes={}\nendings={}\n", self.has_run as u8, self.night, self.obey, self.mercy, self.idle, self.deaths, bits(&self.notes), bits(&self.endings))
    }

    pub fn decode(s: &str) -> Self {
        let mut v = Save::default();
        for line in s.lines() {
            let Some((k, val)) = line.split_once('=') else { continue };
            let num = val.trim().parse::<u32>().unwrap_or(0);
            let bits = |out: &mut [bool]| {
                for (i, c) in val.trim().chars().enumerate().take(out.len()) {
                    out[i] = c == '1';
                }
            };
            match k.trim() {
                "run" => v.has_run = num == 1,
                "night" => v.night = (num as usize).min(4),
                "obey" => v.obey = num,
                "mercy" => v.mercy = num,
                "idle" => v.idle = num,
                "deaths" => v.deaths = num,
                "notes" => bits(&mut v.notes),
                "endings" => bits(&mut v.endings),
                _ => {}
            }
        }
        v
    }

    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|s| Self::decode(&s)).unwrap_or_default()
    }

    pub fn store(&self) {
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::write(&p, self.encode()) {
            log::warn!("could not save: {e}");
        }
    }

    pub fn capture(&mut self, s: &Sim) {
        self.has_run = true;
        self.night = s.night;
        self.obey = s.obey;
        self.mercy = s.mercy;
        self.idle = s.idle;
        self.deaths = s.deaths;
        self.notes = s.notes;
    }

    pub fn apply(&self, s: &mut Sim) {
        s.obey = self.obey;
        s.mercy = self.mercy;
        s.idle = self.idle;
        s.deaths = self.deaths;
        s.notes = self.notes;
        s.note_here = self.notes;
        s.start_night(self.night);
    }
}
