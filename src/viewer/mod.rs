use std::{
    hash::{BuildHasher, RandomState},
    thread,
    time::Duration,
};

use glam::Vec3;
use main_error::MainResult;
use miniquad::{
    date, window, Backend, EventHandler, KeyCode, KeyMods, MouseButton, PassAction,
    RenderingBackend,
};
use race_n_chase::map::Map;

mod blood;
mod bullet;
mod camera;
mod cash_counter;
mod cash_label;
mod city;
mod city_assets;
mod city_map;
mod city_mesh;
mod crowd;
mod digits;
mod explosion;
mod fire;
mod flame;
mod hud;
mod keys;
mod objects;
mod obstacles;
mod overlay;
mod parked_car;
mod pedestrian;
mod pedestrian_painter;
mod placed_objects;
mod quad_mesh;
mod road_arrows;
mod rocket;
mod score;
mod sounds;
mod sprite_atlas;
mod sprite_painter;
mod stroll;
mod tile_animations;
mod tile_atlas;

pub use self::keys::keys_help;
use self::{
    blood::BloodPainter,
    bullet::{Bullet, Outcome},
    camera::{Camera, Flight, Sight, View},
    cash_label::CashLabelPainter,
    city::City,
    city_assets::CityAssets,
    crowd::Crowd,
    explosion::{Explosion, ExplosionPainter},
    fire::FirePainter,
    flame::FlamePainter,
    hud::Hud,
    objects::{Objects, WHOLE_ATLAS},
    overlay::{Overlay, OverlayPainter, ARROWS, FILLS, OUTLINES},
    parked_car::{CarPainter, ParkedCar},
    pedestrian::Pedestrian,
    pedestrian_painter::PedestrianPainter,
    placed_objects::PlacedObjects,
    rocket::RocketPainter,
    score::{Deed, Score, ScorePainter},
    sounds::{Effect, SoundPlayer},
    tile_animations::TileAnimations,
};
use crate::{
    color::Color,
    geometry::Size,
    line::Lines,
    window::{mouse_position, viewer_config, viewport, ResizeRedraw},
};

/// The cities of the game, as their map files are named.
pub const CITIES: [&str; 3] = ["NYC", "SANB", "MIAMI"];
/// How high the camera starts, in blocks, as in OpenGTA.
const INITIAL_HEIGHT: f32 = 12.0;
/// Above the middle of the city, high enough to see all of it, as in OpenGTA.
const OVERVIEW_POSITION: Vec3 = Vec3::new(128.0, 230.0, 128.0);
/// How far somebody reaches from their middle at most, in blocks. The dead take up
/// the most room.
const BODY_RADIUS: f32 = 0.5;
/// How far an explosion is above the pedestrian or rocket, in blocks, as in OpenGTA.
const EXPLOSION_ELEVATION: f32 = 0.2;
/// How far the explosion of a car is above it, in blocks, as in OpenGTA.
const CAR_EXPLOSION_ELEVATION: f32 = 0.1;
/// How far the fire on a wreck is above it, in blocks: below its explosion.
const CAR_FIRE_ELEVATION: f32 = 0.05;
/// How far the fire on somebody is above them, in blocks.
const PERSON_FIRE_ELEVATION: f32 = 0.02;
/// How far the camera is above the pedestrian, in blocks, as in OpenGTA.
const HEIGHT_ABOVE_PEDESTRIAN: f32 = 5.0;
/// How long the first frame of a movement is taken to be, in seconds.
const FIRST_FRAME_TIME: f64 = 1.0 / 60.0;
/// Longer frames, in seconds, slow movements down rather than make them jump.
const LONGEST_FRAME_TIME: f64 = 0.1;
/// How long to wait before looking again whether a tile has changed. Input waits
/// as long, so keep it about as short as a frame.
const IDLE_TIME: Duration = Duration::from_millis(10);
/// How long a frame takes at least while things are calm, in seconds. Waiting takes a
/// bit longer than asked for, so this makes about 60 frames per second.
const CALM_FRAME_TIME: f64 = 0.015;

