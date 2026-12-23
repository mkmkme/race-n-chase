use std::{
    num::NonZero,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use race_n_chase::sound::Sound;
use rodio::{
    ChannelCount, DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, Player, Sample, Source,
};
use thiserror::Error;

use super::random_below;

/// How loud a sound is at most. Several at once have to fit into 1.
const VOLUME: f32 = 0.5;
/// How much faster or slower a shot may sound, as measured in a recording of the
/// original game.
const PITCH_VARIATION: f32 = 0.125;
/// From how far away a sound can be heard, in blocks. A guess: it is a bit further
/// than the camera above a pedestrian sees.
const HEARING_DISTANCE: f32 = 10.0;
/// How long the output stays open after the last sound. It uses the CPU even while
/// it is silent, but the first sound after opening it comes late.
const LINGERING_TIME: Duration = Duration::from_secs(10);

#[derive(Debug, Error)]
pub enum SoundsError {
    #[error("The city has no sound {0}")]
    MissingSound(usize),
    #[error("Sound {0} has no samples per second")]
    InvalidSampleRate(usize),
}

#[derive(Clone, Copy, Debug)]
pub enum Effect {
    Gun,
    MachineGun,
    Flamethrower,
    RocketLauncher,
    BulletHitsCar,
    CarFire,
}

impl Effect {
    /// In the order of their declaration.
    const ALL: [Self; 6] = [
        Self::Gun,
        Self::MachineGun,
        Self::Flamethrower,
        Self::RocketLauncher,
        Self::BulletHitsCar,
        Self::CarFire,
    ];

    /// Which of the city's sounds it is.
    fn index(self) -> usize {
        match self {
            Self::Gun => 33,
            Self::MachineGun => 34,
            Self::Flamethrower => 35,
            Self::RocketLauncher => 36,
            Self::BulletHitsCar => 43,
            Self::CarFire => 75,
        }
    }

    /// Whether it goes on for as long as it is asked for.
    fn is_continuous(self) -> bool {
        matches!(self, Self::CarFire)
    }

    /// How fast to play it this time. Only shots differ from each other.
    fn pitch(self) -> f32 {
        match self {
            Self::Gun | Self::MachineGun | Self::Flamethrower | Self::RocketLauncher => {
                random_pitch()
            }
            Self::BulletHitsCar | Self::CarFire => 1.0,
        }
    }

    /// How loud it is right next to who hears it, from 0 to 1.
    fn loudness(self) -> f32 {
        match self {
            // About half as loud as a hit in a recording of the original game.
            Self::CarFire => 0.5,
            _ => 1.0,
        }
    }
}

/// A sound that plays once.
#[derive(Clone)]
struct Clip {
    samples: Arc<[u8]>,
    sample_rate: NonZero<u32>,
    position: usize,
}

impl Clip {
    fn new(sounds: &[Sound], index: usize) -> Result<Self, SoundsError> {
        let sound = sounds.get(index).ok_or(SoundsError::MissingSound(index))?;
        Ok(Self {
            samples: sound.samples.as_slice().into(),
            sample_rate: NonZero::new(sound.sample_rate)
                .ok_or(SoundsError::InvalidSampleRate(index))?,
            position: 0,
        })
    }

    fn duration(&self) -> Duration {
        Duration::from_secs(self.samples.len() as u64) / self.sample_rate.get()
    }
}

impl Iterator for Clip {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let sample = *self.samples.get(self.position)?;
        self.position += 1;
        Some((f32::from(sample) - 128.0) / 128.0 * VOLUME)
    }
}

impl Source for Clip {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::MIN
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(self.duration())
    }
}

/// The sounds that the viewer plays. The others of the city are not kept.
pub struct EffectClips(Vec<Clip>);

impl EffectClips {
    pub fn new(sounds: &[Sound]) -> Result<Self, SoundsError> {
        let clips = Effect::ALL.map(|effect| Clip::new(sounds, effect.index()));
        Ok(Self(clips.into_iter().collect::<Result<_, _>>()?))
    }

    fn get(&self, effect: Effect) -> &Clip {
        &self.0[effect as usize]
    }
}

struct Request {
    effect: Effect,
    /// From 0 to 1.
    loudness: f32,
}

/// Plays sounds on a thread of its own, because opening and closing the output
/// takes several frames.
pub struct SoundPlayer(Sender<Request>);

impl SoundPlayer {
    pub fn new(clips: EffectClips) -> Self {
        let (sender, requests) = mpsc::channel();
        thread::spawn(move || {
            if let Err(error) = play_effects(&requests, &clips) {
                warn!("cannot play sounds: {error}");
            }
        });
        Self(sender)
    }

    /// `distance` is how far away it is from who hears it, in blocks. A continuous
    /// sound has to be played in each frame while it lasts.
    pub fn play(&self, effect: Effect, distance: f32) {
        let loudness = effect.loudness() * (1.0 - distance / HEARING_DISTANCE);
        if loudness > 0.0 {
            // Without an output nobody listens, which has been logged.
            let _ = self.0.send(Request { effect, loudness });
        }
    }
}

/// Play what comes in until the sender is gone. An effect that still plays starts
/// anew, as in the original game, unless it is continuous.
fn play_effects(requests: &Receiver<Request>, clips: &EffectClips) -> Result<(), DeviceSinkError> {
    while let Ok(first) = requests.recv() {
        let output = open_output()?;
        // Dropping a player stops its sound.
        let mut players: [Option<Player>; Effect::ALL.len()] = Effect::ALL.map(|_| None);
        let mut next = Ok(first);
        let mut closing_time = Instant::now();
        while let Ok(Request { effect, loudness }) = next {
            let clip = clips.get(effect);
            closing_time = closing_time.max(Instant::now() + clip.duration() + LINGERING_TIME);
            match &players[effect as usize] {
                Some(player) if effect.is_continuous() => {
                    player.set_volume(loudness);
                    // Have the next round ready before this one ends.
                    if player.len() < 2 {
                        player.append(clip.clone());
                    }
                }
                _ => {
                    let (player, sound) = Player::new();
                    player.append(clip.clone().speed(effect.pitch()));
                    player.set_volume(loudness);
                    output.mixer().add(sound);
                    players[effect as usize] = Some(player);
                }
            }
            next = requests.recv_timeout(closing_time.saturating_duration_since(Instant::now()));
        }
    }
    Ok(())
}

/// Different each time.
fn random_pitch() -> f32 {
    const STEPS: usize = 1000;
    let variation = random_below(STEPS + 1) as f32 / STEPS as f32 * 2.0 - 1.0;
    1.0 + variation * PITCH_VARIATION
}

fn open_output() -> Result<MixerDeviceSink, DeviceSinkError> {
    let mut output = DeviceSinkBuilder::from_default_device()?
        .with_error_callback(|error| warn!("sound output: {error}"))
        .open_sink_or_fallback()?;
    output.log_on_drop(false);
    Ok(output)
}
