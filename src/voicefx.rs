//! Voice effects for games, on the mic only: the last thing before its limiter. Pure arithmetic on
//! samples like `effects.rs`. The three that change how high the voice is do it with the mic's own
//! `Pitch`, set further than the slider goes (`VoiceEffect::cents`), so an effect never adds a second
//! shifter's delay. Everything here works on the sample at hand and adds no delay.

use crate::effects::PitchSettings;
use crate::eq::{Band, Eq, Kind, Preset};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceEffect {
    Robot,
    WalkieTalkie,
    PlushToy,
    Cartoon,
    Giant,
    Megaphone,
}

impl VoiceEffect {
    pub const ALL: [VoiceEffect; 6] = [VoiceEffect::Robot, VoiceEffect::WalkieTalkie, VoiceEffect::PlushToy, VoiceEffect::Cartoon, VoiceEffect::Giant, VoiceEffect::Megaphone];

    /// The names in `voice.ts`, for the tray and the notification.
    pub fn label(self) -> &'static str {
        match self {
            VoiceEffect::Robot => "Robot",
            VoiceEffect::WalkieTalkie => "Walkie-talkie",
            VoiceEffect::PlushToy => "Plush toy",
            VoiceEffect::Cartoon => "Cartoon",
            VoiceEffect::Giant => "Giant",
            VoiceEffect::Megaphone => "Megaphone",
        }
    }

    /// How far it shifts the voice, and how far that wobbles each way.
    fn cents(self) -> Option<(f32, f32)> {
        match self {
            VoiceEffect::PlushToy => Some((800.0, 0.0)),
            VoiceEffect::Cartoon => Some((400.0, 90.0)),
            VoiceEffect::Giant => Some((-600.0, 0.0)),
            _ => None,
        }
    }
}

const WOBBLE_HZ: f32 = 6.0;
const SMOOTH: f32 = 1.0 / 480.0; // on, off and from one to another fade over 10 ms
/// Louder than this is talking: what RNNoise leaves of a quiet room is far below it.
const TALKING: f32 = 0.01;

/// What an effect is made of, besides its own arithmetic in `Voice::shape`.
struct Tone {
    /// Before the effect, and after it: distortion makes highs that a small speaker doesn't have.
    before: Eq,
    after: Eq,
    level: f32,
}

pub struct Voice {
    rate: f32,
    /// What is heard, and what was asked for: one fades out before the other comes in.
    now: Option<VoiceEffect>,
    wanted: Option<VoiceEffect>,
    wet: f32,
    tone: Tone,
    /// Where the robot's hum, the cartoon's wobble and the radio's beep are in their wave, 0 to 1.
    phase: f32,
    wobble: f32,
    echo: Vec<f32>,
    at: usize,
    noise: u32,
    /// How loud the voice is, falling off slowly, and for how many samples it has been talking or, negative, quiet.
    level: f32,
    talked: i32,
    /// How many samples of the radio's end beep are left.
    beep: i32,
}

impl Voice {
    pub fn new(wanted: Option<VoiceEffect>, rate: f32) -> Voice {
        Voice { rate, now: None, wanted, wet: 0.0, tone: tone(None, rate), phase: 0.0, wobble: 0.0, echo: vec![0.0; (rate * 0.12) as usize], at: 0, noise: 0x9E37_79B9, level: 0.0, talked: 0, beep: 0 }
    }

    pub fn set(&mut self, wanted: Option<VoiceEffect>) {
        self.wanted = wanted;
    }

    /// The pitch for the next frame: the effect's while one that shifts is on,
    /// else the user's own.
    pub fn pitch(&mut self, own: PitchSettings, frame: usize) -> PitchSettings {
        let Some((cents, wobble)) = self.wanted.and_then(VoiceEffect::cents) else { return own };
        self.wobble = (self.wobble + WOBBLE_HZ * frame as f32 / self.rate).fract();
        PitchSettings { on: true, cents: cents + wobble * (TAU * self.wobble).sin() }
    }

    pub fn process(&mut self, voice: &mut [f32]) {
        for x in voice {
            if self.now != self.wanted && self.wet == 0.0 {
                self.now = self.wanted;
                self.tone = tone(self.now, self.rate);
                self.echo.fill(0.0);
                (self.phase, self.level, self.talked, self.beep) = (0.0, 0.0, 0, 0);
            }
            let Some(effect) = self.now else { return }; // off: the voice bit for bit
            self.wet = if self.now == self.wanted { (self.wet + SMOOTH).min(1.0) } else { (self.wet - SMOOTH).max(0.0) };
            let mut shaped = [*x * self.wet]; // eased in here too, or the echo would start with a step
            self.tone.before.process(&mut shaped);
            shaped[0] = self.shape(effect, shaped[0], *x);
            self.tone.after.process(&mut shaped);
            *x += self.wet * ((shaped[0] * self.tone.level).tanh() - *x);
        }
    }