pub fn run(city: &str) -> MainResult {
    let assets = CityAssets::load(city)?;
    let city_name = city.to_owned();
    miniquad::start(viewer_config("Viewer"), move || {
        let mut graphics = window::new_rendering_backend();
        let now = date::now();
        let [x, z] = assets.start.map(|column| f32::from(column) + 0.5);
        let initial_position = Vec3::new(x, INITIAL_HEIGHT, z);
        let lines = Lines::new(graphics.as_mut());
        let score_painter =
            ScorePainter::new(graphics.as_mut(), &assets.score_font, assets.wanted_sprites);
        let cash_label_painter = CashLabelPainter::new(graphics.as_mut(), &assets.cash_font);
        let hud = Hud::new(
            graphics.as_mut(),
            assets.font,
            assets.small_font,
            assets.messages,
            now,
        );
        let city = City::new(graphics.as_mut(), &assets.atlas, &assets.pieces);
        let objects = Objects::new(
            graphics.as_mut(),
            &assets.placed_objects.atlas,
            &assets.placed_objects.sprites,
        );
        let car_painter = CarPainter::new(graphics.as_mut(), assets.placed_objects.car_sprites);
        let pedestrian_painter =
            PedestrianPainter::new(graphics.as_mut(), assets.pedestrian_sprites);
        let blood_painter = BloodPainter::new(graphics.as_mut(), assets.blood_sprites);
        let explosion_painter = ExplosionPainter::new(graphics.as_mut(), assets.explosion_sprites);
        let bullet_painter = OverlayPainter::new(graphics.as_mut(), &FILLS);
        let bullet_shape = Overlay::shown(graphics.as_mut(), vec![Bullet::shape()], Bullet::COLOR);
        let rocket_painter = RocketPainter::new(graphics.as_mut(), assets.rocket_sprites);
        let flame_painter = FlamePainter::new(graphics.as_mut(), assets.flame_sprites);
        let fire_painter = FirePainter::new(graphics.as_mut(), assets.fire_sprites);
        let outline_painter = OverlayPainter::new(graphics.as_mut(), &OUTLINES);
        let arrow_painter = OverlayPainter::new(graphics.as_mut(), &ARROWS);
        let road_arrows = Overlay::hidden(road_arrows::build(&assets.map), Color::WHITE);
        let PlacedObjects {
            sprite_borders,
            bounding_boxes,
            parked_cars,
            ..
        } = assets.placed_objects;
        Box::new(Viewer {
            graphics,
            city_name,
            city,
            objects,
            car_painter,
            pedestrian_painter,
            blood_painter,
            pedestrian: None,
            score: Score::default(),
            score_painter,
            cash_label_painter,
            view_before_pedestrian: View::TopDown,
            bystanders: Vec::new(),
            crowd: Crowd::default(),
            bullet_painter,
            bullet_shape,
            rocket_painter,
            flame_painter,
            fire_painter,
            bullets: Vec::new(),
            sound_player: SoundPlayer::new(assets.effect_clips),
            explosion_painter,
            explosions: Vec::new(),
            outline_painter,
            arrow_painter,
            road_arrows,
            bounding_boxes: Overlay::hidden(bounding_boxes, Color::BOUNDING_BOX),
            texture_borders: Overlay::hidden(sprite_borders, Color::TEXTURE_BORDER),
            animations: assets.animations,
            started: now,
            lines,
            hud,
            map: assets.map,
            parked_cars,
            camera: Camera::new(initial_position),
            shows_map: false,
            last_moved: None,
            motion: Motion::Rest,
            needs_redraw: true,
            resize_redraw: ResizeRedraw::default(),
        })
    });
    Ok(())
}

/// A random number from 0 to below `end`, or 0 if there is none.
fn random_below(end: usize) -> usize {
    // The standard library has no random numbers, but each of these has random
    // keys, so that it hashes the same value differently.
    let number = RandomState::new().hash_one(());
    number.checked_rem(end as u64).unwrap_or(0) as usize
}

/// In radians.
fn random_rotation() -> f32 {
    (random_below(360) as f32).to_radians()
}

/// How much goes on in the city.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    /// Nothing moves.
    Rest,
    /// Only slow things move, for which fewer frames will do.
    Calm,
    Busy,
}

