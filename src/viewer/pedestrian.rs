use std::{f32::consts::PI, iter, mem};

use glam::Vec3;
use log::debug;
use miniquad::KeyCode;
use race_n_chase::{
    map::Map,
    style::{SpriteType, Style, StyleError},
};

use super::{
    blood,
    bullet::{self, Bullet},
    fire::Fire,
    obstacles,
    parked_car::ParkedCar,
    random_rotation,
    sounds::Effect,
    sprite_painter::SpriteSet,
    stroll::Stroll,
};

/// How many sprites a step to the left and one to the right take. OpenGTA leaves
/// out the last one, although the second half mirrors the first.
const FRAMES_PER_CYCLE: u16 = 8;
/// The pedestrian sprites of somebody who falls after a hit in the front, then of
/// somebody who stumbles and rolls over after one in the back, then of somebody lying.
/// This is what the original game shows; OpenGTA goes from 45 to the last one.
const FALLING: [u16; 5] = [38, 39, 14, 41, 42];
/// Which of these sprites show a fall after a hit in the front, and for how many
/// seconds each, as measured in a recording of the original game.
const FALL_FROM_FRONT: [(usize, f32); 2] = [(0, 5.0 * GAME_STEP), (1, 2.0 * GAME_STEP)];
/// The same after a hit in the back.
const FALL_FROM_BACK: [(usize, f32); 2] = [(2, 5.0 * GAME_STEP), (3, 4.0 * GAME_STEP)];
/// How fast somebody hit in the back stumbles on while they fall, in blocks per
/// second, as measured in the same recording.
const STUMBLING_SPEED: f32 = 0.8;
/// How long it takes until somebody who was punched is up again, in seconds, as
/// measured in a recording of the original game.
const KNOCKDOWN_TIME: f32 = 2.3;
/// The pedestrian sprites of somebody who stands and punches.
const PUNCHING: [u16; 6] = [50, 51, 52, 53, 54, 55];
/// The first sprite of the cycle of somebody who runs and punches.
const RUNNING_PUNCH: u16 = 181;
/// How long somebody on fire lives, in seconds. About as long as in the original game.
const BURNING_TIME: f32 = 3.0;
/// How many sprites are shown per second, as in OpenGTA.
const ANIMATION_SPEED: f32 = 7.0;
/// How many sprites are shown per second of people who stroll, as measured in a
/// recording of the original game.
const STROLLING_ANIMATION_SPEED: f32 = 10.0;
/// Half of how much room pedestrians take up next to and above each other, in
/// blocks, as in OpenGTA.
pub const EXTENT: Vec3 = Vec3::new(0.1, 0.25, 0.1);
/// How far pedestrians are above the ground, in blocks, as in OpenGTA.
pub const ELEVATION: f32 = 0.1;
/// How far above a pedestrian the ground can be, in blocks. In a long frame, a
/// step at the top of a slope can end below the bridge that the slope leads to.
const STEP_UP: f32 = 0.1;
/// How far down pedestrians step without falling, in blocks, as in OpenGTA.
const STEP_DOWN: f32 = 0.2;
/// How fast a fall gets faster, in blocks per second squared. In OpenGTA this
/// depends on the frame rate: at 60 fps it is the same.
const GRAVITY: f32 = 30.0;
/// In blocks per second, as in OpenGTA.
const WALKING_SPEED: f32 = 1.0;
/// In blocks per second, as measured in a recording of the original game.
const STROLLING_SPEED: f32 = 0.63;
/// In blocks per second, as in OpenGTA.
const RUNNING_SPEED: f32 = 1.5;
/// In blocks per second, as in OpenGTA.
const ARMED_RUNNING_SPEED: f32 = 2.0;
/// How long the original game takes for a step, in seconds, as measured in a
/// recording. All weapons shoot in time with it.
const GAME_STEP: f32 = 0.043;
/// How long a punch takes, in seconds, as measured in a recording of the original game.
const PUNCH_TIME: f32 = 12.0 * GAME_STEP;
/// How far the fist gets from the middle of the body, in blocks: as far as in the
/// sprite with the longest arm.
const PUNCH_REACH: f32 = 0.25;
/// In radians per second, as in OpenGTA.
const TURNING_SPEED: f32 = 200.0_f32.to_radians();
/// How close shots and explosions have to be to scare people, in blocks. Chosen by eye.
const FRIGHT_DISTANCE: f32 = 5.0;
/// How long people run away after the last bang or a punch, in seconds. Chosen by eye.
const FRIGHT_TIME: f32 = 5.0;
/// How far the danger has to move for people to look for another way, in blocks.
/// Chosen by eye.
const SAME_DANGER_DISTANCE: f32 = 0.5;
/// How far people can still have to turn while they stroll on, in radians.
const LARGEST_TURN: f32 = 60.0_f32.to_radians();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walk {
    Forwards,
    Backwards,
}

