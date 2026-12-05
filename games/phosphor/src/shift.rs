//! One night on the console: the clock, traffic, the director's script, and
//! the desk/console view. Pure logic plus drawing into a canvas, so a whole
//! night can be played headless in tests.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;
use glam::Vec2;

use crate::audio::Sfx;
use crate::chrome::{self, Badge, Log, Tab};
use crate::desk;
use crate::input::{Input, Key};
use crate::kit;
use crate::nav::{self, Nav, NavEvent, ShipState};
use crate::nav_view;
use crate::nights::{self, Event, NightPlan};
use crate::palette::*;
use crate::save::Save;
use crate::story::{on_event, Story, StoryEvent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Desk,
    Console,
}

/// What a finished night hands to the report screen.
#[derive(Clone, Debug)]
pub struct NightResult {
    pub night: usize,
    pub home: u32,
    pub lost: u32,
    pub tolls: u32,
    pub earned_other: u32,
    pub credits_end: u32,
    pub flags: BTreeSet<String>,
}

pub struct Shift {
    pub night: usize,
    pub plan: NightPlan,
    /// Seconds into the night.
    pub t: f32,
    pub nav: Nav,
    pub log: Log,
    pub tab: Tab,
    pub view: View,
    pub lean: f32,
    cursor: Option<Vec2>,
    pub flags: BTreeSet<String>,
    pub upgrades: BTreeSet<String>,
    credits_start: u32,
    earned_other: u32,
    next_event: usize,
    pub glitch: f32,
    pulse_flash: f32,
    pub tension: f32,
    skip_beat: bool,
    pub time: f32,
    pub done: bool,
    /// Plays itself (demo mode and tests).
    pub autopilot: bool,
    console: PixelCanvas,
    seed: u64,
}

pub const LEAN_SECS: f32 = 0.55;

impl Shift {
    pub fn new(night: usize, seed: u64, save: &Save, story: &Story) -> Self {
        let plan = nights::plan(night);
        let mut nav = Nav::new(seed.wrapping_add(night as u64 * 7919));
        nav.tune.spawn_gap = plan.spawn_gap;
        nav.tune.max_ships = plan.max_ships;
        if save.upgrades.contains("capacitor") {
            nav.tune.pulse_cooldown = 3.2;
        }
        if save.upgrades.contains("lens") {
            nav.tune.pulse_range += 45.0;
            nav.tune.sweep_range += 30.0;
        }
        let mut log = Log::default();
        if let Some(line) = on_event(story, &StoryEvent::NightStart { night }) {
            log.push(line);
        }
        Self {
            night,
            tension: plan.base_tension,
            plan,
            t: 0.0,
            nav,
            log,
            tab: Tab::Nav,
            view: View::Desk,
            lean: 0.0,
            cursor: None,
            flags: save.flags.clone(),
            upgrades: save.upgrades.clone(),
            credits_start: save.credits,
            earned_other: 0,
            next_event: 0,
            glitch: 0.0,
            pulse_flash: 0.0,
            skip_beat: false,
            time: 0.0,
            done: false,
            autopilot: false,
            console: PixelCanvas::new(chrome::W as u32, chrome::H as u32),
            seed,
        }
    }

    pub fn clock_min(&self) -> f32 {
        (self.t / self.plan.secs).min(1.0) * 480.0
    }

    pub fn frac(&self) -> f32 {
        (self.t / self.plan.secs).min(1.0)
    }

    pub fn credits(&self) -> u32 {
        self.credits_start + self.nav.stats.credits + self.earned_other
    }

    pub fn waiting(&self) -> u32 {
        self.nav.ships.iter().filter(|s| s.state == ShipState::Holding && !s.locked).count() as u32
    }

    pub fn result(&self) -> NightResult {
        let mut flags = self.flags.clone();
        if self.night == nights::NIGHTS - 1 && !flags.contains("wren_home") && !flags.contains("wren_lost") {
            flags.insert("wren_ignored".into());
        }
        NightResult {
            night: self.night,
            home: self.nav.stats.home,
            lost: self.nav.stats.lost,
            tolls: self.nav.stats.credits,
            earned_other: self.earned_other,
            credits_end: self.credits(),
            flags,
        }
    }

    fn say(&mut self, story: &Story, ev: StoryEvent) {
        if let Some(line) = on_event(story, &ev) {
            self.log.push(line);
        }
    }