struct Viewer {
    graphics: Box<dyn RenderingBackend>,
    city_name: String,
    city: City,
    objects: Objects,
    car_painter: CarPainter,
    pedestrian_painter: PedestrianPainter,
    blood_painter: BloodPainter,
    /// The camera looks down on them, if there is one.
    pedestrian: Option<Pedestrian>,
    /// What the pedestrian has.
    score: Score,
    score_painter: ScorePainter,
    cash_label_painter: CashLabelPainter,
    /// What to return to when the pedestrian is removed.
    view_before_pedestrian: View,
    /// Pedestrians who only stand around, or lie dead while the camera sees them.
    bystanders: Vec<Pedestrian>,
    crowd: Crowd,
    bullet_painter: OverlayPainter,
    bullet_shape: Overlay,
    rocket_painter: RocketPainter,
    flame_painter: FlamePainter,
    fire_painter: FirePainter,
    bullets: Vec<Bullet>,
    sound_player: SoundPlayer,
    explosion_painter: ExplosionPainter,
    explosions: Vec<Explosion>,
    outline_painter: OverlayPainter,
    arrow_painter: OverlayPainter,
    road_arrows: Overlay,
    bounding_boxes: Overlay,
    texture_borders: Overlay,
    animations: TileAnimations,
    started: f64,
    lines: Lines,
    hud: Hud,
    map: Map,
    parked_cars: Vec<ParkedCar>,
    camera: Camera,
    /// Whether the map covers the city. The camera stands still then.
    shows_map: bool,
    /// When the camera or the pedestrian last moved, unless both are at rest.
    last_moved: Option<f64>,
    /// What the last update did.
    motion: Motion,
    /// Whether the window does not show how things are any more.
    needs_redraw: bool,
    resize_redraw: ResizeRedraw,
}

impl Viewer {
    fn request_redraw(&mut self) {
        self.needs_redraw = true;
        window::schedule_update();
    }

    fn set_view(&mut self, view: View) {
        self.camera.view = view;
        self.update_cursor();
    }

    fn toggle_map(&mut self) {
        self.shows_map = !self.shows_map;
        self.update_cursor();
        self.hud.resume(date::now());
    }

    fn toggle_pedestrian(&mut self) {
        if self.pedestrian.take().is_some() {
            self.set_view(self.view_before_pedestrian);
        } else {
            self.view_before_pedestrian = self.camera.view;
            self.place_pedestrian();
        }
    }

    /// Put a pedestrian on the ground below the camera.
    fn place_pedestrian(&mut self) {
        let pedestrian = self.pedestrian_below(self.camera.position);
        self.camera.position = pedestrian.position + Vec3::Y * HEIGHT_ABOVE_PEDESTRIAN;
        self.set_view(View::TopDown);
        self.pedestrian = Some(pedestrian);
        self.score = Score::default();
    }

    /// Let somebody else stand where the pedestrian is.
    fn add_bystander(&mut self) {
        let Some(pedestrian) = &self.pedestrian else {
            warn!("cannot add a bystander: place a pedestrian with F4 first");
            return;
        };
        let bystander = self.pedestrian_below(pedestrian.position);
        self.bystanders.push(bystander);
    }

    /// Set off an explosion where the pedestrian is. As in OpenGTA, it hurts nobody.
    fn explode(&mut self) {
        let Some(pedestrian) = &self.pedestrian else {
            warn!("cannot set off an explosion: place a pedestrian with F4 first");
            return;
        };
        self.add_explosion(pedestrian.position + Vec3::Y * EXPLOSION_ELEVATION);
    }

    /// An explosion that is seen and heard, but hurts nobody.
    fn add_explosion(&mut self, position: Vec3) {
        self.explosions.push(Explosion::new(position));
        let distance = position.distance(self.ear());
        self.sound_player.play(Effect::Explosion, distance);
        for bystander in &mut self.bystanders {
            bystander.hear_bang(position, &self.map, &self.parked_cars);
        }
    }

    /// Somebody in random clothes on the ground below `position`, or next to the car or
    /// the wall there.
    fn pedestrian_below(&self, position: Vec3) -> Pedestrian {
        let outfit = random_below(self.pedestrian_painter.outfit_count());
        let on_ground = Pedestrian::below(position, &self.map, outfit).position;
        let place = parked_car::beside(&self.map, &self.parked_cars, on_ground);
        Pedestrian::below(place, &self.map, outfit)
    }

    /// Where sounds are heard: the pedestrian hears them, or else the camera.
    fn ear(&self) -> Vec3 {
        self.pedestrian
            .as_ref()
            .map_or(self.camera.position, |pedestrian| pedestrian.position)
    }