impl Walk {
    fn for_key(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::I => Some(Self::Forwards),
            KeyCode::K => Some(Self::Backwards),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Left,
    Right,
}

impl Turn {
    fn for_key(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::J => Some(Self::Left),
            KeyCode::L => Some(Self::Right),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Weapon {
    None,
    Gun,
    MachineGun,
    Flamethrower,
    RocketLauncher,
}

impl Weapon {
    /// In the order of their numbers.
    const ALL: [Self; 5] = [
        Self::None,
        Self::Gun,
        Self::MachineGun,
        Self::Flamethrower,
        Self::RocketLauncher,
    ];

    fn for_key(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::Key0 => Some(Self::None),
            KeyCode::Key1 => Some(Self::Gun),
            KeyCode::Key2 => Some(Self::MachineGun),
            KeyCode::Key3 => Some(Self::Flamethrower),
            KeyCode::Key4 => Some(Self::RocketLauncher),
            _ => None,
        }
    }

    /// How long it takes until it can shoot again, in seconds, if it can at all.
    fn reload_time(self) -> Option<f32> {
        match self {
            Self::None => None,
            Self::MachineGun | Self::Flamethrower => Some(GAME_STEP),
            Self::Gun => Some(10.0 * GAME_STEP),
            Self::RocketLauncher => Some(20.0 * GAME_STEP),
        }
    }

    /// What a shot sounds like, if it can shoot at all.
    fn shot_effect(self) -> Option<Effect> {
        match self {
            Self::None => None,
            Self::Gun => Some(Effect::Gun),
            Self::MachineGun => Some(Effect::MachineGun),
            Self::Flamethrower => Some(Effect::Flamethrower),
            Self::RocketLauncher => Some(Effect::RocketLauncher),
        }
    }

    fn poses(self) -> Poses {
        let (standing, walking, running) = match self {
            Self::None => (98, 0, 8),
            Self::Gun => (89, 99, 107),
            Self::MachineGun => (152, 136, 144),
            Self::Flamethrower => (134, 118, 126),
            Self::RocketLauncher => (170, 154, 162),
        };
        Poses {
            standing,
            walking,
            running,
        }
    }
}

/// The pedestrian sprites of somebody who holds one of the weapons.
struct Poses {
    standing: u16,
    /// The first sprite of a cycle.
    walking: u16,
    /// The first sprite of a cycle.
    running: u16,
}

impl Poses {
    const COUNT: usize = 1 + 2 * FRAMES_PER_CYCLE as usize;

