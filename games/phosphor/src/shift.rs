//! One night on the console: the clock, traffic, the director's script, and
//! the desk/console view. Pure logic plus drawing into a canvas, so a whole
//! night can be played headless in tests.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;
use glam::Vec2;

use crate::audio::Sfx;
use crate::chrome::{self, Badge, Log, Tab};
use crate::coach::Panel;
use crate::comms::{CommsEvent, Inbox};
use crate::desk;
use crate::input::{Input, Key};
use crate::kit;
use crate::nav::{self, Nav, NavEvent, ShipState};
use crate::nav_view;
use crate::palette::*;
use crate::save::Save;
use crate::station::{self, Station, StationEvent};
use crate::story::{on_event, Ev, Night, Story, StoryEvent};
use crate::survey::{Survey, SurveyEvent};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Desk,
    Console,
}

/// Where a ghost appears: just behind the freshest rock, else somewhere in the belt.
pub fn ghost_spot(freshest: Option<Vec2>) -> Vec2 {
    freshest
        .map(|p| p + Vec2::new(-9.0, 3.0))
        .unwrap_or(Vec2::new(110.0, 60.0))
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
    /// The inbox as it stands: thread key and which reply was sent.
    pub inbox: Vec<(String, Option<usize>)>,
    /// Times the cat was petted tonight.
    pub pets: u32,
}

pub struct Shift {
    pub night: usize,
    pub plan: Night,
    pub inbox: Inbox,
    pub survey: Survey,
    /// Replies that will land later: (seconds from now, thread).
    follow: Vec<(f32, String)>,
    /// Seconds of dimmed beacon left, and the undimmed ranges.
    pub dim: f32,
    pub station: Station,
    /// A scripted player for tests and demos: answers mail, samples the dish and
    /// makes the final choice ("final_sing", "final_fire", "final_hold" or "" for none).
    pub bot: Option<&'static str>,
    base_ranges: (f32, f32),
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
    pub pulse_flash: f32,
    pub tension: f32,
    skip_beat: bool,
    pub time: f32,
    pub done: bool,
    /// Plays itself (demo mode and tests).
    pub autopilot: bool,
    /// Times the cat was petted tonight, and seconds left of her purr.
    pub pets: u32,
    pub purr: f32,
    calm: f32,
    pending_line: Option<String>,
    /// The notebook is open over the view.
    pub notebook: bool,
    notebook_sel: usize,
    questions: Vec<crate::notebook::Q>,
    /// Credits as of last frame, and the latest gain with seconds left to show it.
    seen_credits: u32,
    gain: (u32, f32),
    console: PixelCanvas,
    pub guide: Guide,
    guide_t: f32,
    /// A message is open on the COMMS tab: the clock and arrivals wait.
    pub reading: bool,
    /// Reply deadlines run slower in slow mode.
    time_scale: f32,
    /// Seconds a ship has waited unplotted (for the one-time nudge).
    idle_wait: f32,
}

pub const LEAN_SECS: f32 = 0.55;

/// Where the guided first night is. Anselm's notes walk the new keeper through
/// one skill at a time; the clock and ordinary traffic wait until it is done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guide {
    /// Not guided (later nights, a skipped tutorial, scripted players).
    Off,
    /// At the desk: lean in to the console.
    Lean,
    /// The first ship is waiting for a line home.
    Plot,
    /// A line is plotted; wait for the ship to dock.
    Home,
    /// A second ship arrives with a rock near its way.
    Second,
    /// A third drifts wide: the beacon pulse.
    Pulse,
    Done,
}

impl Guide {
    /// True while the night clock and ordinary arrivals are held.
    pub fn holds_clock(self) -> bool {
        matches!(self, Guide::Lean | Guide::Plot | Guide::Home)
    }
    pub fn active(self) -> bool {
        !matches!(self, Guide::Off | Guide::Done)
    }
}