    /// Move on by some seconds.
    fn advance(&mut self, seconds: f32) -> Motion {
        let ear = self.ear();
        let mut blasts = Vec::new();
        self.bullets.retain_mut(|bullet| {
            let outcome = bullet.advance(
                seconds,
                &self.map,
                &mut self.bystanders,
                &mut self.parked_cars,
            );
            let is_rocket = bullet.kind == bullet::Kind::Rocket;
            let blast = match outcome {
                Outcome::Flying => return true,
                Outcome::Wreck(position) => Some(position + Vec3::Y * CAR_EXPLOSION_ELEVATION),
                Outcome::Hit | Outcome::Damage(_) | Outcome::Blocked | Outcome::Gone => {
                    is_rocket.then(|| bullet.position + Vec3::Y * EXPLOSION_ELEVATION)
                }
            };
            blasts.extend(blast);
            if bullet.kind == bullet::Kind::Bullet
                && matches!(
                    outcome,
                    Outcome::Damage(_) | Outcome::Wreck(_) | Outcome::Blocked
                )
            {
                let distance = bullet.position.distance(ear);
                self.sound_player.play(Effect::Ricochet, distance);
            }
            match outcome {
                Outcome::Flying | Outcome::Blocked | Outcome::Gone => {}
                Outcome::Hit => self.score.raise_wanted_level(),
                Outcome::Damage(position) => self.score.count(Deed::HitCar, position),
                Outcome::Wreck(position) => self.score.count(Deed::DestroyCar, position),
            }
            false
        });
        for car in &mut self.parked_cars {
            if car.burn_fuse(seconds) {
                self.score.count(Deed::DestroyCar, car.position);
                blasts.push(car.position + Vec3::Y * CAR_EXPLOSION_ELEVATION);
            }
        }
        self.blow_up(blasts);
        self.explosions
            .retain_mut(|explosion| explosion.advance(seconds));
        let mut moved = false;
        let mut moved_calmly = false;
        for car in &mut self.parked_cars {
            moved |= car.advance(seconds);
        }
        let burning_cars = self.parked_cars.iter().filter(|car| car.fire.is_some());
        let distances = burning_cars.map(|car| car.distance(ear));
        if let Some(distance) = distances.min_by(f32::total_cmp) {
            self.sound_player.play(Effect::CarFire, distance);
        }
        for bystander in &mut self.bystanders {
            let was_alive = bystander.is_alive();
            let was_lying = bystander.time_lying().is_some();
            bystander.stroll(seconds, &self.map, &self.parked_cars);
            let bystander_moved = bystander.advance(seconds, &self.map, &self.parked_cars);
            if bystander.is_calm() {
                moved_calmly |= bystander_moved;
            } else {
                moved |= bystander_moved;
            }
            if was_alive && !bystander.is_alive() {
                self.score.raise_wanted_level();
            }
            // As in the original game, the police are faster than the cash.
            if !was_lying && bystander.time_lying().is_some() {
                self.score.count(Deed::KillPerson, bystander.position);
            }
        }
        if let Some(pedestrian) = &mut self.pedestrian {
            moved |= pedestrian.advance(seconds, &self.map, &self.parked_cars);
            if pedestrian.land_punch(&mut self.bystanders) {
                self.sound_player.play(Effect::Punch, 0.0);
            }
            if let Some(bullet) = pedestrian.shoot() {
                self.bullets.push(bullet);
                for bystander in &mut self.bystanders {
                    bystander.hear_bang(pedestrian.position, &self.map, &self.parked_cars);
                }
                if let Some(effect) = pedestrian.shot_effect() {
                    self.sound_player.play(effect, 0.0);
                }
            }
            let above = pedestrian.position + Vec3::Y * HEIGHT_ABOVE_PEDESTRIAN;
            moved |= self.camera.follow(above, seconds);
        } else {
            moved |= self.camera.advance(seconds, &self.map);
        }
        if let Some(viewport) = viewport() {
            let sight = self.camera.sight(viewport);
            self.bystanders.retain(|bystander| {
                Crowd::reaches(bystander.position, self.camera.position)
                    && (bystander.time_lying().is_none()
                        || sight.reaches(bystander.position, Vec3::splat(BODY_RADIUS)))
            });
            moved_calmly |= self.grow_crowd(seconds, &sight);
        }
        moved |= self.score.advance(seconds);
        moved_calmly |= self.pedestrian.is_some() && self.score.is_wanted();
        if moved || !self.bullets.is_empty() || !self.explosions.is_empty() {
            Motion::Busy
        } else if moved_calmly {
            Motion::Calm
        } else {
            Motion::Rest
        }
    }

