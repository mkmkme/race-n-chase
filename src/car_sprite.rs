use race_n_chase::g24parser::{DeltaSet, REMAPS_PER_CAR};

/// The first of the four deltas that open each door: the two doors a car
/// can have, and the same two mirrored to its other side.
const DOOR_DELTAS: [u8; 4] = [6, 11, 20, 24];
const DOOR_OPEN: u8 = 4;
/// Seconds each stage of a moving door stays visible.
const DOOR_STEP: f64 = 0.2;
/// Seconds between the two siren lights.
const SIREN_STEP: f64 = 0.5;

/// The changing parts of a car's look: its remap, deltas, doors and siren.
/// Times are in seconds.
#[derive(Default)]
pub struct CarSprite {
    delta_count: u8,
    remap: Option<u8>,
    selected_delta: Option<u8>,
    /// Deltas that stay visible while others are selected.
    kept_deltas: DeltaSet,
    doors: [Door; DOOR_DELTAS.len()],
    siren: Option<Siren>,
}

#[derive(Default)]
struct Door {
    /// From 0, closed, to `DOOR_OPEN`.
    stage: u8,
    motion: Option<DoorMotion>,
}

struct DoorMotion {
    opening: bool,
    last_step: f64,
}

struct Siren {
    light: SirenLight,
    last_step: f64,
}

#[derive(Clone, Copy)]
enum SirenLight {
    First,
    Second,
}

impl SirenLight {
    const ALL: [Self; 2] = [Self::First, Self::Second];

    fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    fn delta(self) -> u8 {
        match self {
            Self::First => 15,
            Self::Second => 16,
        }
    }
}

impl CarSprite {
    /// A closed, undamaged car whose sprite has `delta_count` deltas.
    pub fn new(delta_count: usize) -> Self {
        Self {
            // Deltas past the unmirrored ones cannot be drawn on their own.
            delta_count: delta_count.min(usize::from(DeltaSet::UNMIRRORED)) as u8,
            ..Self::default()
        }
    }

    /// The chosen remap, or `None` for the sprite's own colours.
    pub fn remap(&self) -> Option<u8> {
        self.remap
    }

    /// Choose the next remap; returns whether there was one.
    pub fn next_remap(&mut self) -> bool {
        step_up(&mut self.remap, REMAPS_PER_CAR)
    }

    /// Choose the previous remap; returns whether there was one.
    pub fn previous_remap(&mut self) -> bool {
        step_down(&mut self.remap)
    }

    pub fn next_delta(&mut self) {
        step_up(&mut self.selected_delta, self.delta_count);
    }

    pub fn previous_delta(&mut self) {
        step_down(&mut self.selected_delta);
    }

    /// Keep the selected delta visible when another one is selected, or stop
    /// keeping it.
    pub fn toggle_kept_delta(&mut self) {
        let Some(delta) = self.selected_delta else {
            return;
        };
        // The delta stays selected, so only the log shows the change.
        if self.kept_deltas.contains(delta) {
            self.kept_deltas.remove(delta);
            info!("released delta: {delta}");
        } else {
            self.kept_deltas.insert(delta);
            info!("kept delta: {delta}");
        }
    }

    /// Open or close a door, if the car has it. As in OpenGTA, a door that
    /// is still moving starts the same motion again.
    pub fn toggle_door(&mut self, door: usize, now: f64) {
        let (last_delta, _) = DeltaSet::source(DOOR_DELTAS[door] + DOOR_OPEN - 1);
        if last_delta >= self.delta_count {
            return;
        }
        let door = &mut self.doors[door];
        let opening = door
            .motion
            .as_ref()
            .map_or(door.stage == 0, |motion| motion.opening);
        door.stage = if opening { 1 } else { DOOR_OPEN };
        door.motion = Some(DoorMotion {
            opening,
            last_step: now,
        });
    }

    pub fn toggle_siren(&mut self, now: f64) {
        if SirenLight::ALL
            .iter()
            .any(|light| light.delta() >= self.delta_count)
        {
            error!("Trying to set siren anim on car-sprite that has no such delta!");
            return;
        }
        self.siren = match self.siren {
            Some(_) => None,
            None => Some(Siren {
                light: SirenLight::First,
                last_step: now,
            }),
        };
    }

    pub fn is_animating(&self) -> bool {
        self.siren.is_some() || self.doors.iter().any(|door| door.motion.is_some())
    }

    /// Advance the doors and the siren; returns whether the look changed.
    pub fn update(&mut self, now: f64) -> bool {
        let mut changed = false;
        for door in &mut self.doors {
            let Some(motion) = &mut door.motion else {
                continue;
            };
            if now - motion.last_step < DOOR_STEP {
                continue;
            }
            motion.last_step = now;
            if motion.opening {
                door.stage += 1;
            } else {
                door.stage -= 1;
            }
            if door.stage == 0 || door.stage == DOOR_OPEN {
                door.motion = None;
            }
            changed = true;
        }
        if let Some(siren) = &mut self.siren {
            if now - siren.last_step >= SIREN_STEP {
                siren.light = siren.light.other();
                siren.last_step = now;
                changed = true;
            }
        }
        changed
    }

