//! Lucidity: how clearly you know you are dreaming. It replaces hearts.
//!
//! The meter runs 0..=1. A hit costs one "nerve unit" (1 / nerve_max of it),
//! so the old nerve numbers still mean the same thing; panic (foes close by,
//! nightmares, the dark) drains it, and noticing things (notes, landmarks,
//! looking at your hands) raises it, even past the calm level the dream lets
//! you settle at. High lucidity lets you bend the dream a little; at zero you
//! wake up, gently.

/// At or above this, the dream bends: you can step on air.
pub const POWER_AT: f32 = 0.8;
/// The level calm alone brings you back to.
pub const CALM_CAP: f32 = 0.7;
/// Looking at your hands takes this long, standing still.
pub const HANDS_SECS: f32 = 2.4;
/// ...and can be done again after this long.
pub const HANDS_COOLDOWN: f32 = 14.0;
/// What the clarity of noticing holds for before it starts to fade.
pub const HOLD_SECS: f32 = 12.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Lucid {
    /// 0..=1.
    pub v: f32,
    /// What the screen shows: eases toward `v`, quicker down than up.
    pub shown: f32,
    /// Seconds since something raised it.
    pub since_notice: f32,
    /// Seconds since something frightened you.
    pub since_panic: f32,
    /// Seconds the dreamer has stood still.
    pub still: f32,
    /// The hands gesture: 0 = idle, else how long it has been going.
    pub hands: f32,
    pub hands_cd: f32,
    pub hands_done: u32,
    /// The air step has been used since you last stood on something.
    pub air_used: bool,
    /// A bright ring on the screen when something was noticed (fades).
    pub ping: f32,
}

/// What the lucidity does to the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub saturation: f32,
    /// Blur radius in screen pixels.
    pub blur: f32,
    pub vignette: f32,
    /// How far the colours wander (0..1).
    pub drift: f32,
}

impl Lucid {
    pub fn new(v: f32) -> Lucid {
        let v = v.clamp(0.0, 1.0);
        Lucid { v, shown: v, since_notice: 0.0, since_panic: 99.0, still: 0.0, hands: 0.0, hands_cd: 0.0, hands_done: 0, air_used: false, ping: 0.0 }
    }

    pub fn is_zero(&self) -> bool {
        self.v <= 0.0001
    }

    /// Clear enough to bend the dream.
    pub fn power(&self) -> bool {
        self.v >= POWER_AT
    }

    /// Frightened: lose some.
    pub fn panic(&mut self, amount: f32) {
        self.v = (self.v - amount.max(0.0)).max(0.0);
        self.since_panic = 0.0;
        self.hands = 0.0;
    }

    /// Noticed something: gain some.
    pub fn notice(&mut self, amount: f32) {
        self.v = (self.v + amount.max(0.0)).min(1.0);
        self.since_notice = 0.0;
        self.ping = 1.0;
    }

    /// Eased back by calm or a mote, without counting as noticing.
    pub fn steady(&mut self, amount: f32) {
        self.v = (self.v + amount.max(0.0)).min(1.0);
    }

    /// One tick. `dread` is 0..=1 (how close the nearest threat is), `dark` a
    /// dream gone dark around you, `nightmare` whether this is one.
    pub fn tick(&mut self, dt: f32, moving: bool, dread: f32, dark: bool, nightmare: bool) {
        self.since_notice += dt;
        self.since_panic += dt;
        self.hands_cd = (self.hands_cd - dt).max(0.0);
        self.ping = (self.ping - dt * 1.6).max(0.0);
        self.still = if moving { 0.0 } else { self.still + dt };
        // Fear.
        let mut drain = dread.clamp(0.0, 1.0) * if nightmare { 0.03 } else { 0.012 };
        if dark {
            drain += 0.008;
        }
        if nightmare {
            drain += 0.004;
        }
        if drain > 0.0 {
            self.v = (self.v - drain * dt).max(0.0);
            self.since_panic = self.since_panic.min(0.5);
        }
        // Calm brings you back, slowly, up to the level calm allows.
        if drain <= 0.0 && self.since_panic > 3.0 && self.v < CALM_CAP {
            let rate = if self.still > 1.0 { 0.03 } else { 0.012 };
            self.v = (self.v + rate * dt).min(CALM_CAP);
        }
        // Clarity bought by noticing fades back to the calm level, after a while.
        if self.since_notice > HOLD_SECS && self.v > CALM_CAP {
            self.v = (self.v - 0.01 * dt).max(CALM_CAP);
        }
        // The picture follows: down fast, up slowly.
        let k = if self.v < self.shown { 5.0 } else { 1.6 };
        self.shown += (self.v - self.shown) * (1.0 - (-dt * k).exp());
    }

    /// Begin looking at your hands. Only possible standing still.
    pub fn start_hands(&mut self, moving: bool) -> bool {
        if moving || self.hands > 0.0 || self.hands_cd > 0.0 {
            return false;
        }
        self.hands = 0.001;
        true
    }

    /// Advance the gesture; true when it completes this tick.
    pub fn tick_hands(&mut self, dt: f32, moving: bool) -> bool {
        if self.hands <= 0.0 {
            return false;
        }
        if moving {
            self.hands = 0.0;
            self.hands_cd = 1.0;
            return false;
        }
        self.hands += dt;
        if self.hands >= HANDS_SECS {
            self.hands = 0.0;
            self.hands_cd = HANDS_COOLDOWN;
            self.hands_done += 1;
            self.notice(0.16);
            return true;
        }
        false
    }