    /// Sleep until the last frame has been shown for long enough.
    fn wait_for_calm_frame(&self) {
        let elapsed = self
            .last_moved
            .map_or(CALM_FRAME_TIME, |last_moved| date::now() - last_moved);
        let wait = (CALM_FRAME_TIME - elapsed).clamp(0.0, CALM_FRAME_TIME);
        thread::sleep(Duration::from_secs_f64(wait));
    }

    /// Set off explosions that set whoever is near on fire and let cars explode soon.
    fn blow_up(&mut self, blasts: Vec<Vec3>) {
        for blast in blasts {
            self.add_explosion(blast);
            for bystander in &mut self.bystanders {
                let away = bystander.position - blast;
                if bystander.is_alive() && away.length() < explosion::RADIUS {
                    bystander.ignite(away.with_y(0.0).normalize_or(Vec3::Z));
                }
            }
            for car in &mut self.parked_cars {
                if car.distance(blast) < explosion::RADIUS {
                    car.light_fuse();
                }
            }
        }
    }

    /// Let somebody else come after a while if there are a few already. Returns
    /// whether that goes on.
    fn grow_crowd(&mut self, seconds: f32, sight: &Sight) -> bool {
        let size = self.bystanders.len() + usize::from(self.pedestrian.is_some());
        if !Crowd::grows(size) {
            return false;
        }
        let place = self.crowd.advance(
            seconds,
            &self.map,
            self.camera.position,
            sight,
            &self.bystanders,
        );
        if let Some(place) = place {
            let mut bystander = self.pedestrian_below(place);
            bystander.rotation = random_rotation();
            self.bystanders.push(bystander);
        }
        true
    }

    fn move_camera(&mut self, key: KeyCode, repeat: bool) {
        match key {
            KeyCode::Left => self.camera.position += Vec3::NEG_X,
            KeyCode::Right => self.camera.position += Vec3::X,
            KeyCode::Up => self.camera.position += Vec3::NEG_Z,
            KeyCode::Down => self.camera.position += Vec3::Z,
            KeyCode::Equal => self.camera.position += Vec3::Y,
            KeyCode::Minus => self.camera.position += Vec3::NEG_Y,
            KeyCode::X => self.set_view(View::Free),
            KeyCode::Z => self.set_view(View::TopDown),
            KeyCode::T => {
                self.camera.position = OVERVIEW_POSITION;
                self.set_view(View::TopDown);
            }
            KeyCode::W => self.camera.flight = Some(Flight::Forwards),
            KeyCode::S => self.camera.flight = Some(Flight::Backwards),
            KeyCode::R if !repeat => self.camera.orbiting = !self.camera.orbiting,
            KeyCode::G if !repeat => self.camera.gravity = !self.camera.gravity,
            _ => {}
        }
    }

    fn mouse_turns_camera(&self) -> bool {
        self.camera.view == View::Free && !self.shows_map
    }

    fn update_cursor(&self) {
        window::set_cursor_grab(self.mouse_turns_camera());
    }

    fn print_position(&self) {
        let Vec3 { x, y, z } = self.camera.position;
        info!("{}: {}", self.city_name, self.hud.district());
        info!("position: {x}, {y}, {z}");
        if self.camera.view == View::Free {
            let Vec3 { x, y, z } = self.camera.direction();
            info!("direction: {x}, {y}, {z}");
        }
    }

