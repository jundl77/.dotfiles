#![windows_subsystem = "windows"]
use guide_overlay::{
    model::{map_capture, Command, Marker, Shape},
    platform,
};

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let op = args.first().map(String::as_str).unwrap_or("run");
    if op == "run" {
        return platform::run();
    }
    if op == "status" {
        println!("{}", platform::status()?);
        return Ok(());
    }
    if op == "window" && args.len() == 2 {
        println!("{}", platform::window_geometry(&args[1])?);
        return Ok(());
    }
    if op == "--help" || op == "help" {
        println!("Guide Overlay\n  run | status | clear | quit | halo on/off\n  circle X Y RADIUS [--seconds 12] [--label TEXT] [--color 39ffbe]\n  rect X Y X2 Y2 [options]\n  arrow X Y X2 Y2 [options]\nPhysical desktop pixels, including negative monitor coordinates. Duration 0 is persistent.");
        return Ok(());
    }
    let command = match op {
        "clear" if args.len() == 1 => Command::Clear,
        "quit" if args.len() == 1 => Command::Quit,
        "halo" if args.len() == 2 => Command::Halo {
            enabled: match args[1].as_str() {
                "on" => true,
                "off" => false,
                _ => return Err("Use halo on or halo off".into()),
            },
        },
        "circle" | "rect" | "arrow" => {
            let count = if op == "circle" { 3 } else { 4 };
            if args.len() < count + 1 {
                return Err("Missing shape coordinates; see --help".into());
            }
            let points: Vec<i32> = args[1..=count]
                .iter()
                .map(|v| {
                    v.parse()
                        .map_err(|_| "Coordinates must be integers".to_string())
                })
                .collect::<Result<_, _>>()?;
            let shape = match op {
                "circle" => Shape::Circle {
                    x: points[0],
                    y: points[1],
                    radius: points[2],
                },
                "rect" => Shape::Rect {
                    x: points[0],
                    y: points[1],
                    x2: points[2],
                    y2: points[3],
                },
                _ => Shape::Arrow {
                    x: points[0],
                    y: points[1],
                    x2: points[2],
                    y2: points[3],
                },
            };
            let mut marker = Marker {
                shape,
                color: 0x39ffbe,
                seconds: 12.0,
                label: String::new(),
            };
            let options = &args[count + 1..];
            let mut target_window: Option<&str> = None;
            let mut image_size: Option<[i32; 2]> = None;
            if !options.len().is_multiple_of(2) {
                return Err("Each option needs a value".into());
            }
            for pair in options.chunks(2) {
                match pair[0].as_str() {
                    "--seconds" => {
                        marker.seconds = pair[1].parse().map_err(|_| "Invalid duration")?
                    }
                    "--label" => marker.label = pair[1].clone(),
                    "--window" => target_window = Some(&pair[1]),
                    "--image-size" => {
                        let (width, height) = pair[1]
                            .split_once('x')
                            .ok_or("Use WIDTHxHEIGHT for image size")?;
                        image_size = Some([
                            width.parse().map_err(|_| "Invalid image width")?,
                            height.parse().map_err(|_| "Invalid image height")?,
                        ]);
                    }
                    "--color" => {
                        marker.color = u32::from_str_radix(pair[1].trim_start_matches('#'), 16)
                            .map_err(|_| "Invalid hex color")?
                    }
                    _ => return Err(format!("Unknown option: {}", pair[0])),
                }
            }
            marker.validate()?;
            match (target_window, image_size) {
                (Some(title), Some(image)) => {
                    let geometry = platform::window_geometry(title)?;
                    let w = &geometry["window"];
                    let bounds = [
                        w["x"].as_i64().ok_or("Missing window x")? as i32,
                        w["y"].as_i64().ok_or("Missing window y")? as i32,
                        w["width"].as_i64().ok_or("Missing window width")? as i32,
                        w["height"].as_i64().ok_or("Missing window height")? as i32,
                    ];
                    marker.shape = map_capture(marker.shape, image, bounds)?;
                    marker.validate()?;
                }
                (None, None) => {}
                _ => return Err("Use --window and --image-size together".into()),
            }
            Command::Add { marker }
        }
        _ => return Err("Unknown command; see --help".into()),
    };
    platform::send(&command)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        if std::env::args().len() == 1 {
            platform::show_error(&error);
        }
        std::process::exit(1);
    }
}
