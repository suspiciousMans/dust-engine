//! Layout audit: plays every night with the scripted player and draws every screen
//! (all tabs, every inbox item, every survey source, report, shop, endings) with
//! text recording on. Fails on labels that overlap or leave the canvas.
//! `PHOSPHOR_GALLERY=dir cargo test -p phosphor gallery` also writes 4x PNGs.

use dust_engine::pixel::{PixelCanvas, TextBox};

use crate::chrome::{self, Tab};
use crate::game::Game;
use crate::input::{Input, Key};
use crate::report::Report;
use crate::save::Save;
use crate::shift::{Guide, Shift, View};
use crate::story::Story;

struct Audit {
    dir: Option<std::path::PathBuf>,
    problems: Vec<String>,
    shots: usize,
    prefix: &'static str,
}

impl Audit {
    fn new(prefix: &'static str) -> Self {
        let dir = std::env::var_os("PHOSPHOR_GALLERY")
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
        }
        Self {
            dir,
            problems: Vec::new(),
            shots: 0,
            prefix,
        }
    }

    fn check(&mut self, name: &str, c: &PixelCanvas) {
        self.shots += 1;
        let boxes: &[TextBox] = c.text_log.as_deref().unwrap_or(&[]);
        for (i, a) in boxes.iter().enumerate() {
            if a.x < 0 || a.y < 0 || a.x + a.w > chrome::W || a.y + a.h > chrome::H {
                self.problems.push(format!("{name}: off canvas {a:?}"));
            }
            for b in &boxes[i + 1..] {
                if a.overlaps(b) {
                    self.problems.push(format!(
                        "{name}: {:?} @({},{}) overlaps {:?} @({},{})",
                        a.text, a.x, a.y, b.text, b.x, b.y
                    ));
                }
            }
        }
        if let Some(d) = &self.dir {
            let (w, h) = (c.width() as u32, c.height() as u32);
            let img = image::RgbaImage::from_raw(w, h, c.pixels().to_vec()).unwrap();
            let big =
                image::imageops::resize(&img, w * 4, h * 4, image::imageops::FilterType::Nearest);
            big.save(d.join(format!("{}{name}.png", self.prefix)))
                .unwrap();
        }
    }
}

fn rec() -> PixelCanvas {
    let mut c = PixelCanvas::new(chrome::W as u32, chrome::H as u32);
    c.text_log = Some(Vec::new());
    c
}

fn shoot_shift(a: &mut Audit, s: &mut Shift, story: &Story, tag: &str, every_item: bool) {
    let tab0 = s.tab;
    for tab in Tab::ALL {
        s.tab = tab;
        let mut out = rec();
        s.render(&mut out, story);
        a.check(
            &format!("{tag}_{}", tab.label().to_lowercase()),
            s.console_canvas(),
        );
    }
    if !every_item {
        s.tab = tab0;
        return;
    }
    // Every inbox item and every survey source.
    let (isel, ssel) = (s.inbox.sel, s.survey.sel);
    s.tab = Tab::Comms;
    for i in 0..s.inbox.items.len() {
        s.inbox.sel = i;
        s.inbox.reveal();
        let mut out = rec();
        s.render(&mut out, story);
        a.check(&format!("{tag}_comms_{i:02}"), s.console_canvas());
    }
    s.tab = Tab::Survey;
    for i in 0..s.survey.entries.len() {
        s.survey.sel = i;
        let mut out = rec();
        s.render(&mut out, story);
        a.check(&format!("{tag}_survey_{i:02}"), s.console_canvas());
    }
    s.inbox.sel = isel;
    s.survey.sel = ssel;
    s.tab = tab0;
}

fn clear(c: &mut PixelCanvas) {
    if let Some(l) = &mut c.text_log {
        l.clear();
    }
}

fn pin(pad: bool, keys: &[Key]) -> Input {
    let mut i = Input::with_pressed(keys);
    i.pad = pad;
    i
}

#[test]
fn gallery_every_screen_lays_out_cleanly() {
    run(false);
}

#[test]
fn gallery_with_controller_prompts() {
    run(true);
}