    pub fn update(&mut self, dt: f32, input: &Input, story: &Story) -> Vec<Sfx> {
        let dt = dt.clamp(0.0, 0.1);
        let mut sfx = Vec::new();
        self.time += dt;
        self.log.tick(dt);
        self.glitch = (self.glitch - dt).max(0.0);
        self.pulse_flash = (self.pulse_flash - dt * 1.4).max(0.0);
        if !self.done {
            self.t += dt;
        }

        self.handle_view(dt, input, &mut sfx);
        if self.view == View::Console && self.lean > 0.85 {
            self.handle_console(dt, input, &mut sfx);
        }
        if self.autopilot {
            self.run_autopilot();
        }

        let spawning = self.frac() < self.plan.spawn_until && !self.done;
        for ev in self.nav.update(dt, story, spawning) {
            match &ev {
                NavEvent::ShipArrived { callsign } => {
                    self.say(story, StoryEvent::ShipArrived { callsign });
                    sfx.push(Sfx::Blip);
                }
                NavEvent::ShipHome { callsign, toll } => {
                    self.say(story, StoryEvent::ShipHome { callsign });
                    self.log.push(format!("LOGGED HOME  {callsign}  +{toll} CR"));
                    sfx.push(Sfx::Home);
                    if callsign == "WREN-4" {
                        self.flags.insert("wren_home".into());
                        self.log.push(story.line("n3_home"));
                    }
                }
                NavEvent::ShipLost { callsign } => {
                    self.say(story, StoryEvent::ShipLost { callsign });
                    self.log.push(format!("CONTACT LOST  {callsign}"));
                    sfx.push(Sfx::Lost);
                    self.glitch = self.glitch.max(0.5);
                    if callsign == "WREN-4" {
                        self.flags.insert("wren_lost".into());
                        self.log.push(story.line("n3_left"));
                    }
                }
                NavEvent::Pulse => {
                    self.pulse_flash = 1.0;
                    self.say(story, StoryEvent::BeaconPulse);
                    sfx.push(Sfx::Pulse);
                }
                NavEvent::Beat => {
                    if self.skip_beat {
                        self.skip_beat = false;
                    } else {
                        sfx.push(Sfx::Beat);
                    }
                }
            }
        }

        self.run_director(story, &mut sfx);

        // Tension: a night-long baseline, the dead hours, and what has gone wrong.
        let dead = ((self.frac() - 0.72) / 0.28).clamp(0.0, 1.0);
        let target = (self.plan.base_tension + 0.45 * dead + 0.08 * self.nav.stats.lost as f32 + if self.glitch > 0.0 { 0.2 } else { 0.0 }).clamp(0.0, 1.0);
        self.tension += (target - self.tension) * (dt * 0.6).min(1.0);

        if self.t >= self.plan.secs && self.nav.ships.iter().all(|s| !s.active()) {
            self.done = true;
        }
        // A night does not wait forever for stragglers.
        if self.t >= self.plan.secs + 45.0 {
            self.done = true;
        }
        sfx
    }

    fn run_director(&mut self, story: &Story, sfx: &mut Vec<Sfx>) {
        while self.next_event < self.plan.events.len() && self.plan.events[self.next_event].0 <= self.frac() {
            let (_, ev) = self.plan.events[self.next_event].clone();
            self.next_event += 1;
            match ev {
                Event::Say(key) => {
                    let line = story.line(key);
                    if !line.is_empty() {
                        self.log.push(line);
                    }
                }
                Event::Glitch(secs) => {
                    self.glitch = self.glitch.max(secs);
                    sfx.push(Sfx::Static);
                }
                Event::Ghost { life } => {
                    let at = nights::ghost_spot(self.nav.freshest_rock());
                    let label = if story.line("ghost_label").is_empty() { "UNK" } else { story.line("ghost_label") };
                    self.nav.spawn_ghost(label, at, Vec2::new(-1.5, 0.4), life);
                    sfx.push(Sfx::Warn);
                }
                Event::SkipBeat => self.skip_beat = true,
                Event::Arrival { callsign, skill, nerve } => {
                    if self.nav.spawn_named(callsign, skill, nerve).is_some() {
                        sfx.push(Sfx::Blip);
                    }
                }
                Event::Heartbeat => sfx.push(Sfx::Heartbeat),
            }
        }
    }

    fn handle_view(&mut self, dt: f32, input: &Input, sfx: &mut Vec<Sfx>) {
        let step = dt / LEAN_SECS;
        match self.view {
            View::Desk => {
                self.lean = (self.lean - step).max(0.0);
                let fkey = [Key::F1, Key::F2, Key::F3, Key::F4].iter().position(|k| input.pressed(*k));
                let click_monitor = input.click && input.mouse.is_some_and(desk::monitor_hit);
                if input.pressed(Key::Enter) || input.pressed(Key::Space) || click_monitor || fkey.is_some() {
                    if let Some(i) = fkey {
                        self.tab = Tab::ALL[i];
                    }
                    self.view = View::Console;
                    sfx.push(Sfx::Lean);
                }
            }
            View::Console => {
                self.lean = (self.lean + step).min(1.0);
                if input.pressed(Key::Esc) && self.lean > 0.85 {
                    self.view = View::Desk;
                    sfx.push(Sfx::Lean);
                }
            }
        }
    }

