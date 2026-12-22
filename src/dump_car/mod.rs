use std::io::{self, Write};

use main_error::MainResult;
use race_n_chase::{
    fxt::parse_fxt_reader,
    style::{parse_style, CarInfo},
};

use crate::assets::Assets;

pub fn run(style_filename: &str) -> MainResult {
    let mut assets = Assets::new()?;
    let style = parse_style(assets.open(style_filename)?)?;
    let messages = parse_fxt_reader(assets.open("ENGLISH.FXT")?)?;

    let mut out = io::stdout().lock();
    for (position, car) in style.cars.iter().enumerate() {
        if position > 0 {
            writeln!(out)?;
        }
        let name = messages.get(&format!("car{}", car.model));
        print_car(&mut out, car, name.map(String::as_str))?;
    }
    Ok(())
}

fn print_car(out: &mut impl Write, car: &CarInfo, name: Option<&str>) -> io::Result<()> {
    writeln!(out, "model {}: {}", car.model, name.unwrap_or("(no name)"))?;
    match car.vehicle_type_name() {
        "" => writeln!(out, "  type:       {}", car.vehicle_type)?,
        name => writeln!(out, "  type:       {} ({name})", car.vehicle_type)?,
    }
    writeln!(out, "  sprite:     {}", car.sprite_number)?;
    writeln!(
        out,
        "  size:       width {}, height {}, depth {}",
        car.width, car.height, car.depth
    )?;
    writeln!(
        out,
        "  speed:      min {}, max {}, acceleration {}, braking {}",
        car.min_speed, car.max_speed, car.acceleration, car.braking
    )?;
    writeln!(
        out,
        "  handling:   {}, grip {}, turning {}, turn ratio {}",
        car.handling, car.grip, car.turning, car.turn_ratio
    )?;
    writeln!(
        out,
        "  body:       weight {}, centre ({}, {}), moment {}, damageable {}, convertible {}",
        car.weight, car.center_x, car.center_y, car.moment, car.damageable, car.convertible
    )?;
    writeln!(
        out,
        "  wheels:     drive offset {}, steering offset {}",
        car.drive_wheel_offset, car.steering_wheel_offset
    )?;
    let physics = &car.physics;
    writeln!(
        out,
        "  physics:    mass {:.3}, thrust {:.3}, tyre adhesion ({:.3}, {:.3})",
        physics.mass, physics.thrust, physics.tyre_adhesion_x, physics.tyre_adhesion_y
    )?;
    writeln!(
        out,
        "  brakes:     hand friction {:.3}, foot friction {:.3}, front bias {:.3}",
        physics.hand_brake_friction, physics.foot_brake_friction, physics.front_brake_bias
    )?;
    writeln!(
        out,
        "  slide:      back end {:.3}, hand brake {:.3}",
        physics.back_end_slide, physics.hand_brake_slide
    )?;
    writeln!(
        out,
        "  sound:      engine {}, radio {}, horn {}, function {}, fast change {}",
        car.engine, car.radio, car.horn, car.sound_function, car.fast_change
    )?;
    writeln!(out, "  value:      {}", join(&car.value))?;
    for (door, number) in car.doors.iter().zip(1..) {
        writeln!(
            out,
            "  door {number}:     at ({}, {}), object {}, delta {}",
            door.x, door.y, door.object, door.delta
        )?;
    }
    writeln!(out, "  GRY remaps: {}", join(&car.gry_remaps))?;
    let hls_remaps = car
        .hls_remaps
        .each_ref()
        .map(|remap| format!("{}/{}/{}", remap.hue, remap.lightness, remap.saturation));
    writeln!(out, "  HLS remaps: {}", join(&hls_remaps))
}

fn join(values: &[impl ToString]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