fn run(pad: bool) {
    crate::kit::set_pad_prompts(pad);
    let story = Story::builtin();
    let mut a = Audit::new(if pad { "pad_" } else { "" });
    let mut save = Save::default();
    for n in 0..story.night_count() {
        let mut s = Shift::new(n, 9, &save, &story);
        s.autopilot = true;
        s.bot = Some("final_sing");
        s.record_text();
        // Desk view once per night, with the night's title card up.
        for _ in 0..40 {
            s.update(0.1, &pin(pad, &[]), &story);
        }
        let mut out = rec();
        s.render(&mut out, &story);
        a.check(&format!("n{}_desk", n + 1), &out);
        // The notebook, with everything the story knows so far.
        let mut flags = s.flags.clone();
        for q in &story.questions {
            if n >= 3 {
                flags.extend(q.close_any.iter().cloned());
            }
            flags.extend(q.open_any.iter().cloned());
        }
        let mut out = rec();
        crate::notebook::draw(&mut out, &story, &flags, if n >= 3 { 2 } else { 0 }, 1.0);
        a.check(&format!("n{}_notebook", n + 1), &out);
        s.view = View::Console;
        s.lean = 1.0;
        let marks = [0.3, 0.7, 0.99];
        let mut next = 0;
        while !s.done {
            s.update(0.1, &pin(pad, &[]), &story);
            s.view = View::Console;
            s.lean = 1.0;
            if next < marks.len() && s.frac() >= marks[next] {
                shoot_shift(
                    &mut a,
                    &mut s,
                    &story,
                    &format!("n{}_{:02}", n + 1, (marks[next] * 100.0) as i32),
                    next + 1 == marks.len(),
                );
                next += 1;
            }
        }
        let mut r = Report::new(s.result(), &save, &story);
        let mut c = rec();
        r.update(5.0, &pin(pad, &[]), &story);
        r.render(&mut c, &story);
        a.check(&format!("n{}_report_log", n + 1), &c);
        r.update(0.0, &pin(pad, &[Key::Enter]), &story);
        r.update(5.0, &pin(pad, &[]), &story);
        clear(&mut c);
        r.render(&mut c, &story);
        a.check(&format!("n{}_report_shop", n + 1), &c);
        save = r.finish();
    }
    // Title, controls, boot, pause, endings.
    let mut g = Game::new(Story::builtin(), None, 9);
    for (name, keys) in [("title", vec![]), ("help", vec![Key::Down, Key::Enter])] {
        for k in keys {
            g.update(0.05, &pin(pad, &[k]));
        }
        g.update(3.0, &pin(pad, &[]));
        let mut c = rec();
        g.render(&mut c);
        a.check(name, &c);
    }
    // A save mid-shift: title shows progress, boot shows the recap.
    let mut g2 = Game::new(Story::builtin(), None, 9);
    g2.save = save.clone();
    g2.save.night = 3;
    g2.save.endings_seen.insert("home".into());
    let mut c = rec();
    g2.render(&mut c);
    a.check("title_continue", &c);
    g2.update(0.05, &pin(pad, &[Key::Enter]));
    g2.update(0.1, &pin(pad, &[]));
    let mut c = rec();
    g2.render(&mut c);
    a.check("boot_previously", &c);
    let mut c = rec();
    g.start_night(0);
    g.update(0.05, &pin(pad, &[Key::Esc]));
    g.render(&mut c);
    a.check("pause", &c);
    for (i, e) in story.endings.iter().enumerate() {
        let mut c = rec();
        let mut sv = save.clone();
        for (f, _) in &e.extras {
            sv.flags.insert(f.clone());
        }
        let n = crate::epilogue::pages(&story, Some(i), &sv).len();
        for p in 0..=n {
            clear(&mut c);
            crate::epilogue::draw(&mut c, &story, Some(i), &sv, p, 99.0);
            a.check(&format!("end_{}_{p}", e.id), &c);
        }
    }
    assert!(a.shots > 50);
    a.problems.dedup();
    assert!(
        a.problems.is_empty(),
        "{} layout problems:\n{}",
        a.problems.len(),
        a.problems.join("\n")
    );
}