    /// Draw the city as the camera sees it, with everything in front.
    fn draw_view(&mut self, viewport: Size, backend: Backend) {
        let graphics = self.graphics.as_mut();
        let view_projection = self.camera.view_projection(viewport, backend);
        self.city.draw(graphics, view_projection);
        self.objects.draw(graphics, view_projection, WHOLE_ATLAS);
        // After the objects, which cover cars at the same height.
        self.car_painter
            .draw(graphics, view_projection, &self.parked_cars);
        for car in &self.parked_cars {
            if let Some(fire) = &car.fire {
                let position = car.position + Vec3::Y * CAR_FIRE_ELEVATION;
                self.fire_painter
                    .draw(graphics, view_projection, fire, position);
            }
        }
        // The first one covers others who stand in the same place.
        for pedestrian in self.pedestrian.iter().chain(&self.bystanders) {
            self.pedestrian_painter
                .draw(graphics, view_projection, pedestrian);
        }
        for bystander in &self.bystanders {
            self.blood_painter
                .draw(graphics, view_projection, bystander);
            if let Some(fire) = &bystander.fire {
                let position = bystander.position + Vec3::Y * PERSON_FIRE_ELEVATION;
                self.fire_painter
                    .draw(graphics, view_projection, fire, position);
            }
        }
        for bullet in &self.bullets {
            match bullet.kind {
                bullet::Kind::Bullet => self.bullet_painter.draw(
                    graphics,
                    view_projection * bullet.transform(),
                    &self.bullet_shape,
                ),
                bullet::Kind::Rocket => self.rocket_painter.draw(graphics, view_projection, bullet),
                bullet::Kind::Flame => self.flame_painter.draw(graphics, view_projection, bullet),
            }
        }
        for explosion in &self.explosions {
            self.explosion_painter
                .draw(graphics, view_projection, explosion);
        }
        if self.pedestrian.is_some() {
            for label in &self.score.labels {
                self.cash_label_painter
                    .draw(graphics, view_projection, label);
            }
        }
        self.arrow_painter
            .draw(graphics, view_projection, &self.road_arrows);
        for outlines in [&self.bounding_boxes, &self.texture_borders] {
            self.outline_painter
                .draw(graphics, view_projection, outlines);
        }
        let now = date::now();
        if self.pedestrian.is_some() {
            self.score_painter.draw(graphics, viewport, &self.score);
        }
        self.hud.draw(
            graphics,
            &self.lines,
            viewport,
            &self.map,
            self.camera.position,
            now,
        );
    }
}

impl EventHandler for Viewer {
    fn update(&mut self) {
        // Input asks to redraw, and must not wait.
        if self.motion == Motion::Calm && !self.needs_redraw {
            self.wait_for_calm_frame();
        }
        let now = date::now();
        if self.last_moved.is_none() {
            self.hud.resume(now);
        }
        let elapsed = self
            .last_moved
            .map_or(FIRST_FRAME_TIME, |last_moved| now - last_moved)
            .clamp(0.0, LONGEST_FRAME_TIME);
        self.motion = if self.shows_map {
            Motion::Rest
        } else {
            self.advance(elapsed as f32)
        };
        let moved = self.motion != Motion::Rest;
        // What moved until now has to be shown at rest once.
        let was_moving = self.last_moved.is_some();
        self.last_moved = moved.then_some(now);
        self.needs_redraw |= moved || was_moving;
        if let Some(viewport) = viewport().filter(|_| self.needs_redraw) {
            let sight = self.camera.sight(viewport);
            self.animations.look(|position, radius| {
                self.shows_map || sight.reaches(position, Vec3::splat(radius))
            });
        }
        let Self {
            graphics,
            city,
            animations,
            ..
        } = self;
        self.needs_redraw |= animations.update(now - self.started, |position, bitmap| {
            city.replace_tile(graphics.as_mut(), position, bitmap);
        });
        if moved || self.animations.are_visible() {
            // The event loop blocks, so keep it running while things move.
            window::schedule_update();
        }
        if self.graphics.info().backend != Backend::Metal {
            // Miniquad swaps the buffers of OpenGL even if nothing is drawn.
            self.needs_redraw = true;
        }
        if !self.needs_redraw {
            thread::sleep(IDLE_TIME);
        }
    }

    fn draw(&mut self) {
        if !self.needs_redraw {
            return;
        }
        let Some(viewport) = viewport() else {
            return;
        };
        let graphics = self.graphics.as_mut();
        let backend = graphics.info().backend;
        graphics.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        if self.shows_map {
            self.city
                .draw(graphics, city_map::view_projection(viewport, backend));
            city_map::draw_markers(graphics, &self.lines, viewport, &self.map.locations);
        } else {
            self.draw_view(viewport, backend);
        }
        let graphics = self.graphics.as_mut();
        graphics.end_render_pass();
        graphics.commit_frame();
        self.needs_redraw = self.resize_redraw.frame_drawn();
    }

    fn resize_event(&mut self, _width: f32, _height: f32) {
        self.needs_redraw = true;
        self.resize_redraw.window_resized();
    }

