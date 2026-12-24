use glam::Vec3;
use log::debug;
use race_n_chase::map::{BlockKind, Map};

use super::{camera::Sight, pedestrian::Pedestrian, random_below, stroll, BODY_RADIUS};

/// How many pedestrians it takes for more to come, as in OpenGTA.
const SMALLEST: usize = 3;
/// As in OpenGTA.
const LARGEST: usize = 50;
/// How many seconds it takes for one more to come, as in OpenGTA.
const INTERVAL: f32 = 0.1;
/// How far to each side of the camera the crowd reaches, in blocks, as in OpenGTA.
const RANGE: f32 = 15.0;

/// Makes more pedestrians come once there are a few.
#[derive(Default)]
pub struct Crowd {
    /// In seconds, since somebody came.
    waited: f32,
}

impl Crowd {
    /// Whether a crowd of `size` attracts more.
    pub fn grows(size: usize) -> bool {
        (SMALLEST..LARGEST).contains(&size)
    }

    /// Whether `position` is close enough to `camera` to be part of the crowd.
    pub fn reaches(position: Vec3, camera: Vec3) -> bool {
        let distance = (position - camera).abs();
        distance.x <= RANGE && distance.z <= RANGE
    }

    /// Wait for some seconds. Returns where the next one comes if it is time: on
    /// pavement around the camera that leads on to more, where nobody is yet and out of
    /// sight.
    pub fn advance(
        &mut self,
        seconds: f32,
        map: &Map,
        camera: Vec3,
        sight: &Sight,
        people: &[Pedestrian],
    ) -> Option<Vec3> {
        self.waited += seconds;
        if self.waited < INTERVAL {
            return None;
        }
        self.waited = 0.0;
        let mut places: Vec<_> = pavement_around(map, camera)
            .filter(|place| {
                !sight.reaches(*place, Vec3::splat(BODY_RADIUS))
                    && !people
                        .iter()
                        .any(|person| person.position.with_y(place.y) == *place)
            })
            .collect();
        while !places.is_empty() {
            let place = places.swap_remove(random_below(places.len()));
            if stroll::leads_on(map, place) {
                return Some(place);
            }
            debug!("nobody comes to {}, {}: closed in", place.x, place.z);
        }
        None
    }
}

/// The middle of each column with pavement, at the height of the lowest one.
fn pavement_around(map: &Map, camera: Vec3) -> impl Iterator<Item = Vec3> + '_ {
    // Beyond the edge of the map, these stop at the last column.
    let columns = |middle: f32| (middle - RANGE) as u8..=(middle + RANGE) as u8;
    columns(camera.x)
        .flat_map(move |x| columns(camera.z).map(move |y| (x, y)))
        .filter_map(|(x, y)| {
            let level = map
                .column(x, y)
                .position(|block| block.kind == BlockKind::Pavement)?;
            Some(Vec3::new(
                f32::from(x) + 0.5,
                level as f32,
                f32::from(y) + 0.5,
            ))
        })
        .filter(move |&place| Crowd::reaches(place, camera))
}