/// Fast preview of the art alone: `PHOSPHOR_GALLERY=/tmp/art cargo test -p phosphor art_preview`.
#[test]
fn art_preview() {
    use crate::art::*;
    use crate::kit::Rect;
    let mut a = Audit::new("art_");
    let mut c = rec();
    c.clear(crate::palette::BLACK);
    lighthouse(&mut c, 40, 150, 90, 0.4);
    station(
        &mut c,
        (100, 10),
        Cut {
            build: 1.0,
            time: 1.0,
            sweep: 0.6,
            docked: true,
            relay_warm: false,
        },
    );
    station(
        &mut c,
        (210, 10),
        Cut {
            build: 0.55,
            time: 1.0,
            sweep: 0.6,
            docked: true,
            relay_warm: false,
        },
    );
    let whos = [
        Who::Varga,
        Who::Anselm,
        Who::Dez,
        Who::Mara,
        Who::Hale,
        Who::Orrin,
        Who::Kestrel,
        Who::Ch9,
        Who::Dish,
        Who::Ring,
        Who::Vesper,
    ];
    for (i, w) in whos.iter().enumerate() {
        portrait(
            &mut c,
            100 + (i as i32 % 6) * 24,
            110 + (i as i32 / 6) * 24,
            *w,
            0.5,
        );
    }
    a.check("sheet1", &c);
    let mut c = rec();
    for (i, id) in ["home", "clearwater", "next_keeper", "long_light"]
        .iter()
        .enumerate()
    {
        vignette(&mut c, Rect::new(16, 4 + i as i32 * 48, 288, 40), id, 1.3);
    }
    a.check("sheet2", &c);
}

/// `PHOSPHOR_GALLERY=/tmp/crit cargo test -p phosphor critters_preview`
#[test]
fn critters_preview() {
    use crate::kit::Rect;
    let mut a = Audit::new("crit_");
    for (i, cam) in [2usize, 0, 1].iter().enumerate() {
        let mut c = rec();
        c.clear(crate::palette::BLACK);
        for stage in 0..=3u8 {
            let r = Rect::new(4 + (stage as i32 % 2) * 156, 4 + (stage as i32 / 2) * 96, 150, 90);
            crate::station::preview_cam(&mut c, r, *cam, stage, 0.37);
        }
        a.check(&format!("cams{i}"), &c);
    }
}

#[test]
fn desk_preview() {
    let mut a = Audit::new("desk_");
    for (n, tension, purr) in [("calm", 0.0f32, 0.0f32), ("dread", 0.9, 0.0), ("purr", 0.2, 3.0)] {
        let mut c = rec();
        let console = rec();
        let v = crate::desk::View {
            time: 2.3,
            sweep: 0.5,
            pulse: 0.0,
            tension,
            waiting: 0,
            home: 2,
            lost: 0,
            purr,
            questions: 0,
            guide_note: false,
            console: &console,
        };
        crate::desk::draw(&mut c, &v, 0.0);
        a.check(n, &c);
    }
}

/// Every lesson panel: `PHOSPHOR_GALLERY=/tmp/coach cargo test -p phosphor coach_gallery`.
#[test]
fn coach_gallery() {
    let story = Story::builtin();
    let mut a = Audit::new("coach_");
    // Night 1 guide stages.
    let mut s = Shift::new(0, 3, &Save::default(), &story);
    s.record_text();
    s.tab = Tab::Nav;
    for (name, g) in [
        ("plot", Guide::Plot),
        ("home", Guide::Home),
        ("rocks", Guide::Second),
        ("pulse", Guide::Pulse),
    ] {
        s.guide = g;
        s.log.tick(30.0);
        let mut out = rec();
        s.render(&mut out, &story);
        a.check(name, s.console_canvas());
    }
    // The three tab lessons.
    let mut s = Shift::new(3, 3, &Save::default(), &story);
    s.record_text();
    s.guide = Guide::Off;
    let key = story.targets.keys().next().unwrap().clone();
    s.survey.add(&key, &story);
    for (n, t) in [("dish_nav", Tab::Nav), ("dish_survey", Tab::Survey)] {
        s.tab = t;
        s.log.tick(30.0);
        let mut out = rec();
        s.render(&mut out, &story);
        a.check(n, s.console_canvas());
    }
    s.survey.entries.iter_mut().for_each(|e| e.done = true);
    s.station.tripped[0] = true;
    for t in [Tab::Nav, Tab::Station] {
        s.tab = t;
        s.log.tick(30.0);
        let mut out = rec();
        s.render(&mut out, &story);
        a.check(&format!("breaker_{}", t.label().to_lowercase()), s.console_canvas());
    }
    assert!(a.problems.is_empty(), "{}", a.problems.join("\n"));
}

#[test]
fn note_preview() {
    let mut a = Audit::new("note_");
    let mut c = rec();
    let console = rec();
    let v = crate::desk::View { time: 1.0, sweep: 0.5, pulse: 0.0, tension: 0.0, waiting: 0, home: 0, lost: 0, purr: 0.0, questions: 0, guide_note: true, console: &console };
    crate::desk::draw(&mut c, &v, 0.0);
    a.check("desk", &c);
}