    /// Every delta to draw now.
    pub fn deltas(&self) -> DeltaSet {
        let mut deltas = self.kept_deltas;
        if let Some(delta) = self.selected_delta {
            deltas.insert(delta);
        }
        for (door, first_delta) in self.doors.iter().zip(DOOR_DELTAS) {
            if door.stage > 0 {
                deltas.insert(first_delta + door.stage - 1);
            }
        }
        if let Some(siren) = &self.siren {
            deltas.insert(siren.light.delta());
        }
        deltas
    }
}

/// Move from `None` through 0 to `count - 1`; returns whether it moved.
fn step_up(value: &mut Option<u8>, count: u8) -> bool {
    let next = value.map_or(0, |value| value + 1);
    if next >= count {
        return false;
    }
    *value = Some(next);
    true
}

/// Move back through 0 to `None`; returns whether it moved.
fn step_down(value: &mut Option<u8>) -> bool {
    let Some(current) = *value else {
        return false;
    };
    *value = current.checked_sub(1);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta_set(deltas: &[u8]) -> DeltaSet {
        let mut set = DeltaSet::default();
        for &delta in deltas {
            set.insert(delta);
        }
        set
    }

    #[test]
    fn remaps_stop_at_both_ends() {
        let mut car = CarSprite::new(0);
        assert!(!car.previous_remap());
        for remap in 0..REMAPS_PER_CAR {
            assert!(car.next_remap());
            assert_eq!(car.remap(), Some(remap));
        }
        assert!(!car.next_remap());
        for _ in 0..REMAPS_PER_CAR {
            assert!(car.previous_remap());
        }
        assert_eq!(car.remap(), None);
    }

    #[test]
    fn deltas_are_selected_one_at_a_time() {
        let mut car = CarSprite::new(2);
        car.previous_delta();
        assert_eq!(car.deltas(), delta_set(&[]));
        car.next_delta();
        assert_eq!(car.deltas(), delta_set(&[0]));
        car.next_delta();
        car.next_delta();
        assert_eq!(car.deltas(), delta_set(&[1]));
        car.previous_delta();
        car.previous_delta();
        assert_eq!(car.deltas(), delta_set(&[]));
    }

    #[test]
    fn kept_deltas_combine_until_released() {
        let mut car = CarSprite::new(3);
        car.toggle_kept_delta();
        assert_eq!(car.deltas(), delta_set(&[]));

        car.next_delta();
        car.toggle_kept_delta();
        car.next_delta();
        car.toggle_kept_delta();
        car.next_delta();
        assert_eq!(car.deltas(), delta_set(&[0, 1, 2]));

        car.previous_delta();
        car.toggle_kept_delta();
        assert_eq!(car.deltas(), delta_set(&[0, 1]));
        car.previous_delta();
        car.previous_delta();
        assert_eq!(car.deltas(), delta_set(&[0]));
    }

    #[test]
    fn door_opens_and_closes_in_steps() {
        let mut car = CarSprite::new(10);
        car.toggle_door(0, 0.0);
        assert_eq!(car.deltas(), delta_set(&[6]));
        assert!(!car.update(0.1));
        for (now, delta) in [(1.0, 7), (2.0, 8), (3.0, 9)] {
            assert!(car.update(now));
            assert_eq!(car.deltas(), delta_set(&[delta]));
        }
        assert!(!car.is_animating());
        assert!(!car.update(4.0));

        car.toggle_door(0, 5.0);
        assert_eq!(car.deltas(), delta_set(&[9]));
        for (now, deltas) in [(6.0, &[8][..]), (7.0, &[7]), (8.0, &[6]), (9.0, &[])] {
            assert!(car.update(now));
            assert_eq!(car.deltas(), delta_set(deltas));
        }
        assert!(!car.is_animating());
    }

    #[test]
    fn doors_use_their_own_deltas() {
        let mut car = CarSprite::new(15);
        for door in 0..DOOR_DELTAS.len() {
            car.toggle_door(door, 0.0);
        }
        assert_eq!(car.deltas(), delta_set(&[6, 11, 20, 24]));
    }

    #[test]
    fn missing_doors_stay_closed() {
        // Enough deltas for the first door and its mirror only.
        let mut car = CarSprite::new(10);
        car.toggle_door(1, 0.0);
        car.toggle_door(3, 0.0);
        assert!(!car.is_animating());
        car.toggle_door(2, 0.0);
        assert_eq!(car.deltas(), delta_set(&[20]));
    }

    #[test]
    fn siren_alternates_until_switched_off() {
        let mut car = CarSprite::new(17);
        car.toggle_siren(0.0);
        assert_eq!(car.deltas(), delta_set(&[15]));
        assert!(car.update(1.0));
        assert_eq!(car.deltas(), delta_set(&[16]));
        assert!(car.update(2.0));
        assert_eq!(car.deltas(), delta_set(&[15]));
        car.toggle_siren(3.0);
        assert_eq!(car.deltas(), delta_set(&[]));
        assert!(!car.is_animating());
    }

    #[test]
    fn siren_needs_both_lights() {
        let mut car = CarSprite::new(16);
        car.toggle_siren(0.0);
        assert!(!car.is_animating());
    }
}