    fn handle_console(&mut self, dt: f32, input: &Input, sfx: &mut Vec<Sfx>) {
        for (i, k) in [Key::F1, Key::F2, Key::F3, Key::F4].iter().enumerate() {
            if input.pressed(*k) && self.tab != Tab::ALL[i] {
                self.tab = Tab::ALL[i];
                sfx.push(Sfx::Select);
            }
        }
        if self.tab == Tab::Nav {
            self.handle_nav(dt, input, sfx);
        }
    }

    fn handle_nav(&mut self, dt: f32, input: &Input, sfx: &mut Vec<Sfx>) {
        if input.mouse_moved || input.click {
            if let Some(m) = input.mouse {
                let p = nav_view::plot_from_canvas(m);
                self.cursor = nav_view::in_plot(m).then_some(p);
            }
        }
        let mut d = Vec2::new(input.axis(Key::Left, Key::Right), input.axis(Key::Up, Key::Down));
        if d != Vec2::ZERO {
            d = d.normalize() * if input.held(Key::Shift) { 130.0 } else { 70.0 } * dt;
            let cur = self.cursor.unwrap_or(Vec2::new(110.0, nav::PLOT_H / 2.0));
            self.cursor = Some((cur + d).clamp(Vec2::ZERO, Vec2::new(nav::PLOT_W - 1.0, nav::PLOT_H - 1.0)));
        }
        let click = (input.click && self.cursor.is_some()) || input.pressed(Key::Enter);
        if click {
            if let Some(c) = self.cursor {
                sfx.push(if self.nav.add_waypoint(c) { Sfx::Select } else { Sfx::Deny });
            }
        }
        if (input.rclick || input.pressed(Key::Back)) && self.nav.undo_waypoint() {
            sfx.push(Sfx::Select);
        }
        if input.pressed(Key::Tab) {
            self.nav.cycle_selection();
            sfx.push(Sfx::Select);
        }
        if input.pressed(Key::Space) && !self.nav.fire_pulse() {
            sfx.push(Sfx::Deny);
        }
        if input.pressed(Key::P) {
            if self.upgrades.contains("autoplot") && self.nav.selected_ship().is_some_and(|s| s.active() && !s.locked && s.waypoints.is_empty()) {
                self.nav.auto_corridor(true);
                sfx.push(Sfx::Confirm);
            } else {
                sfx.push(Sfx::Deny);
            }
        }
    }

    fn run_autopilot(&mut self) {
        for i in 0..self.nav.ships.len() {
            let s = &self.nav.ships[i];
            if s.active() && s.waypoints.is_empty() && s.age_secs() > 1.2 {
                self.nav.selected = Some(i);
                self.nav.auto_corridor(false);
            }
        }
        if (self.time as i32) % 9 == 4 {
            self.nav.fire_pulse();
        }
    }

    fn badges(&self) -> [Badge; 4] {
        [Badge(self.waiting().min(9) as u8), Badge(0), Badge(0), Badge(0)]
    }

    /// Draws the console screen into its own canvas.
    fn draw_console(&mut self, story: &Story) {
        let mut c = std::mem::replace(&mut self.console, PixelCanvas::new(1, 1));
        c.clear(BLACK);
        chrome::status_bar(&mut c, &story.station, self.night, self.clock_min(), self.credits());
        chrome::tabs(&mut c, self.tab, self.badges(), self.time);
        match self.tab {
            Tab::Nav => {
                nav_view::draw(&mut c, &self.nav, story, self.cursor, self.time);
                kit::hint(&mut c, 252, 14, "SPC", "PULSE");
            }
            other => chrome::offline(&mut c, other, self.time, self.seed as u32),
        }
        chrome::log_box(&mut c, &self.log, self.time);
        self.console = c;
    }

    pub fn render(&mut self, out: &mut PixelCanvas, story: &Story) {
        self.draw_console(story);
        let v = desk::View {
            time: self.time,
            sweep: self.nav.sweep,
            pulse: self.pulse_flash,
            tension: self.tension,
            waiting: self.waiting(),
            home: self.nav.stats.home,
            lost: self.nav.stats.lost,
            console: &self.console,
        };
        desk::draw(out, &v, self.lean);
    }