    /// All sprites: standing first, then walking, then running.
    fn sprites(&self) -> impl Iterator<Item = u16> + Clone {
        let cycle = |first| first..first + FRAMES_PER_CYCLE;
        iter::once(self.standing)
            .chain(cycle(self.walking))
            .chain(cycle(self.running))
    }
}

#[derive(Clone, Copy)]
pub struct Shot {
    /// How many seconds it was ago.
    pub ago: f32,
    /// Where the bullet flew, with a length of 1.
    pub direction: Vec3,
    /// Where they were when it hit them, in blocks.
    pub position: Vec3,
    /// Whether it was a flame, which draws no blood.
    pub is_flame: bool,
}

/// A punch that knocked somebody down.
#[derive(Clone, Copy)]
struct Knockdown {
    /// How many seconds it was ago.
    ago: f32,
    /// Where the fist went, with a length of 1.
    direction: Vec3,
}

/// What somebody runs away from.
struct Fright {
    /// In blocks.
    danger: Vec3,
    /// How far they were from it when they started to run, in blocks. They get no closer.
    clearance: f32,
    /// For how many more seconds they run.
    time_left: f32,
}

pub struct Pedestrian {
    /// In blocks: x goes east, y up and z south.
    pub position: Vec3,
    /// Counterclockwise from south, as seen from above, in radians.
    pub rotation: f32,
    walk: Option<Walk>,
    turn: Option<Turn>,
    /// Whether they run when they go forwards. Nobody runs backwards.
    runs: bool,
    /// Where they walk by themselves.
    stroll: Option<Stroll>,
    /// Why they run instead.
    fright: Option<Fright>,
    /// Whether they stand still as they have nowhere to go.
    waits: bool,
    weapon: Weapon,
    shoots: bool,
    /// How many seconds they cannot shoot for. Below zero, it is how long they could
    /// have shot already, up to a frame.
    reload_time: f32,
    /// How many seconds their punch still takes. Below zero, it is how long ago they
    /// could have punched again, up to a frame.
    punch_time: f32,
    /// Whether their punch can still hit somebody.
    punch_is_pending: bool,
    /// Which of the outfits of [`load_sprites`] they wear.
    pub outfit: usize,
    /// For how many seconds they have walked or run without standing still. Walking
    /// backwards takes time off again.
    walked: f32,
    /// In blocks per second, while they fall.
    fall_speed: Option<f32>,
    /// The punch they have not got up from yet.
    knockdown: Option<Knockdown>,
    /// The shot that killed them. One is enough.
    shot: Option<Shot>,
    /// Where drops of their blood landed, in blocks.
    pub drops: Vec<Vec3>,
    /// Burns on them until they die, and then on the body for a while.
    pub fire: Option<Fire>,
}

impl Pedestrian {
    /// Stands on the ground below `position`.
    pub fn below(position: Vec3, map: &Map, outfit: usize) -> Self {
        Self {
            position: position.with_y(standing_height(position, map)),
            rotation: 0.0,
            walk: None,
            turn: None,
            runs: false,
            stroll: None,
            fright: None,
            waits: false,
            weapon: Weapon::None,
            shoots: false,
            reload_time: 0.0,
            punch_time: 0.0,
            punch_is_pending: false,
            outfit,
            walked: 0.0,
            fall_speed: None,
            knockdown: None,
            shot: None,
            drops: Vec::new(),
            fire: None,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.shot.is_none()
    }

    /// The shot that killed them, if there was one.
    pub fn shot(&self) -> Option<Shot> {
        self.shot
    }

    /// For how many seconds they have been dead and not falling any more. That starts
    /// after the shot, even if they were down already.
    pub fn time_lying(&self) -> Option<f32> {
        let shot = self.shot?;
        let falling_time = if self.knockdown.is_some() {
            0.0
        } else {
            self.fall(shot.direction).iter().map(|(_, time)| time).sum()
        };
        (shot.ago > falling_time).then_some(shot.ago - falling_time)
    }

    /// Whether they take up the room at `position`.
    pub fn is_at(&self, position: Vec3) -> bool {
        (position - self.position).abs().cmplt(EXTENT).all()
    }

    /// `direction` is where the bullet flies, with a length of 1.
    pub fn kill(&mut self, direction: Vec3) {
        self.shot = Some(Shot {
            ago: 0.0,
            direction,
            position: self.position,
            is_flame: false,
        });
        self.drops.push(self.position);
    }

    /// The same as [`Self::kill`], but the body burns.
    pub fn kill_and_burn(&mut self, direction: Vec3) {
        self.kill(direction);
        self.fire.get_or_insert_with(Fire::on_person);
    }

    /// Set them on fire, which kills them after a while. Until then they run where
    /// `direction` points.
    pub fn ignite(&mut self, direction: Vec3) {
        if self.fire.is_some() {
            return;
        }
        self.fire = Some(Fire::on_person());
        self.knockdown = None;
        self.rotation = direction.x.atan2(direction.z);
        self.walk = Some(Walk::Forwards);
        self.runs = true;
    }

    pub fn key_down(&mut self, key: KeyCode, repeat: bool) {
        if matches!(key, KeyCode::LeftShift | KeyCode::RightShift) && !repeat {
            self.runs = !self.runs;
        }
        self.walk = Walk::for_key(key).or(self.walk);
        self.turn = Turn::for_key(key).or(self.turn);
        self.weapon = Weapon::for_key(key).unwrap_or(self.weapon);
        self.shoots |= is_trigger(key);
    }

    /// Releasing a key does not stop what another one has started since.
    pub fn key_up(&mut self, key: KeyCode) {
        if self.walk == Walk::for_key(key) {
            self.walk = None;
        }
        if self.turn == Turn::for_key(key) {
            self.turn = None;
        }
        self.shoots &= !is_trigger(key);
    }

    /// Let them run away from a shot or an explosion at `danger` if it is close.
    pub fn hear_bang(&mut self, danger: Vec3, map: &Map, cars: &[ParkedCar]) {
        if !self.is_on_their_feet() || self.position.distance(danger) > FRIGHT_DISTANCE {
            return;
        }
        match &mut self.fright {
            Some(fright) if fright.danger.distance(danger) < SAME_DANGER_DISTANCE => {
                fright.time_left = FRIGHT_TIME;
            }
            // It may be ahead of them now, so do not run on.
            _ => self.run_from(danger, map, cars),
        }
    }

    /// Start to run away from `danger`.
    fn run_from(&mut self, danger: Vec3, map: &Map, cars: &[ParkedCar]) {
        // Never towards it, even if that is the only way out.
        let clearance = self.position.distance(danger);
        debug!(
            "somebody at {:.2} runs away from {danger:.2}",
            self.position
        );
        // Do not walk on to where they were going first.
        self.stroll = Stroll::start(map, self.position);
        if let Some(stroll) = &mut self.stroll {
            stroll.flee(map, cars, self.position, danger, clearance);
        }
        self.fright = Some(Fright {
            danger,
            clearance,
            time_left: FRIGHT_TIME,
        });
    }

    /// Turn and walk along the pavement for some seconds without any keys, or to it, or
    /// run away. Where there is no way to go, they stand still.
    pub fn stroll(&mut self, seconds: f32, map: &Map, cars: &[ParkedCar]) {
        if !self.is_on_their_feet() {
            return;
        }
        self.walk = None;
        if let Some(fright) = &mut self.fright {
            fright.time_left -= seconds;
        }
        let is_over = |fright: &mut Fright| fright.time_left <= 0.0;
        if self.fright.take_if(is_over).is_some() {
            debug!("somebody at {:.2} calms down", self.position);
        }
        self.runs = self.fright.is_some();
        if self.stroll.is_none() {
            self.stroll = Stroll::start(map, self.position);
        }
        let position = self.position;
        let next = self.stroll.as_mut().and_then(|stroll| {
            stroll.next_position(map, cars, position).or_else(|| {
                match &self.fright {
                    Some(fright) => {
                        stroll.flee(map, cars, position, fright.danger, fright.clearance);
                    }
                    None => stroll.go_on(map, cars, position),
                }
                stroll.next_position(map, cars, position)
            })
        });
        let waited = mem::replace(&mut self.waits, next.is_none());
        if self.waits && !waited {
            let reason = match self.fright {
                Some(_) => "can get no further away",
                None => "finds no way to go",
            };
            debug!("somebody at {position:.2} {reason}");
        }
        let Some(next) = next else {
            return;
        };
        let way = next - self.position;
        let turn = (way.x.atan2(way.z) - self.rotation + PI).rem_euclid(2.0 * PI) - PI;
        let largest = seconds * TURNING_SPEED;
        self.rotation += turn.clamp(-largest, largest);
        if turn.abs() < LARGEST_TURN {
            self.walk = Some(Walk::Forwards);
        }
    }

    pub fn stop(&mut self) {
        self.walk = None;
        self.turn = None;
        self.shoots = false;
    }

    /// Shoot if they are about to and can. The bullet is for the caller to move.
    pub fn shoot(&mut self) -> Option<Bullet> {
        if !self.shoots || self.reload_time > 0.0 {
            return None;
        }
        // Take off what the last frame was too long, or the machine gun gets slower.
        self.reload_time += self.weapon.reload_time()?;
        let kind = match self.weapon {
            Weapon::RocketLauncher => bullet::Kind::Rocket,
            Weapon::Flamethrower => bullet::Kind::Flame,
            Weapon::None | Weapon::Gun | Weapon::MachineGun => bullet::Kind::Bullet,
        };
        Some(Bullet::new(kind, self.position, self.rotation))
    }

    /// Knock down the nearest one of `people` in front of them once their arm is out.
    /// Returns whether there was anybody.
    pub fn land_punch(&mut self, people: &mut [Self]) -> bool {
        if !self.punch_is_pending || self.punch_time > PUNCH_TIME / 2.0 {
            return false;
        }
        self.punch_is_pending = false;
        let nearest = people
            .iter_mut()
            .filter(|person| person.is_on_their_feet() && self.can_punch(person))
            .min_by(|a, b| {
                let distance = |person: &Self| person.position.distance(self.position);
                distance(a).total_cmp(&distance(b))
            });
        let Some(person) = nearest else {
            return false;
        };
        person.knockdown = Some(Knockdown {
            ago: 0.0,
            direction: self.heading(),
        });
        true
    }

    /// Whether it takes few frames to show what they do: they walk along the pavement
    /// and nothing has happened to them, or only their blood still moves.
    pub fn is_calm(&self) -> bool {
        (self.stroll.is_some() && self.is_on_their_feet())
            || (self.is_bleeding() && self.fire.is_none() && self.fall_speed.is_none())
    }

    /// Whether they lie there and the blood under them still changes.
    fn is_bleeding(&self) -> bool {
        self.shot.is_some_and(|shot| !shot.is_flame)
            && self
                .time_lying()
                .is_some_and(|time| time < blood::BLEEDING_TIME)
    }

    /// Whether they are alive and neither knocked down nor on fire.
    fn is_on_their_feet(&self) -> bool {
        self.is_alive() && self.knockdown.is_none() && self.fire.is_none()
    }

    /// Whether `person` takes up any room between them and the end of their arm.
    fn can_punch(&self, person: &Self) -> bool {
        let away = person.position - self.position;
        let ahead = away.dot(self.heading()).clamp(0.0, PUNCH_REACH);
        person.is_at(self.position + self.heading() * ahead)
    }

    /// What a shot of their weapon sounds like, if they have one.
    pub fn shot_effect(&self) -> Option<Effect> {
        self.weapon.shot_effect()
    }

    /// Walk, turn, fall, reload, punch and burn for some seconds, or lie there, or die.
    /// Returns whether there was any of that.
    pub fn advance(&mut self, seconds: f32, map: &Map, cars: &[ParkedCar]) -> bool {
        self.fire.take_if(|fire| !fire.advance(seconds));
        if let Some(shot) = &mut self.shot {
            shot.ago += seconds;
            let shot = *shot;
            if self.time_lying().is_none() {
                self.stumble(shot.direction, seconds, map, cars);
                self.drip();
            } else if self.fall_speed.is_none() {
                return self.fire.is_some() || self.is_bleeding();
            }
            self.follow_ground(seconds, map);
            return true;
        }
        if self
            .fire
            .as_ref()
            .is_some_and(|fire| fire.age() >= BURNING_TIME)
        {
            self.shot = Some(Shot {
                ago: 0.0,
                direction: self.heading(),
                position: self.position,
                is_flame: true,
            });
            return true;
        }
        if let Some(knockdown) = &mut self.knockdown {
            knockdown.ago += seconds;
            let Knockdown { ago, direction } = *knockdown;
            if ago >= KNOCKDOWN_TIME {
                self.knockdown = None;
                // The punch came from there.
                self.run_from(self.position - direction * PUNCH_REACH, map, cars);
            } else if self.falling_sprite(ago, direction) != FALLING.len() - 1 {
                self.stumble(direction, seconds, map, cars);
            }
            self.follow_ground(seconds, map);
            // Lying still counts too, or nobody would wait for them to get up.
            return true;
        }
        let angle = seconds * TURNING_SPEED;
        match self.turn {
            Some(Turn::Left) => self.rotation += angle,
            Some(Turn::Right) => self.rotation -= angle,
            None => {}
        }
        if let Some(walk) = self.walk {
            let forwards = match walk {
                Walk::Forwards => seconds,
                Walk::Backwards => -seconds,
            };
            self.walked += forwards;
            let speed = match (self.is_running(), self.weapon) {
                (false, _) if self.stroll.is_some() => STROLLING_SPEED,
                (false, _) => WALKING_SPEED,
                (true, Weapon::None) => RUNNING_SPEED,
                (true, _) => ARMED_RUNNING_SPEED,
            };
            // As in OpenGTA, they move their legs in the air but get nowhere.
            if self.fall_speed.is_none() {
                let step = self.heading() * forwards * speed;
                let position = obstacles::walk(map, cars, self.position, step);
                let is_stopped = position.distance(self.position) < step.length() / 2.0;
                self.position = position;
                if is_stopped && self.fire.is_some() {
                    self.rotation = random_rotation();
                } else if let Some(stroll) = self.stroll.as_mut().filter(|_| is_stopped) {
                    debug!("something stops somebody at {position:.2}");
                    stroll.turn_back();
                }
            }
        } else {
            self.walked = 0.0;
        }
        self.follow_ground(seconds, map);
        self.reload_time = (self.reload_time - seconds).max(-seconds);
        self.punch_time = (self.punch_time - seconds).max(-seconds);
        if self.shoots && self.weapon == Weapon::None && self.punch_time <= 0.0 {
            self.punch_time += PUNCH_TIME;
            self.punch_is_pending = true;
        }
        self.walk.is_some()
            || self.turn.is_some()
            || self.fall_speed.is_some()
            || self.reload_time > 0.0
            || self.punch_time > 0.0
            || self.fire.is_some()
    }

    /// Stumble on for some seconds after a hit in the back that went in `direction`.
    fn stumble(&mut self, direction: Vec3, seconds: f32, map: &Map, cars: &[ParkedCar]) {
        // Nobody gets anywhere in the air.
        if !self.is_hit_in_front(direction) && self.fall_speed.is_none() {
            let step = direction * seconds * STUMBLING_SPEED;
            self.position = obstacles::walk(map, cars, self.position, step);
        }
    }

    /// Leave more drops of blood on the ground if the last ones are far enough away.
    fn drip(&mut self) {
        let is_far = |drops: &Vec3| drops.distance(self.position) >= blood::DROPS_DISTANCE;
        if self.fall_speed.is_none() && self.drops.last().is_some_and(is_far) {
            self.drops.push(self.position);
        }
    }

    /// Stay on the ground, or fall for some seconds if it is too far below.
    fn follow_ground(&mut self, seconds: f32, map: &Map) {
        let standing_height = standing_height(self.position, map);
        if self.fall_speed.is_none() && self.position.y - standing_height <= STEP_DOWN {
            self.position.y = standing_height;
            return;
        }
        let speed_before = self.fall_speed.unwrap_or(0.0);
        let speed = speed_before + seconds * GRAVITY;
        self.position.y -= seconds * (speed_before + speed) / 2.0;
        if self.position.y > standing_height {
            self.fall_speed = Some(speed);
        } else {
            self.position.y = standing_height;
            self.fall_speed = None;
        }
    }

    /// Which of the [`FALLING`] sprites shows them after `shot`.
    fn dying_sprite(&self, shot: Shot) -> usize {
        if self.knockdown.is_some() {
            // They were down already.
            return FALLING.len() - 1;
        }
        self.falling_sprite(shot.ago, shot.direction)
    }

    /// Which of the [`FALLING`] sprites shows them some seconds after a hit that went
    /// in `direction`.
    fn falling_sprite(&self, ago: f32, direction: Vec3) -> usize {
        let mut end = 0.0;
        for (sprite, time) in self.fall(direction) {
            end += time;
            if ago < end {
                return sprite;
            }
        }
        FALLING.len() - 1
    }

    /// How they fall after a hit that went in `direction`.
    fn fall(&self, direction: Vec3) -> [(usize, f32); 2] {
        if self.is_hit_in_front(direction) {
            FALL_FROM_FRONT
        } else {
            FALL_FROM_BACK
        }
    }

    /// Whether a hit that went in `direction` came from where they look.
    fn is_hit_in_front(&self, direction: Vec3) -> bool {
        direction.dot(self.heading()) < 0.0
    }

    /// Which of the sprites of [`load_sprites`] shows what they do.
    pub fn sprite(&self) -> usize {
        if let Some(shot) = self.shot {
            return Weapon::ALL.len() * Poses::COUNT + self.dying_sprite(shot);
        }
        if let Some(Knockdown { ago, direction }) = self.knockdown {
            return Weapon::ALL.len() * Poses::COUNT + self.falling_sprite(ago, direction);
        }
        if self.punch_time > 0.0 {
            return Weapon::ALL.len() * Poses::COUNT + FALLING.len() + self.punching_sprite();
        }
        // As in the original game, the weapon only shows while they shoot. The time to
        // reload counts too, or a single shot would hardly show it.
        let weapon = if self.shoots || self.reload_time > 0.0 {
            self.weapon
        } else {
            Weapon::None
        };
        let standing = weapon as usize * Poses::COUNT;
        if self.walk.is_none() {
            return standing;
        }
        let frames = usize::from(FRAMES_PER_CYCLE);
        let first = standing + if self.is_running() { 1 + frames } else { 1 };
        first + self.walking_frame()
    }

    /// Which of the [`PUNCHING`] sprites shows their punch, or of the ones after them
    /// from [`RUNNING_PUNCH`] on. There are none for walking.
    fn punching_sprite(&self) -> usize {
        if self.walk.is_some() {
            return PUNCHING.len() + self.walking_frame();
        }
        let progress = 1.0 - self.punch_time / PUNCH_TIME;
        ((progress * PUNCHING.len() as f32) as usize).min(PUNCHING.len() - 1)
    }

    /// How far they are in a cycle of walking or running.
    fn walking_frame(&self) -> usize {
        let speed = if self.stroll.is_some() && !self.is_running() {
            STROLLING_ANIMATION_SPEED
        } else {
            ANIMATION_SPEED
        };
        let frame = (self.walked * speed).floor() as i32;
        frame.rem_euclid(FRAMES_PER_CYCLE.into()) as usize
    }

    fn is_running(&self) -> bool {
        self.runs && self.walk == Some(Walk::Forwards)
    }

    fn heading(&self) -> Vec3 {
        Vec3::new(self.rotation.sin(), 0.0, self.rotation.cos())
    }
}

fn is_trigger(key: KeyCode) -> bool {
    matches!(key, KeyCode::LeftControl | KeyCode::RightControl)
}

/// How high somebody is who stands on the ground below `position`.
pub fn standing_height(position: Vec3, map: &Map) -> f32 {
    map.ground_below(position.x, position.z, position.y + STEP_UP) + ELEVATION
}

/// How pedestrians look: the sprites of [`Poses::sprites`] for each weapon, then
/// [`FALLING`], [`PUNCHING`] and the cycle from [`RUNNING_PUNCH`] on, with a palette
/// for each outfit.
pub fn load_sprites(style: &Style) -> Result<SpriteSet, StyleError> {
    let numbers = Weapon::ALL
        .iter()
        .flat_map(|weapon| weapon.poses().sprites())
        .chain(FALLING)
        .chain(PUNCHING)
        .chain(RUNNING_PUNCH..RUNNING_PUNCH + FRAMES_PER_CYCLE);
    let any_sprite = style.sprite_numbers.reindex(0, SpriteType::Ped);
    let outfits = style
        .clothes
        .iter()
        .map(|&remap| style.sprite_palette(usize::from(any_sprite), Some(remap)))
        .collect::<Result<_, _>>()?;
    Ok(SpriteSet::numbered(style, SpriteType::Ped, numbers)?.with_palettes(outfits))
}