    fn char_event(&mut self, character: char, _modifiers: KeyMods, repeat: bool) {
        if character == '?' && !repeat && !self.shows_map {
            self.hud.toggle_help();
            self.request_redraw();
        }
    }

    fn key_down_event(&mut self, key: KeyCode, _modifiers: KeyMods, repeat: bool) {
        match key {
            KeyCode::F6 if !repeat => self.toggle_map(),
            KeyCode::Escape if self.shows_map && !repeat => self.toggle_map(),
            _ if self.shows_map => return,
            // Closing the map with a long press must not quit as well.
            KeyCode::Escape if !repeat => {
                window::quit();
                return;
            }
            KeyCode::F2 if !repeat => self.bounding_boxes.toggle(self.graphics.as_mut()),
            KeyCode::F3 if !repeat => self.texture_borders.toggle(self.graphics.as_mut()),
            KeyCode::F4 if !repeat => self.toggle_pedestrian(),
            KeyCode::F5 if !repeat => self.road_arrows.toggle(self.graphics.as_mut()),
            KeyCode::F7 if !repeat => self.explode(),
            KeyCode::F8 if !repeat => self.add_bystander(),
            KeyCode::F9 if !repeat => self.city.shows_tiles = !self.city.shows_tiles,
            KeyCode::F10 if !repeat => self.city.shows_edges = !self.city.shows_edges,
            KeyCode::P if !repeat => {
                self.print_position();
                return;
            }
            _ => {
                if let Some(pedestrian) = &mut self.pedestrian {
                    pedestrian.key_down(key, repeat);
                } else {
                    self.move_camera(key, repeat);
                }
            }
        }
        self.request_redraw();
    }

    fn key_up_event(&mut self, key: KeyCode, _modifiers: KeyMods) {
        if matches!(key, KeyCode::W | KeyCode::S) {
            self.camera.flight = None;
        }
        if let Some(pedestrian) = &mut self.pedestrian {
            pedestrian.key_up(key);
        }
    }

    fn mouse_button_down_event(&mut self, button: MouseButton, x: f32, y: f32) {
        if !self.shows_map || button != MouseButton::Left {
            return;
        }
        let Some(viewport) = viewport() else {
            return;
        };
        let point = mouse_position(viewport, x, y);
        if let Some(position) = city_map::position_at(viewport, point) {
            self.camera.position.x = position.x;
            self.camera.position.z = position.y;
            if self.pedestrian.is_some() {
                self.place_pedestrian();
            }
            self.toggle_map();
            self.request_redraw();
        }
    }

    fn raw_mouse_motion(&mut self, right: f32, down: f32) {
        if self.mouse_turns_camera() {
            self.camera.turn(right, down);
            self.request_redraw();
        }
    }

    // On macOS, Miniquad sends these two when the window loses and gains the
    // focus. Another window gets the mouse then, and the release of any key.
    fn window_minimized_event(&mut self) {
        self.camera.flight = None;
        if let Some(pedestrian) = &mut self.pedestrian {
            pedestrian.stop();
        }
        window::set_cursor_grab(false);
    }

    fn window_restored_event(&mut self) {
        self.update_cursor();
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.city.delete(self.graphics.as_mut());
        self.objects.delete(self.graphics.as_mut());
        self.car_painter.delete(self.graphics.as_mut());
        self.pedestrian_painter.delete(self.graphics.as_mut());
        self.explosion_painter.delete(self.graphics.as_mut());
        self.blood_painter.delete(self.graphics.as_mut());
        self.bounding_boxes.delete(self.graphics.as_mut());
        self.texture_borders.delete(self.graphics.as_mut());
        self.road_arrows.delete(self.graphics.as_mut());
        self.arrow_painter.delete(self.graphics.as_mut());
        self.fire_painter.delete(self.graphics.as_mut());
        self.flame_painter.delete(self.graphics.as_mut());
        self.rocket_painter.delete(self.graphics.as_mut());
        self.bullet_shape.delete(self.graphics.as_mut());
        self.bullet_painter.delete(self.graphics.as_mut());
        self.outline_painter.delete(self.graphics.as_mut());
        self.cash_label_painter.delete(self.graphics.as_mut());
        self.score_painter.delete(self.graphics.as_mut());
        self.hud.delete(self.graphics.as_mut());
        self.lines.delete(self.graphics.as_mut());
    }
}