impl Shift {
    pub fn new(night: usize, seed: u64, save: &Save, story: &Story) -> Self {
        let plan = story.night(night).clone();
        let mut nav = Nav::new(seed.wrapping_add(night as u64 * 7919));
        nav.echoes = story
            .pilots
            .iter()
            .filter(|p| p.echo)
            .map(|p| p.callsign.clone())
            .collect();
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
        let mut station = Station::new(seed.wrapping_add(night as u64 * 31));
        station.set_faults(night >= 3);
        let survey = Survey::new(&save.flags, story);
        let mut inbox = Inbox::default();
        inbox.restore(&save.inbox, story);
        let base_ranges = (nav.tune.sweep_range, nav.tune.pulse_range);
        let mut plan = plan;
        // A gentler default: a little more room between ships, and a quiet opening.
        nav.tune.pace = if save.slow { 1.6 } else { 1.15 };
        nav.delay_spawn(if night == 0 { 12.0 } else { 7.0 } * nav.tune.pace);
        let guided = night == 0 && !save.flags.contains("tut_skip");
        nav.tune.safe = guided;
        plan.cues.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self {
            night,
            tension: plan.tension,
            survey,
            inbox,
            follow: Vec::new(),
            dim: 0.0,
            station,
            bot: None,
            base_ranges,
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
            pets: 0,
            purr: 0.0,
            calm: 0.0,
            pending_line: None,
            notebook: false,
            notebook_sel: 0,
            questions: crate::notebook::states(story, &save.flags),
            seen_credits: save.credits,
            gain: (0, 0.0),
            console: PixelCanvas::new(chrome::W as u32, chrome::H as u32),
            guide: if guided { Guide::Lean } else { Guide::Off },
            guide_t: 0.0,
            reading: false,
            idle_wait: 0.0,
            time_scale: if save.slow { 0.7 } else { 1.0 },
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
        self.nav
            .ships
            .iter()
            .filter(|s| s.state == ShipState::Holding && !s.locked)
            .count() as u32
    }

    pub fn result(&self) -> NightResult {
        let flags = self.flags.clone();
        NightResult {
            night: self.night,
            home: self.nav.stats.home,
            lost: self.nav.stats.lost,
            tolls: self.nav.stats.credits,
            earned_other: self.earned_other,
            credits_end: self.credits(),
            flags,
            inbox: self
                .inbox
                .items
                .iter()
                .rev()
                .map(|i| (i.key.clone(), i.answered))
                .collect(),
            pets: self.pets,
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
        self.purr = (self.purr - dt).max(0.0);
        self.calm = (self.calm - dt).max(0.0);
        self.gain.1 = (self.gain.1 - dt).max(0.0);
        let now = self.credits();
        if now > self.seen_credits {
            let add = now - self.seen_credits;
            self.gain = (
                if self.gain.1 > 0.0 {
                    self.gain.0 + add
                } else {
                    add
                },
                2.0,
            );
        }
        self.seen_credits = now;
        // Scripted players never see the guided night.
        if self.guide.active() && (self.autopilot || self.bot.is_some()) {
            self.end_guide(story);
        }
        self.reading = self.view == View::Console
            && self.lean > 0.85
            && self.tab == Tab::Comms
            && self.inbox.is_reading();
        if !self.done && !self.reading && !self.guide.holds_clock() {
            self.t += dt;
        }

        if self.notebook {
            let n = crate::notebook::listed(story, &self.flags).len().max(1);
            if input.pressed(Key::Down) {
                self.notebook_sel = (self.notebook_sel + 1) % n;
                sfx.push(Sfx::Select);
            }
            if input.pressed(Key::Up) {
                self.notebook_sel = (self.notebook_sel + n - 1) % n;
                sfx.push(Sfx::Select);
            }
            let row = input
                .mouse
                .and_then(|m| crate::notebook::row_at(m, n.min(crate::notebook::listed(story, &self.flags).len())));
            if let Some(k) = row {
                if (input.mouse_moved || input.click) && k != self.notebook_sel {
                    self.notebook_sel = k;
                    sfx.push(Sfx::Select);
                }
            }
            // A click on a question reads it; a click anywhere else closes the book.
            let close_click = input.click && row.is_none();
            if input.pressed(Key::N) || input.pressed(Key::Esc) || close_click || input.rclick {
                self.notebook = false;
                sfx.push(Sfx::Lean);
            }
            if input.wheel != 0 {
                let len = crate::notebook::listed(story, &self.flags).len().max(1);
                self.notebook_sel = if input.wheel > 0 {
                    (self.notebook_sel + len - 1) % len
                } else {
                    (self.notebook_sel + 1) % len
                };
            }
        } else if input.pressed(Key::N)
            || (input.click
                && self.view == View::Desk
                && self.lean <= 0.0
                && input.mouse.is_some_and(desk::notebook_hit))
        {
            self.notebook = true;
            self.notebook_sel = 0;
            sfx.push(Sfx::Lean);
        } else {
            self.handle_view(dt, input, &mut sfx);
        }
        if self.view == View::Console && self.lean > 0.85 && !self.notebook {
            self.handle_console(dt, input, &mut sfx);
        }
        if self.autopilot {
            self.run_autopilot();
        }

        self.run_guide(dt, input, story, &mut sfx);
        self.track_coach();
        self.nudge(dt, story);
        let spawning = self.frac() < self.plan.spawn_until
            && !self.done
            && !self.reading
            && !self.guide.active();
        for ev in self.nav.update(dt, story, spawning) {
            match &ev {
                NavEvent::ShipArrived { callsign } => {
                    self.say(story, StoryEvent::ShipArrived { callsign });
                    sfx.push(Sfx::Blip);
                }
                NavEvent::ShipHome { callsign, toll } => {
                    self.say(story, StoryEvent::ShipHome { callsign });
                    self.log
                        .push(format!("LOGGED HOME  {callsign}  +{toll} CR"));
                    sfx.push(Sfx::Home);
                    self.flags.insert(format!("home_{callsign}"));
                    let extra = story.line(&format!("home_{callsign}"));
                    if !extra.is_empty() {
                        self.log.push(extra);
                    }
                }
                NavEvent::ShipLost { callsign } => {
                    self.say(story, StoryEvent::ShipLost { callsign });
                    self.log.push(format!("CONTACT LOST  {callsign}"));
                    sfx.push(Sfx::Lost);
                    self.glitch = self.glitch.max(0.5);
                    self.flags.insert(format!("lost_{callsign}"));
                    let extra = story.line(&format!("lost_{callsign}"));
                    if !extra.is_empty() {
                        self.log.push(extra);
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

        // A dimmed beacon reaches less far, and eases back.
        self.dim = (self.dim - dt).max(0.0);
        self.station.brownout = self.dim > 0.0;
        self.station.forced =
            (self.dim > 0.0 && self.flags.contains("dish_given")).then_some((station::DISH, 2));
        let on_station = self.view == View::Console && self.lean > 0.85 && self.tab == Tab::Station;
        for e in self.station.update(dt, input, on_station) {
            self.station_event(e, story, &mut sfx);
        }
        let k = self.station.beacon_scale();
        self.nav.tune.sweep_range = self.base_ranges.0 * k;
        self.nav.tune.pulse_range = self.base_ranges.1 * k;
        self.survey.speed = self.station.dish_speed();

        self.run_director(story, &mut sfx);
        self.track_questions(story, &mut sfx);
        if let Some(key) = self.pending_line.take() {
            let line = story.line(&key);
            if !line.is_empty() {
                self.log.push(line);
            }
        }

        // Replies that were promised to arrive later.
        let mut due = Vec::new();
        self.follow.retain_mut(|(left, key)| {
            *left -= dt;
            if *left <= 0.0 {
                due.push(key.clone());
                false
            } else {
                true
            }
        });
        for key in due {
            self.deliver(&key, story, &mut sfx);
        }

        // COMMS: read and answer while the console shows it; deadlines run regardless.
        let on_comms = self.view == View::Console && self.lean > 0.85 && self.tab == Tab::Comms;
        let mut cev = self.inbox.tick(if self.reading { 0.0 } else { dt * self.time_scale });
        if on_comms {
            cev.extend(self.inbox.update(dt, input, story, &self.flags));
        }
        for e in cev {
            self.comms_event(e, story, &mut sfx);
        }

        // SURVEY: the dish only listens while you look at it.
        self.run_bot(story);
        let on_survey = (self.view == View::Console && self.lean > 0.85 && self.tab == Tab::Survey)
            || self.bot.is_some();
        for e in self
            .survey
            .update(dt, input, story, on_survey, self.station.dish_power())
        {
            match e {
                SurveyEvent::Tick(sig) => {
                    sfx.push(if sig > 0.6 { Sfx::TickHot } else { Sfx::Tick })
                }
                SurveyEvent::Sampled(key) => self.sampled(&key, story, &mut sfx),
            }
        }

        // Tension: a night-long baseline, the dead hours, and what has gone wrong.
        let dead = ((self.frac() - 0.72) / 0.28).clamp(0.0, 1.0);
        let target = (self.plan.tension
            + self.station.dread()
            + 0.45 * dead
            + 0.08 * self.nav.stats.lost as f32
            + if self.glitch > 0.0 { 0.2 } else { 0.0 }
            - if self.calm > 0.0 { 0.12 } else { 0.0 })
        .clamp(0.0, 1.0);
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

    /// Ends the guided night: ordinary rules and traffic from here on.
    fn end_guide(&mut self, story: &Story) {
        let _ = story;
        self.guide = Guide::Done;
        self.nav.tune.safe = false;
    }

    /// The guided first night: one lesson at a time, nothing at risk, no clock.
    fn run_guide(&mut self, dt: f32, input: &Input, story: &Story, sfx: &mut Vec<Sfx>) {
        if !self.guide.active() {
            return;
        }
        self.guide_t += dt;
        let say = |s: &mut Self, key: &str| {
            let line = story.line(key);
            if !line.is_empty() {
                s.log.push(line);
            }
        };
        // "I know this": skip the lesson from the desk.
        if self.guide == Guide::Lean
            && self.view == View::Desk
            && self.lean <= 0.0
            && (input.pressed(Key::Back) || (input.click && input.mouse.is_some_and(desk::skip_hit)))
        {
            self.flags.insert("tut_skip".into());
            say(self, "tut_skip");
            self.end_guide(story);
            sfx.push(Sfx::Confirm);
            return;
        }
        match self.guide {
            Guide::Lean => {
                if self.view == View::Console && self.lean > 0.85 {
                    self.guide = Guide::Plot;
                    self.guide_t = 0.0;
                }
            }
            Guide::Plot => {
                if self.guide_t > 1.8 && self.nav.ships.is_empty() {
                    if let Some(i) = self.nav.spawn_ship(story) {
                        let callsign = self.nav.ships[i].callsign.clone();
                        self.say(story, StoryEvent::ShipArrived { callsign: &callsign });
                        say(self, "tut_plot");
                        sfx.push(Sfx::Blip);
                    }
                } else if self.nav.ships.iter().any(|s| !s.waypoints.is_empty()) {
                    say(self, "tut_good");
                    self.guide = Guide::Home;
                    self.guide_t = 0.0;
                } else if self.guide_t > 14.0 && self.guide_t < 14.1 {
                    say(self, "tut_plot_again");
                }
            }
            Guide::Home => {
                if self.nav.stats.home >= 1 {
                    say(self, "tut_home");
                    self.guide = Guide::Second;
                    self.guide_t = 0.0;
                }
            }
            Guide::Second => {
                if self.guide_t > 7.0 && self.nav.ships.iter().all(|s| !s.active()) {
                    if self.nav.spawn_ship(story).is_some() {
                        say(self, "tut_second");
                        sfx.push(Sfx::Blip);
                        self.guide = Guide::Pulse;
                        self.guide_t = 0.0;
                    }
                }
            }
            Guide::Pulse => {
                // The last lesson: the beacon pulse, then the night is yours.
                if self.guide_t > 9.0 && !self.pulse_taught() {
                    say(self, "tut_pulse");
                    self.flags.insert("tut_pulse_said".into());
                }
                let pulsed = self.pulse_flash > 0.0 || self.nav.pulse.is_some();
                let ships_clear = self.nav.ships.iter().all(|s| !s.active());
                if pulsed || (ships_clear && self.guide_t > 12.0) || self.guide_t > 40.0 {
                    say(self, "tut_done");
                    self.end_guide(story);
                    self.nav.delay_spawn(10.0 * self.nav.tune.pace);
                }
            }
            _ => {}
        }
    }

    /// Once, if a ship has sat unplotted for a long while, say how to plot it.
    fn nudge(&mut self, dt: f32, story: &Story) {
        if self.flags.contains("hint_plot_said") || self.guide.active() || self.autopilot {
            return;
        }
        let waiting = self
            .nav
            .ships
            .iter()
            .any(|s| s.state == ShipState::Holding && !s.locked && s.waypoints.is_empty());
        self.idle_wait = if waiting { self.idle_wait + dt } else { 0.0 };
        if self.idle_wait > 18.0 && self.bot.is_none() {
            self.flags.insert("hint_plot_said".into());
            let line = story.line("hint_plot");
            if !line.is_empty() {
                self.log.push(line);
            }
        }
    }

    fn pulse_taught(&self) -> bool {
        self.flags.contains("tut_pulse_said")
    }

    fn run_director(&mut self, story: &Story, sfx: &mut Vec<Sfx>) {
        while self.next_event < self.plan.cues.len()
            && self.plan.cues[self.next_event].at <= self.frac()
        {
            let cue = self.plan.cues[self.next_event].clone();
            self.next_event += 1;
            if cue.allowed(&self.flags) {
                self.fire(cue.ev, story, sfx);
            }
        }
    }

    fn fire(&mut self, ev: Ev, story: &Story, sfx: &mut Vec<Sfx>) {
        match ev {
            Ev::Say(key) => {
                let line = story.line(&key);
                if !line.is_empty() {
                    self.log.push(line);
                }
            }
            Ev::Glitch(secs) => {
                self.glitch = self.glitch.max(secs);
                sfx.push(Sfx::Static);
            }
            Ev::Ghost(life) => {
                let at = ghost_spot(self.nav.freshest_rock());
                let label = if story.line("ghost_label").is_empty() {
                    "UNK"
                } else {
                    story.line("ghost_label")
                };
                self.nav.spawn_ghost(label, at, Vec2::new(-1.5, 0.4), life);
                sfx.push(Sfx::Warn);
            }
            Ev::SkipBeat => self.skip_beat = true,
            Ev::Arrival(callsign) => {
                if let Some(p) = story.pilot(&callsign) {
                    if self
                        .nav
                        .spawn_named(&p.callsign, p.skill, p.nerve)
                        .is_some()
                    {
                        sfx.push(Sfx::Blip);
                    }
                }
            }
            Ev::Heartbeat => sfx.push(Sfx::Heartbeat),
            Ev::Message(key) => self.deliver(&key, story, sfx),
            Ev::Target(key) => {
                if story.targets.contains_key(&key) {
                    self.flags.insert(format!("seen_{key}"));
                    if self.survey.add(&key, story) {
                        self.log.push(format!(
                            "DISH: NEW SOURCE LOGGED. {}",
                            story.targets[&key].label
                        ));
                        sfx.push(Sfx::Blip);
                    }
                }
            }
            Ev::Flag(f) => {
                self.flags.insert(f);
            }
            Ev::Figure(cam, secs) => {
                if let Some(i) = station::CAMS.iter().position(|c| *c == cam) {
                    self.station.summon(i, secs);
                    self.flags.insert("figure_seen".into());
                }
            }
            Ev::Trip(sys) => {
                if let Some(i) = station::SYSTEMS.iter().position(|s| *s == sys) {
                    if self.station.trip(i) {
                        self.station_event(StationEvent::Tripped(i), story, sfx);
                    }
                }
            }
            Ev::Dim(secs) => {
                self.dim = self.dim.max(secs);
                sfx.push(Sfx::Warn);
            }
            Ev::Credits(n) => {
                if n >= 0 {
                    self.earned_other += n as u32;
                    self.log.push(format!("AUTHORITY BONUS  +{n} CR"));
                } else {
                    self.earned_other = self.earned_other.saturating_sub((-n) as u32);
                }
            }
        }
    }

    fn deliver(&mut self, key: &str, story: &Story, sfx: &mut Vec<Sfx>) {
        if self.inbox.deliver(key, story) {
            if let Some(t) = story.thread(key) {
                self.log.push(format!(
                    "{} {}: {}",
                    if t.doc { "FILED" } else { "MESSAGE" },
                    t.from,
                    t.subject
                ));
            }
            sfx.push(Sfx::Blip);
        }
    }

    fn sampled(&mut self, key: &str, story: &Story, sfx: &mut Vec<Sfx>) {
        let Some(t) = story.targets.get(key) else {
            return;
        };
        let pay = if self.upgrades.contains("dish") {
            t.reward * 125 / 100
        } else {
            t.reward
        };
        self.earned_other += pay;
        self.flags.insert(format!("sampled_{key}"));
        if let Some(f) = &t.flag {
            self.flags.insert(f.clone());
        }
        if let Some(n) = t.note {
            self.flags.insert(format!("note_{n}"));
        }
        self.log
            .push(format!("SAMPLE TAKEN: {}  +{} CR", t.label, pay));
        sfx.push(Sfx::Home);
        if let Some(th) = &t.thread {
            self.deliver(th, story, sfx);
        }
    }

    fn comms_event(&mut self, ev: CommsEvent, story: &Story, sfx: &mut Vec<Sfx>) {
        match ev {
            CommsEvent::Opened(key) => {
                self.flags.insert(format!("read_{key}"));
            }
            CommsEvent::Sent { key, reply } => {
                sfx.push(Sfx::Confirm);
                if let Some(r) = story.thread(&key).and_then(|t| t.replies.get(reply)) {
                    self.flags.insert(format!("replied_{key}"));
                    if let Some(f) = &r.flag {
                        self.flags.insert(f.clone());
                    }
                    if !r.answer.is_empty() {
                        self.log.push(r.answer.clone());
                    }
                    if let Some((next, after)) = &r.follow {
                        self.follow.push((*after, next.clone()));
                    }
                }
            }
            CommsEvent::Lapsed(key) => {
                self.flags.insert(format!("missed_{key}"));
                sfx.push(Sfx::Lost);
                self.glitch = self.glitch.max(0.4);
            }
        }
    }

    /// The scripted player's turn: answer what is waiting, tune the dish to the next source.
    fn run_bot(&mut self, story: &Story) {
        let Some(choice) = self.bot else { return };
        let keys: Vec<String> = self
            .inbox
            .items
            .iter()
            .filter(|i| i.answered.is_none() && !i.lapsed)
            .map(|i| i.key.clone())
            .collect();
        for key in keys {
            let Some(t) = story.thread(&key) else {
                continue;
            };
            if t.replies.is_empty() {
                continue;
            }
            let idx = if key == "final_call" {
                if choice.is_empty() {
                    continue;
                }
                t.replies
                    .iter()
                    .position(|r| r.flag.as_deref() == Some(choice))
                    .unwrap_or(0)
            } else {
                t.replies
                    .iter()
                    .position(|r| r.requires.iter().all(|f| self.flags.contains(f)))
                    .unwrap_or(0)
            };
            if let Some(ev) = self.inbox.answer(&key, idx) {
                let mut sink = Vec::new();
                self.comms_event(ev, story, &mut sink);
            }
        }
        for t in self.station.tripped.iter_mut() {
            *t = false;
        }
        if let Some(i) = self.survey.entries.iter().position(|e| !e.done) {
            self.survey.sel = i;
            if let Some(t) = story.targets.get(&self.survey.entries[i].key) {
                self.survey.freq = t.freq;
                self.survey.gain = t.gain;
            }
        }
    }

    /// Screenshot aid: park the dish a hair off the first open source.
    pub fn demo_tune(&mut self, story: &Story) {
        if let Some(f) = self.station.figure.as_mut() {
            f.stage = 3;
        }
        if let Some(i) = self.survey.entries.iter().position(|e| !e.done) {
            self.survey.sel = i;
            if let Some(t) = story.targets.get(&self.survey.entries[i].key) {
                self.survey.freq = t.freq + 0.012;
                self.survey.gain = t.gain - 0.04;
            }
        }
    }

    fn station_event(&mut self, ev: StationEvent, _story: &Story, sfx: &mut Vec<Sfx>) {
        match ev {
            StationEvent::Tripped(s) => {
                self.log
                    .push(format!("FAULT: {} BREAKER TRIPPED", station::SYSTEMS[s]));
                sfx.push(Sfx::Warn);
                self.glitch = self.glitch.max(0.3);
            }
            StationEvent::Reset(s) => {
                self.log
                    .push(format!("{} BREAKER CLOSED", station::SYSTEMS[s]));
                sfx.push(Sfx::Confirm);
            }
            StationEvent::FigureStep(_) => {
                sfx.push(Sfx::Heartbeat);
                self.glitch = self.glitch.max(0.25);
            }
            StationEvent::FigureClose => {
                self.flags.insert("figure_close".into());
                self.log
                    .push("THE FIGURE IS AT THE GLASS. IT IS LOOKING AT YOU. THEN IT IS NOT.");
                self.glitch = self.glitch.max(1.2);
                sfx.push(Sfx::Static);
                sfx.push(Sfx::Heartbeat);
            }
            StationEvent::FigureGone => {}
        }
    }

    fn tab_locked(&self, tab: Tab) -> bool {
        self.plan.locked.iter().any(|l| l == tab.label())
    }

    fn handle_view(&mut self, dt: f32, input: &Input, sfx: &mut Vec<Sfx>) {
        let step = dt / LEAN_SECS;
        match self.view {
            View::Desk => {
                self.lean = (self.lean - step).max(0.0);
                let click_cat = input.click && input.mouse.is_some_and(desk::cat_hit);
                if (click_cat || input.pressed(Key::C)) && self.lean <= 0.0 {
                    if self.purr <= 0.5 {
                        self.pets += 1;
                        // Her purr settles you: the room's dread eases off a little.
                        self.tension = (self.tension - 0.12).max(0.0);
                        self.calm = 14.0;
                        if self.pets == 1 {
                            let n = (self.night % 4) + 1;
                            let line = format!("pet_{n}");
                            self.pending_line = Some(line);
                        }
                    }
                    self.purr = 2.6;
                    sfx.push(Sfx::Purr);
                }
                let fkey = [Key::F1, Key::F2, Key::F3, Key::F4]
                    .iter()
                    .position(|k| input.pressed(*k))
                    .filter(|i| !self.tab_locked(Tab::ALL[*i]));
                let click_monitor = input.click && input.mouse.is_some_and(desk::monitor_hit);
                if input.pressed(Key::PrevTab) || input.pressed(Key::NextTab) {
                    self.view = View::Console;
                    sfx.push(Sfx::Lean);
                } else if input.pressed(Key::Enter)
                    || input.pressed(Key::Space)
                    || click_monitor
                    || fkey.is_some()
                {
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

    /// The next unlocked tab `step` places along (shoulder buttons).
    fn step_tab(&self, step: i32) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        for k in 1..=4 {
            let t = Tab::ALL[(i + step * k).rem_euclid(4) as usize];
            if !self.tab_locked(t) {
                return t;
            }
        }
        self.tab
    }

    fn handle_console(&mut self, dt: f32, input: &Input, sfx: &mut Vec<Sfx>) {
        for (k, step) in [(Key::PrevTab, -1), (Key::NextTab, 1)] {
            if input.pressed(k) {
                let t = self.step_tab(step);
                if t != self.tab {
                    self.tab = t;
                    sfx.push(Sfx::Select);
                }
            }
        }
        for (i, k) in [Key::F1, Key::F2, Key::F3, Key::F4].iter().enumerate() {
            if input.pressed(*k) && self.tab != Tab::ALL[i] {
                if self.tab_locked(Tab::ALL[i]) {
                    sfx.push(Sfx::Deny);
                } else {
                    self.tab = Tab::ALL[i];
                    sfx.push(Sfx::Select);
                }
            }
        }
        if input.click {
            if let Some(m) = input.mouse {
                if let Some(i) = chrome::tab_rects().iter().position(|r| r.contains(m)) {
                    if self.tab != Tab::ALL[i] {
                        if self.tab_locked(Tab::ALL[i]) {
                            sfx.push(Sfx::Deny);
                        } else {
                            self.tab = Tab::ALL[i];
                            sfx.push(Sfx::Select);
                        }
                    }
                }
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
        let mut d = Vec2::new(
            input.axis(Key::Left, Key::Right),
            input.axis(Key::Up, Key::Down),
        );
        if d != Vec2::ZERO {
            // Keys give full speed; a stick gives as much as it is pushed.
            d = d.clamp_length_max(1.0) * if input.held(Key::Shift) { 130.0 } else { 70.0 } * dt;
            let cur = self.cursor.unwrap_or(Vec2::new(110.0, nav::PLOT_H / 2.0));
            self.cursor =
                Some((cur + d).clamp(Vec2::ZERO, Vec2::new(nav::PLOT_W - 1.0, nav::PLOT_H - 1.0)));
        }
        // Mouse: a traffic row or a ship on the plot selects it, the pulse readout fires.
        let mut consumed = false;
        if input.click {
            if let Some(m) = input.mouse {
                if let Some(i) = nav_view::traffic_hit(&self.nav, m) {
                    consumed = true;
                    if self.nav.selected != Some(i) {
                        self.nav.selected = Some(i);
                        sfx.push(Sfx::Select);
                    }
                } else if nav_view::pulse_hit(m) {
                    consumed = true;
                    if !self.nav.fire_pulse() {
                        sfx.push(Sfx::Deny);
                    }
                } else if nav_view::in_plot(m)
                    && self.nav.select_near(nav_view::plot_from_canvas(m), 5.0)
                {
                    consumed = true;
                    sfx.push(Sfx::Select);
                }
            }
        }
        let click = !consumed && ((input.click && self.cursor.is_some()) || input.pressed(Key::Enter));
        if click {
            if let Some(c) = self.cursor {
                sfx.push(if self.nav.add_waypoint(c) {
                    Sfx::Select
                } else {
                    Sfx::Deny
                });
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
            if self.upgrades.contains("autoplot")
                && self
                    .nav
                    .selected_ship()
                    .is_some_and(|s| s.active() && !s.locked && s.waypoints.is_empty())
            {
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

    fn badges(&self, story: &Story) -> [Badge; 4] {
        let new_target = self.survey.open() > 0 && self.tab != Tab::Survey;
        [
            Badge(self.waiting().min(9) as u8),
            Badge(new_target as u8),
            Badge(
                (self.station.any_tripped()
                    || self.station.figure.is_some()
                    || self.station.brownout) as u8,
            ),
            Badge(
                (self.inbox.unread()
                    + self
                        .inbox
                        .items
                        .iter()
                        .filter(|i| i.left.is_some() && i.answered.is_none() && !i.lapsed)
                        .count()
                        .min(1))
                .min(9) as u8
                    * (self.inbox.waiting(story) + self.inbox.unread() > 0) as u8,
            ),
        ]
    }

    /// Anselm's margin note for whatever mechanic is in front of the player.
    /// Lessons are one-shot: each sets `coach_<id>` when its last step is done.
    fn coach_panel(&self) -> Option<Panel> {
        use crate::coach::Step;
        if self.autopilot || self.bot.is_some() || self.flags.contains("tut_skip") {
            return None;
        }
        let tabs = chrome::tab_rects();
        let step = |text, done, at| Step { text, done, at };
        let id = |n: &str| self.flags.contains(&format!("coach_{n}"));
        // The guided first night, one skill at a time.
        match self.guide {
            Guide::Plot => {
                let drawn = self.nav.ships.iter().any(|s| !s.waypoints.is_empty());
                return Some(Panel {
                    title: "ANSELM: PLOT A LINE",
                    steps: vec![
                        step("CLICK THE RADAR: DROP POINTS FOR THE SHIP", drawn, None),
                        step("END ON THE STATION. R-CLICK UNDOES A POINT", false, None),
                        step("THEN WATCH IT FLY YOUR LINE", false, None),
                    ],
                });
            }
            Guide::Home => {
                return Some(Panel {
                    title: "ANSELM: DOCKING",
                    steps: vec![
                        step("CLICK THE RADAR: DROP POINTS FOR THE SHIP", true, None),
                        step("THE SHIP FOLLOWS YOUR LINE ON ITS OWN", true, None),
                        step("A SHIP DOCKED IS A SHIP HOME. THAT IS THE JOB", false, None),
                    ],
                });
            }
            Guide::Second => {
                return Some(Panel {
                    title: "ANSELM: ROCKS",
                    steps: vec![
                        step("SHIPS HOME", true, None),
                        step("NEW CONTACT: BEND ITS LINE AROUND ROCKS", false, None),
                        step("TAB PICKS THE NEXT SHIP", false, None),
                    ],
                });
            }
            Guide::Pulse => {
                return Some(Panel {
                    title: "ANSELM: THE BEACON",
                    steps: vec![
                        step("A DRIFTING PILOT CAN BE CALLED BACK", false, None),
                        step("SPACE FIRES THE BEACON PULSE", self.pulse_flash > 0.0, None),
                        step("IT COSTS A LITTLE. DO NOT LEAN ON IT", false, None),
                    ],
                });
            }
            Guide::Lean | Guide::Done | Guide::Off => {}
        }
        if self.night == 0 && self.guide != Guide::Done {
            return None;
        }
        // The dish: a first signal to tune.
        if !id("dish")
            && self.survey.open() > 0
            && !self.survey.entries.iter().any(|e| e.done)
        {
            let on = self.tab == Tab::Survey;
            return Some(Panel {
                title: "ANSELM: THE DISH",
                steps: vec![
                    step("F2 OPENS SURVEY", on, Some(tabs[1])),
                    step("ARROWS TUNE THE DISH. SHIFT: FINE. TAB: SOURCE", self.survey.lock > 0.5, Some(crate::survey::SCOPE)),
                    step("HOLD ON THE HOT SPOT UNTIL THE LOCK FILLS", false, None),
                ],
            });
        }
        // Replies have a clock.
        let pending = self
            .inbox
            .items
            .iter()
            .any(|i| i.left.is_some() && i.answered.is_none() && !i.lapsed);
        if !id("reply") && pending {
            let on = self.tab == Tab::Comms;
            let read = self.inbox.items.iter().any(|i| i.left.is_some() && i.read);
            return Some(Panel {
                title: "ANSELM: A CALL WAITS",
                steps: vec![
                    step("F4 OPENS COMMS", on, Some(tabs[3])),
                    step("UP/DN PICKS A MESSAGE. IT WAITS WHILE YOU READ", on && read, None),
                    step("1-3 PICKS A REPLY. ENTER SENDS. CLOCK RUNS", false, None),
                ],
            });
        }
        // Breakers trip.
        if !id("breaker") && self.station.any_tripped() {
            let on = self.tab == Tab::Station;
            return Some(Panel {
                title: "ANSELM: A BREAKER TRIPPED",
                steps: vec![
                    step("F3 OPENS STATION", on, Some(tabs[2])),
                    step("UP/DN PICKS THE TRIPPED BREAKER", on && self.station.sel_tripped(), None),
                    step("HOLD ENTER UNTIL IT CLOSES", false, None),
                ],
            });
        }
        None
    }

    /// Sets the `coach_` flags as lessons are completed.
    fn track_coach(&mut self) {
        let set = |s: &mut Self, n: &str| {
            s.flags.insert(format!("coach_{n}"));
        };
        if self.survey.entries.iter().any(|e| e.done) {
            set(self, "dish");
        }
        if self.inbox.items.iter().any(|i| i.left.is_some() && i.answered.is_some()) {
            set(self, "reply");
        }
        if self.flags.contains("coach_breaker_seen") && !self.station.any_tripped() {
            set(self, "breaker");
        }
        if self.station.any_tripped() && self.tab == Tab::Station {
            self.flags.insert("coach_breaker_seen".into());
        }
    }

    /// Draws the console screen into its own canvas.
    fn draw_console(&mut self, story: &Story) {
        let mut c = std::mem::replace(&mut self.console, PixelCanvas::new(1, 1));
        c.clear(BLACK);
        if let Some(log) = &mut c.text_log {
            log.clear();
        }
        chrome::status_bar(
            &mut c,
            &story.station,
            self.night,
            self.clock_min(),
            self.credits(),
        );
        chrome::credit_gain(
            &mut c,
            &story.station,
            self.night,
            self.clock_min(),
            self.credits(),
            self.gain.0,
            self.gain.1,
        );
        let locked = Tab::ALL.map(|t| self.tab_locked(t));
        chrome::tabs(&mut c, self.tab, self.badges(story), locked, self.time);
        match self.tab {
            Tab::Nav => {
                nav_view::draw(&mut c, &self.nav, story, self.cursor, self.time);
                kit::hint(&mut c, 252, 14, "SPC", "PULSE");
            }
            Tab::Survey => {
                self.survey.draw(&mut c, story, self.time);
                kit::hint(&mut c, 252, 14, "ARW", "TUNE");
            }
            Tab::Comms => {
                self.inbox.draw(&mut c, story, &self.flags, self.time);
                kit::hint(&mut c, 252, 14, "1-3", "REPLY");
            }
            Tab::Station => {
                self.station
                    .draw(&mut c, &self.flags, self.time, self.tension);
                kit::hint(&mut c, 252, 14, "1-3", "CAM");
            }
        }
        match self.coach_panel() {
            Some(p) if !self.log.busy() => {
                crate::coach::draw(&mut c, &p, self.time)
            }
            _ => chrome::log_box(&mut c, &self.log, self.time),
        }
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
            purr: self.purr,
            questions: self
                .questions
                .iter()
                .filter(|q| **q == crate::notebook::Q::Open)
                .count(),
            guide_note: self.guide == Guide::Lean,
            console: &self.console,
        };
        desk::draw(out, &v, self.lean);
        if self.lean <= 0.0 {
            self.title_card(out);
        }
        if self.notebook {
            crate::notebook::draw(out, story, &self.flags, self.notebook_sel, self.time);
        }
    }

    /// Notes new and answered questions on the radio as the flags change.
    fn track_questions(&mut self, story: &Story, sfx: &mut Vec<Sfx>) {
        use crate::notebook::Q;
        let now = crate::notebook::states(story, &self.flags);
        for (i, q) in now.iter().enumerate() {
            let was = self.questions.get(i).copied().unwrap_or(Q::Hidden);
            if *q == was {
                continue;
            }
            let ask = &story.questions[i].ask;
            match q {
                Q::Open => self.log.push(format!("NOTEBOOK: NEW QUESTION. {ask}")),
                Q::Answered => {
                    self.log.push(format!("NOTEBOOK: ANSWERED. {ask}"));
                    sfx.push(Sfx::Confirm);
                }
                Q::Hidden => {}
            }
        }
        self.questions = now;
    }

    /// The night's name and handover, typed over the window as the shift opens.
    fn title_card(&self, c: &mut PixelCanvas) {
        const SHOW: f32 = 9.0;
        let t = self.time;
        if t >= SHOW || self.plan.title.is_empty() {
            return;
        }
        let r = kit::Rect::new(44, 15, 232, 56);
        // Wipe open and shut, like a scanline drawing it.
        let open = (t / 0.35).min(1.0).min((SHOW - t) / 0.35);
        let h = (r.h as f32 * open) as i32;
        if h <= 2 {
            return;
        }
        let y0 = r.y + (r.h - h) / 2;
        c.fill_rect(r.x, y0, r.w, h, BLACK);
        c.rect(r.x, y0, r.w, h, MID);
        if open < 1.0 {
            return;
        }
        let head = format!(
            "NIGHT {:02}  {}",
            self.night + 1,
            chrome::clock_text(self.clock_min())
        );
        c.text(r.x + 8, r.y + 5, &head, MID);
        crate::art::portrait(
            c,
            r.right() - 28,
            r.y + 5,
            crate::art::Who::Vesper,
            self.time,
        );
        let typed = ((t - 0.4) * 30.0).max(0.0) as usize;
        let title: String = self.plan.title.chars().take(typed).collect();
        c.text_scaled(r.x + 8, r.y + 15, &title, BRIGHT, 2);
        let rest = typed.saturating_sub(self.plan.title.chars().count() + 8);
        let mut left = rest;
        let brief = self
            .plan
            .handover
            .split_once(". ")
            .filter(|(a, _)| a.starts_with("NIGHT"))
            .map(|(_, b)| b)
            .unwrap_or(&self.plan.handover);
        for (i, l) in kit::wrap(brief, 36).iter().take(2).enumerate() {
            let n = l.chars().count();
            let shown: String = l.chars().take(left).collect();
            left = left.saturating_sub(n);
            c.text(r.x + 8, r.y + 36 + i as i32 * 9, &shown, MID);
        }
    }

    /// Layout tests: record every label the console draws.
    #[allow(dead_code)]
    pub fn record_text(&mut self) {
        self.console.text_log = Some(Vec::new());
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
        let (mut s, story) = fresh(3);
        s.update(0.016, &Input::with_pressed(&[Key::F3]), &story);
        assert_eq!((s.view, s.tab), (View::Console, Tab::Station));
    }

    #[test]
    fn locked_tabs_refuse_and_unlock_on_later_nights() {
        let (mut s, story) = fresh(0);
        assert!(
            s.tab_locked(Tab::Survey) && s.tab_locked(Tab::Station) && !s.tab_locked(Tab::Comms)
        );
        s.update(0.016, &Input::with_pressed(&[Key::F2]), &story);
        assert_eq!(s.view, View::Desk, "a locked tab must not lean you in");
        s.update(0.016, &Input::with_pressed(&[Key::F4]), &story);
        assert_eq!((s.view, s.tab), (View::Console, Tab::Comms));
        for _ in 0..40 {
            s.update(0.02, &Input::default(), &story);
        }
        s.update(0.016, &Input::with_pressed(&[Key::F2]), &story);
        assert_eq!(s.tab, Tab::Comms, "still locked once leaned in");
        let (s4, _) = fresh(3);
        assert!(!s4.tab_locked(Tab::Survey) && !s4.tab_locked(Tab::Station));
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
        let (mut s, story) = fresh(1);
        for _ in 0..(14.0 / 0.05) as usize {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(!s.nav.ships.is_empty(), "a ship should have called in");
        assert!(s.waiting() >= 1);
        assert!(s.clock_min() > 20.0);
    }

    #[test]
    fn every_night_can_be_played_to_the_end_by_autopilot() {
        for night in 0..Story::builtin().night_count() {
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
            assert!(
                r.home + r.lost >= 2,
                "night {night}: nobody came in ({} home, {} lost)",
                r.home,
                r.lost
            );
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
        assert!(
            r.flags.contains("home_WREN-4") || r.flags.contains("lost_WREN-4"),
            "WREN-4 must end up home or lost: {:?}",
            r.flags
        );
        assert!(s.log.lines().iter().any(|l| l.contains("WREN-4")));
        assert!(s.inbox.has("mara_call"));
    }

    #[test]
    fn the_guided_night_holds_the_clock_until_the_first_ship_is_home() {
        let (mut s, story) = fresh(0);
        assert_eq!(s.guide, Guide::Lean);
        // At the desk nothing arrives and the clock waits.
        for _ in 0..200 {
            s.update(0.05, &Input::default(), &story);
        }
        assert_eq!(s.t, 0.0);
        assert!(s.nav.ships.is_empty());
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..80 {
            s.update(0.05, &Input::default(), &story);
        }
        assert_eq!(s.guide, Guide::Plot);
        assert_eq!(s.nav.ships.len(), 1, "one practice ship");
        assert_eq!(s.t, 0.0, "the clock waits for the first line");
        // Plotting a line moves the lesson on; the clock still waits until it docks.
        s.nav.ships[0].waypoints.push(Vec2::new(40.0, 40.0));
        s.update(0.05, &Input::default(), &story);
        assert_eq!(s.guide, Guide::Home);
        assert!(s.log.contains("THE LINE HOLDS"));
    }

    #[test]
    fn nothing_can_be_lost_while_the_night_is_guided() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..80 {
            s.update(0.05, &Input::default(), &story);
        }
        let rock = s.nav.rocks[0].pos;
        s.nav.ships[0].pos = rock;
        for _ in 0..10 {
            s.update(0.05, &Input::default(), &story);
        }
        assert_eq!(s.nav.stats.lost, 0);
        // Skipping the lesson makes the rocks deadly again.
        let (mut k, story) = fresh(0);
        k.update(0.016, &Input::with_pressed(&[Key::Back]), &story);
        assert_eq!(k.guide, Guide::Done);
        assert!(k.flags.contains("tut_skip"));
        assert!(!k.nav.tune.safe);
    }

    #[test]
    fn the_mouse_switches_tabs_and_selects_ships() {
        let (mut s, story) = fresh(3);
        s.view = View::Console;
        s.lean = 1.0;
        let r = chrome::tab_rects()[1];
        let at = Vec2::new(r.x as f32 + 3.0, r.y as f32 + 3.0);
        s.update(0.016, &Input::clicking(at), &story);
        assert_eq!(s.tab, Tab::Survey);
        // Back on NAV, clicking a ship that is not selected selects it instead of plotting.
        let r = chrome::tab_rects()[0];
        s.update(
            0.016,
            &Input::clicking(Vec2::new(r.x as f32 + 3.0, r.y as f32 + 3.0)),
            &story,
        );
        assert_eq!(s.tab, Tab::Nav);
        s.nav.spawn_named("AAA-1", 0.5, 0.5);
        s.nav.spawn_named("BBB-2", 0.5, 0.5);
        s.nav.ships[0].pos = Vec2::new(60.0, 30.0);
        s.nav.ships[1].pos = Vec2::new(120.0, 90.0);
        s.nav.selected = Some(0);
        let on = Vec2::new(120.0 + nav_view::PLOT_X as f32, 90.0 + nav_view::PLOT_Y as f32);
        s.update(0.016, &Input::clicking(on), &story);
        assert_eq!(s.nav.selected, Some(1));
        assert!(s.nav.ships[1].waypoints.is_empty(), "selecting does not plot");
    }

    #[test]
    fn reading_a_message_pauses_the_clock_and_arrivals() {
        let (mut s, story) = fresh(1);
        s.view = View::Console;
        s.lean = 1.0;
        s.tab = Tab::Comms;
        s.update(0.05, &Input::default(), &story);
        s.inbox.deliver("dez_hello", &story);
        let t0 = s.t;
        for _ in 0..40 {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(s.reading);
        assert_eq!(s.t, t0, "the night waits while you read");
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
        assert_eq!(s.next_event, s.plan.cues.len());
    }

    #[test]
    fn waypoint_clicks_work_in_the_console() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..80 {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(s.nav.selected.is_some(), "no ship to plot for");
        let at = Vec2::new(
            nav_view::PLOT_X as f32 + 60.0,
            nav_view::PLOT_Y as f32 + 40.0,
        );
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
        assert_eq!(
            out.pixels(),
            s.console_canvas().pixels(),
            "fully leaned in shows exactly the console"
        );
    }

    #[test]
    fn shoulder_buttons_step_through_unlocked_tabs_and_lean_in_from_the_desk() {
        let (mut s, story) = fresh(0); // night 1: SURVEY and STATION locked
        s.update(0.016, &Input::with_pressed(&[Key::NextTab]), &story);
        assert_eq!(s.view, View::Console);
        for _ in 0..40 {
            s.update(0.02, &Input::default(), &story);
        }
        assert_eq!(s.tab, Tab::Nav);
        s.update(0.016, &Input::with_pressed(&[Key::NextTab]), &story);
        assert_eq!(s.tab, Tab::Comms, "locked tabs are skipped");
        s.update(0.016, &Input::with_pressed(&[Key::NextTab]), &story);
        assert_eq!(s.tab, Tab::Nav, "wraps around");
        s.update(0.016, &Input::with_pressed(&[Key::PrevTab]), &story);
        assert_eq!(s.tab, Tab::Comms);
    }

    #[test]
    fn the_stick_steers_the_radar_cursor_in_proportion() {
        let (mut s, story) = fresh(0);
        s.update(0.016, &Input::with_pressed(&[Key::Enter]), &story);
        for _ in 0..40 {
            s.update(0.02, &Input::default(), &story);
        }
        let start = Vec2::new(110.0, nav::PLOT_H / 2.0);
        let mut half = Input::default();
        half.stick = Vec2::new(0.5, 0.0);
        s.update(0.1, &half, &story);
        let a = s.cursor.unwrap();
        assert!(
            (a.x - start.x - 3.5).abs() < 0.01 && (a.y - start.y).abs() < 0.01,
            "{a:?}"
        );
        let mut full = Input::default();
        full.stick = Vec2::new(1.0, 0.0);
        s.update(0.1, &full, &story);
        assert!((s.cursor.unwrap().x - a.x - 7.0).abs() < 0.01);
    }
}