    fn shape(&mut self, effect: VoiceEffect, x: f32, dry: f32) -> f32 {
        match effect {
            // Multiplied by a hum, which puts its own pitch over the voice's, through a short metal tube.
            VoiceEffect::Robot => {
                self.phase = (self.phase + 55.0 / self.rate).fract();
                let hum = x * (0.25 + 0.75 * (TAU * self.phase).sin());
                let y = hum + 0.6 * self.delayed(0.009);
                self.remember(y);
                y
            }
            VoiceEffect::Megaphone => {
                let y = (x * 6.0).tanh();
                let slap = self.delayed(0.085);
                self.remember(y);
                y + 0.22 * slap
            }
            VoiceEffect::WalkieTalkie => self.radio(x, dry),
            VoiceEffect::PlushToy | VoiceEffect::Cartoon => x,
            VoiceEffect::Giant => (x * 1.6).tanh(),
        }
    }

    /// Crackle under the voice while the button is held, and a beep once it is let go.
    fn radio(&mut self, x: f32, dry: f32) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let hiss = self.noise as f32 / u32::MAX as f32 - 0.5;
        self.level = dry.abs().max(self.level * (1.0 - 1.0 / (0.05 * self.rate)));
        let ms = |n: f32| (n * self.rate / 1000.0) as i32;
        if self.level > TALKING {
            (self.talked, self.beep) = (self.talked.max(0).saturating_add(1), 0);
        } else if self.talked > ms(300.0) {
            self.talked = -1; // a real sentence, not a click: the pause before the beep starts
        } else if self.talked < 0 {
            self.talked -= 1;
            if self.talked < -ms(350.0) {
                (self.talked, self.beep, self.phase) = (0, ms(140.0), 0.0);
            }
        } else {
            self.talked = 0;
        }
        if self.beep > 0 {
            self.beep -= 1;
            self.phase = (self.phase + 1150.0 / self.rate).fract();
            let edge = (self.beep.min(ms(140.0) - self.beep) as f32 / ms(5.0) as f32).min(1.0);
            return edge * (0.35 * (TAU * self.phase).sin() + 0.2 * hiss);
        }
        let held = self.talked != 0;
        (x * 7.0).tanh() + if held { 0.12 * hiss } else { 0.0 }
    }

    fn delayed(&self, seconds: f32) -> f32 {
        let n = self.echo.len();
        self.echo[(self.at + n - (seconds * self.rate) as usize) % n]
    }

    fn remember(&mut self, y: f32) {
        self.echo[self.at] = y;
        self.at = (self.at + 1) % self.echo.len();
    }
}