    /// Fear as 0..=1: nothing above half lucidity, everything at zero.
    pub fn fear(&self) -> f32 {
        ((0.55 - self.shown) / 0.55).clamp(0.0, 1.0)
    }

    pub fn look(&self) -> Look {
        let f = self.fear();
        let boost = if self.shown >= POWER_AT { (self.shown - POWER_AT) / (1.0 - POWER_AT) } else { 0.0 };
        Look { saturation: (1.0 - 0.88 * f.powf(0.8) + 0.14 * boost).max(0.0), blur: 3.4 * f * f, vignette: 0.7 * f.sqrt(), drift: f }
    }
}

/// The nearest threat as 0..=1 (1 = touching), `reach` units out.
pub fn dread_of(distance: f32, reach: f32) -> f32 {
    (1.0 - distance / reach).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_lowers_and_noticing_raises() {
        let mut l = Lucid::new(0.6);
        l.panic(0.25);
        assert!((l.v - 0.35).abs() < 1e-5);
        l.notice(0.3);
        assert!((l.v - 0.65).abs() < 1e-5);
        l.notice(5.0);
        assert_eq!(l.v, 1.0);
        l.panic(9.0);
        assert!(l.is_zero());
    }

    #[test]
    fn calm_heals_only_up_to_the_calm_level() {
        let mut l = Lucid::new(0.2);
        for _ in 0..6000 {
            l.tick(0.05, true, 0.0, false, false);
        }
        assert!((l.v - CALM_CAP).abs() < 1e-4, "settled at {}", l.v);
        assert!(!l.power(), "calm alone is not lucid enough to bend anything");
    }

    #[test]
    fn noticed_clarity_fades_back_after_a_while() {
        let mut l = Lucid::new(0.7);
        l.notice(0.3);
        assert!(l.power());
        for _ in 0..(HOLD_SECS * 20.0) as i32 - 2 {
            l.tick(0.05, true, 0.0, false, false);
        }
        assert!(l.power(), "held for a while");
        for _ in 0..2000 {
            l.tick(0.05, true, 0.0, false, false);
        }
        assert!(!l.power());
        assert!((l.v - CALM_CAP).abs() < 1e-4);
    }

    #[test]
    fn dread_and_dark_drain_it_and_nightmares_drain_it_faster() {
        let mut calm = Lucid::new(0.7);
        let mut scared = Lucid::new(0.7);
        let mut night = Lucid::new(0.7);
        for _ in 0..100 {
            calm.tick(0.05, true, 0.0, false, false);
            scared.tick(0.05, true, 1.0, false, false);
            night.tick(0.05, true, 1.0, true, true);
        }
        assert!(scared.v < calm.v);
        assert!(night.v < scared.v);
    }

    #[test]
    fn looking_at_your_hands_needs_stillness_and_pays_once_per_cooldown() {
        let mut l = Lucid::new(0.5);
        assert!(!l.start_hands(true), "no, not while walking");
        assert!(l.start_hands(false));
        assert!(!l.start_hands(false), "already looking");
        let mut done = false;
        for _ in 0..(HANDS_SECS * 20.0) as i32 + 2 {
            done |= l.tick_hands(0.05, false);
        }
        assert!(done);
        assert!((l.v - 0.66).abs() < 1e-4);
        assert_eq!(l.hands_done, 1);
        assert!(!l.start_hands(false), "cooling down");
        for _ in 0..(HANDS_COOLDOWN * 20.0) as i32 + 2 {
            l.tick(0.05, true, 0.0, false, false);
        }
        assert!(l.start_hands(false));
    }

    #[test]
    fn walking_off_cancels_the_hands() {
        let mut l = Lucid::new(0.5);
        l.start_hands(false);
        l.tick_hands(0.5, false);
        assert!(!l.tick_hands(0.1, true));
        assert_eq!(l.hands, 0.0);
        assert_eq!(l.v, 0.5);
    }

    #[test]
    fn the_picture_greys_and_blurs_as_you_panic_and_glows_when_lucid() {
        let clear = Lucid::new(1.0).look();
        let mid = Lucid::new(0.6).look();
        let low = Lucid::new(0.1).look();
        let zero = Lucid::new(0.0).look();
        assert!(clear.saturation > 1.0, "lucid colour is a touch brighter");
        assert_eq!(mid.saturation, 1.0);
        assert!(low.saturation < 0.5);
        assert!(zero.saturation < 0.2);
        assert!(zero.blur > low.blur && low.blur > mid.blur);
        assert_eq!(mid.blur, 0.0);
        assert!(zero.vignette > low.vignette);
        assert!(zero.drift > low.drift);
    }

    #[test]
    fn the_shown_value_falls_faster_than_it_rises() {
        let mut down = Lucid::new(1.0);
        down.v = 0.0;
        let mut up = Lucid::new(0.0);
        up.v = 1.0;
        down.tick(0.1, true, 0.0, false, false);
        up.tick(0.1, true, 0.0, false, false);
        assert!(1.0 - down.shown > up.shown);
    }
}