    /// The console as drawn last frame (for tests and screenshots).
    #[allow(dead_code)]
    pub fn console_canvas(&self) -> &PixelCanvas {
        &self.console
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(night: usize) -> (Shift, Story) {
        let story = Story::builtin();
        (Shift::new(night, 3, &Save::default(), &story), story)
    }

    #[test]
    fn starts_at_the_desk_and_leans_in_on_enter() {
        let (mut s, story) = fresh(0);
        assert_eq!((s.view, s.lean), (View::Desk, 0.0));
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        assert_eq!(s.view, View::Console);
        for _ in 0..60 {
            s.update(0.016, &Input::default(), &story);
        }
        assert_eq!(s.lean, 1.0);
        // Esc leans back out, but only once fully in.
        s.update(0.016, &Input::with_pressed(&[Key::Esc]), &story);
        assert_eq!(s.view, View::Desk);
    }

    #[test]
    fn f_keys_lean_in_straight_to_a_tab() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::with_pressed(&[Key::F3]), &story);
        assert_eq!((s.view, s.tab), (View::Console, Tab::Station));
    }

    #[test]
    fn clicking_the_monitor_leans_in_but_the_window_does_not() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::clicking(Vec2::new(40.0, 30.0)), &story);
        assert_eq!(s.view, View::Desk);
        s.update(0.016, &Input::clicking(Vec2::new(160.0, 120.0)), &story);
        assert_eq!(s.view, View::Console);
    }

    #[test]
    fn the_sim_runs_while_you_sit_at_the_desk() {
        let (mut s, story) = fresh(0);
        for _ in 0..(10.0 / 0.05) as usize {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(!s.nav.ships.is_empty(), "a ship should have called in");
        assert!(s.waiting() >= 1);
        assert!(s.clock_min() > 20.0);
    }

    #[test]
    fn every_night_can_be_played_to_the_end_by_autopilot() {
        for night in 0..nights::NIGHTS {
            let story = Story::builtin();
            let mut s = Shift::new(night, 11, &Save::default(), &story);
            s.autopilot = true;
            let mut steps = 0;
            while !s.done && steps < 40_000 {
                s.update(0.05, &Input::default(), &story);
                steps += 1;
            }
            assert!(s.done, "night {night} never ended");
            let r = s.result();
            assert!(r.home + r.lost >= 2, "night {night}: nobody came in ({} home, {} lost)", r.home, r.lost);
            assert!(r.credits_end >= r.tolls);
        }
    }

    #[test]
    fn night_three_brings_wren_4_and_records_what_you_did() {
        let story = Story::builtin();
        let mut s = Shift::new(2, 5, &Save::default(), &story);
        s.autopilot = true;
        while !s.done {
            s.update(0.05, &Input::default(), &story);
        }
        let r = s.result();
        assert!(r.flags.contains("wren_home") || r.flags.contains("wren_lost") || r.flags.contains("wren_ignored"));
        assert!(s.log.lines().iter().any(|l| l.contains("WREN-4")));
    }

    #[test]
    fn director_events_fire_once_and_in_order() {
        let (mut s, story) = fresh(1);
        let mut glitches = 0;
        let mut was = 0.0f32;
        while !s.done && s.t < s.plan.secs {
            s.update(0.05, &Input::default(), &story);
            if s.glitch > was + 0.3 {
                glitches += 1;
            }
            was = s.glitch;
        }
        assert!(glitches >= 1);
        assert_eq!(s.next_event, s.plan.events.len());
    }

    #[test]
    fn waypoint_clicks_work_in_the_console() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..40 {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(s.nav.selected.is_some(), "no ship to plot for");
        let at = Vec2::new(nav_view::PLOT_X as f32 + 60.0, nav_view::PLOT_Y as f32 + 40.0);
        let mut inp = Input::clicking(at);
        inp.mouse = Some(at);
        s.update(0.016, &inp, &story);
        assert_eq!(s.nav.selected_ship().unwrap().waypoints.len(), 1);
        s.update(0.016, &Input::with_pressed(&[Key::Back]), &story);
        assert!(s.nav.selected_ship().unwrap().waypoints.is_empty());
    }

    #[test]
    fn renders_both_views_without_panicking() {
        let (mut s, story) = fresh(0);
        let mut out = PixelCanvas::new(320, 200);
        s.render(&mut out, &story);
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..40 {
            s.update(0.02, &Input::default(), &story);
        }
        s.render(&mut out, &story);
        assert_eq!(out.pixels(), s.console_canvas().pixels(), "fully leaned in shows exactly the console");
    }
}