/// The levels keep each effect about as loud as the voice went in: `loudness` in the tests, and `micfile`'s EFFECT on speech.
fn tone(effect: Option<VoiceEffect>, rate: f32) -> Tone {
    let shelf = |kind, fc, gain_db| Band { kind, fc, gain_db, q: 0.9 };
    let peak = |fc, gain_db| Band { kind: Kind::Peak, fc, gain_db, q: 0.9 };
    // Two shelves of -24 dB on a side: the band of a small speaker.
    let band = |low, high| vec![shelf(Kind::LowShelf, low, -24.0), shelf(Kind::LowShelf, low, -24.0), shelf(Kind::HighShelf, high, -24.0), shelf(Kind::HighShelf, high, -24.0)];
    let (before, after, level) = match effect {
        None => (vec![], vec![], 1.0),
        Some(VoiceEffect::Robot) => (vec![shelf(Kind::LowShelf, 120.0, -12.0)], vec![peak(2200.0, 5.0)], 1.35),
        Some(VoiceEffect::WalkieTalkie) => (band(350.0, 2800.0), band(350.0, 2800.0), 0.42),
        Some(VoiceEffect::Megaphone) => (band(500.0, 4000.0), [band(450.0, 4500.0), vec![peak(1700.0, 6.0)]].concat(), 0.3),
        Some(VoiceEffect::PlushToy) => (vec![shelf(Kind::LowShelf, 250.0, -15.0)], vec![shelf(Kind::HighShelf, 3000.0, 4.0)], 1.05),
        Some(VoiceEffect::Cartoon) => (vec![shelf(Kind::LowShelf, 160.0, -12.0)], vec![peak(1500.0, 4.0)], 0.95),
        Some(VoiceEffect::Giant) => (vec![shelf(Kind::LowShelf, 180.0, 5.0)], vec![peak(2500.0, 4.0)], 0.6),
    };
    let eq = |bands| Eq::new(&Preset { preamp_db: 0.0, bands }, rate as f64, 1);
    Tone { before: eq(before), after: eq(after), level }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::Pitch;

    const RATE: usize = 48000;
    const FRAME: usize = 480;

    /// Vowels at `hz` with a breath of hiss, half a second on and half off, peaking at `peak`.
    fn talk(hz: f32, peak: f32, seconds: usize) -> Vec<f32> {
        let mut noise = 1u32;
        let mut v: Vec<f32> = (0..RATE * seconds)
            .map(|i| {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let t = i as f32 / RATE as f32;
                let swell = (TAU * t).sin().max(0.0).sqrt();
                swell * ((1..20).map(|h| (TAU * hz * h as f32 * t).sin() / h as f32).sum::<f32>() + 0.1 * (noise as f32 / u32::MAX as f32 - 0.5))
            })
            .collect();
        let most = crate::engine::peak_of(&v);
        v.iter_mut().for_each(|x| *x *= peak / most);
        v
    }

    /// The way the mic path runs them.
    fn through(effect: impl Fn(usize) -> Option<VoiceEffect>, input: &[f32]) -> Vec<f32> {
        let mut voice = Voice::new(effect(0), RATE as f32);
        let mut pitch = Pitch::new(&PitchSettings::default());
        let mut out = input.to_vec();
        for (i, frame) in out.chunks_exact_mut(FRAME).enumerate() {
            voice.set(effect(i));
            pitch.retune(&voice.pitch(PitchSettings::default(), FRAME));
            pitch.process(frame);
            voice.process(frame);
        }
        out
    }

    fn rms_db(s: &[f32]) -> f32 {
        10.0 * (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).max(1e-12).log10()
    }

    #[test]
    fn no_effect_is_bit_for_bit_the_same_voice() {
        let input = talk(120.0, 0.5, 1);
        assert_eq!(through(|_| None, &input), input);
    }

    #[test]
    fn loudness_stays_and_nothing_clips() {
        for effect in VoiceEffect::ALL {
            for (hz, peak) in [(90.0, 0.35), (210.0, 0.35), (120.0, 1.0), (120.0, 0.05)] {
                let input = talk(hz, peak, 3);
                let out = through(|_| Some(effect), &input);
                let most = crate::engine::peak_of(&out);
                let change = rms_db(&out) - rms_db(&input);
                println!("{effect:?} {hz} Hz at {peak}: {change:+.1} dB, peak {most:.2}");
                assert!(out.iter().all(|x| x.is_finite()) && most < 1.0, "{effect:?}: peak {most}");
                if peak == 0.35 {
                    assert!(change.abs() < 6.0, "{effect:?} at {hz} Hz: {change:+.1} dB");
                }
            }
        }
    }

    #[test]
    fn a_quiet_room_stays_quiet() {
        for effect in VoiceEffect::ALL {
            let mut input = talk(120.0, 0.35, 1);
            input.resize(RATE * 4, 0.0);
            let out = through(|_| Some(effect), &input);
            assert!(rms_db(&out[RATE * 3..]) < -70.0, "{effect:?}: {} dBFS of nothing", rms_db(&out[RATE * 3..]));
        }
    }

    #[test]
    fn the_radio_beeps_once_after_a_sentence_and_not_after_a_click() {
        let beeps = |talk_ms: usize| {
            let mut input: Vec<f32> = (0..48 * talk_ms).map(|i| 0.3 * (TAU * 200.0 * i as f32 / RATE as f32).sin()).collect();
            input.resize(48 * talk_ms + RATE * 2, 0.0);
            let out = through(|_| Some(VoiceEffect::WalkieTalkie), &input);
            let loud: Vec<bool> = out[48 * (talk_ms + 250)..].chunks(480).map(|c| rms_db(c) > -40.0).collect();
            loud.windows(2).filter(|w| w[1] && !w[0]).count()
        };
        assert_eq!((beeps(1000), beeps(40)), (1, 0));
    }

    #[test]
    fn switching_while_talking_does_not_click() {
        let input: Vec<f32> = (0..RATE * 2).map(|i| 0.3 * (TAU * 110.0 * i as f32 / RATE as f32).sin()).collect();
        let steepest = |s: &[f32]| s.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
        for effect in VoiceEffect::ALL {
            let steady = steepest(&through(|_| Some(effect), &input));
            let switched = steepest(&through(|i| (i / 13 % 2 == 0).then_some(effect), &input));
            assert!(switched < steady * 1.3 + 0.02, "{effect:?}: {switched} against {steady}");
        }
    }

    #[test]
    fn an_effect_takes_the_pitch_over_only_where_it_shifts() {
        let own = PitchSettings { on: true, cents: -50.0 };
        let mut v = Voice::new(Some(VoiceEffect::Robot), RATE as f32);
        assert_eq!(v.pitch(own, FRAME), own);
        v.set(Some(VoiceEffect::PlushToy));
        assert_eq!(v.pitch(own, FRAME).cents, 800.0);
        v.set(Some(VoiceEffect::Cartoon));
        let wobble: Vec<f32> = (0..100).map(|_| v.pitch(own, FRAME).cents).collect();
        assert!(wobble.iter().all(|c| (310.0..=490.0).contains(c)) && wobble.iter().any(|c| *c > 470.0) && wobble.iter().any(|c| *c < 330.0));
        v.set(None);
        assert_eq!(v.pitch(own, FRAME), own, "off gives the user's back");
    }
}
