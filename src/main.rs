use flo_curves::geo::Coord2;
use flo_curves::bezier::{BezierCurve, Curve};
use rand_distr::{Distribution, Uniform};
use image::{RgbaImage, Rgba, Pixel};
use image::DynamicImage;
use rand::rngs::ThreadRng;
use ndarray::{Array, Axis};
use std::f64::consts::PI;
use itertools::izip;
use apng::{Encoder, Frame, PNGImage};
use std::path::Path;
use std::io::BufWriter;
use std::fs::File;

fn draw_curve(
    img: &mut RgbaImage,
    bezier_curve: &Curve<Coord2>,
    dots: usize,
    noise: Uniform<f64>,
    rng: &mut ThreadRng,
    color: &Rgba<u8>) {

    let pixels = (0..dots)
        .map(|i| i as f64/dots as f64 + noise.sample(rng))
        .map(|param| bezier_curve.point_at_pos(param));

    for px in pixels {
        img.get_pixel_mut(px.0 as u32, px.1 as u32).blend(color);
    }

    
}

fn control_radius(big_radius: f64, symmetry: usize) -> f64{
    big_radius * (2.0*PI/(symmetry as f64)).sin()
}

fn main() {
    println!("Initializing...");
    let dots = 10;
    let rendering_passes = [
        (0.01, Rgba([255, 255, 0, 60])), 
        (0.005, Rgba([255, 0, 255, 60])),
        (0.02, Rgba([0, 255, 255, 60]))];

    let width = 1000;
    let height = 1000;
    let min_rad = 100;
    let max_rad = 400;
    let rad_steps = 300;
    let symmetry = 40;
    let mut rng = rand::rng();
    let angle_gen = Uniform::new_inclusive(0.0, 2.0*PI).unwrap();

    let time_steps = 100;

    let center = (width/2, height/2);
    
    println!("Generating Bezier parameters...");

    let radii = Array::linspace(min_rad as f64, max_rad as f64, rad_steps);

    let bezier_endpoints = Array::from_shape_fn((symmetry, rad_steps),
        |(angle_step, rad_step)| 
        {
            let angle: f64 = (angle_step as f64) * (2.0*PI/symmetry as f64);
            let radius = radii[rad_step];
            (center.0 as f64 + radius * angle.cos(), center.1 as f64 + radius * angle.sin())
        });

    let bezier_endpoints_2 = Array::from_shape_fn((symmetry, rad_steps),
        |(angle_step, rad_step)| 
        {
            let angle: f64 = ((angle_step + 1) as f64) * (2.0*PI/symmetry as f64);
            let radius = radii[rad_step];
            (center.0 as f64 + radius * angle.cos(), center.1 as f64 + radius * angle.sin())
        });

    let bezier_control_angles_start: Vec<_> = angle_gen.sample_iter(&mut rng)
        .take(symmetry)
        .collect();

    let bezier_control_angles_end: Vec<_> = angle_gen.sample_iter(&mut rng)
        .take(symmetry)
        .collect();

    let bezier_control_angles = Array::from_shape_fn((time_steps, symmetry, rad_steps),
        |(t, angle_step, rad_step)|
        // linear interpolation between start and end values for angle
        bezier_control_angles_start[angle_step]
        + (bezier_control_angles_end[angle_step] - bezier_control_angles_start[angle_step])
            * (rad_step as f64 / rad_steps as f64)
        // increment evenly so that after time_steps steps, we've made a full circle
        + t as f64 * (2.0 * PI)/(time_steps as f64)
        );

    let first_control_points = Array::from_shape_fn((time_steps, symmetry, rad_steps),
        |(t, angle_step, rad_step)|
        (
            bezier_endpoints[[angle_step, rad_step]].0 
                + control_radius(radii[rad_step], symmetry)
                    * bezier_control_angles[[t, angle_step, rad_step]].cos(),
            bezier_endpoints[[angle_step, rad_step]].1
                + control_radius(radii[rad_step], symmetry)
                    * bezier_control_angles[[t, angle_step, rad_step]].sin(),
            )
    );

    let second_control_points = Array::from_shape_fn((time_steps, symmetry, rad_steps),
        |(t, angle_step, rad_step)| {
            let angle_step_inc = (angle_step+1) % symmetry;
        (
            bezier_endpoints[[angle_step, rad_step]].0 
                - control_radius(radii[rad_step], symmetry)
                    * bezier_control_angles[[t, angle_step_inc, rad_step]].cos(),
            bezier_endpoints[[angle_step, rad_step]].1
                - control_radius(radii[rad_step], symmetry)
                    * bezier_control_angles[[t, angle_step_inc, rad_step]].sin(),
            )
        }
    );

    println!("Rendering frames...");

    let mut frames: Vec<PNGImage> = Vec::new();

    for t in 0..time_steps {
        println!("-> Frame {}", t);
        let mut img = RgbaImage::from_pixel(width, height, Rgba([0,0,0,255]));
        let all_bezier_curves: Vec<_> = izip!(
            bezier_endpoints.iter(),
            first_control_points.index_axis(Axis(0), t).into_iter(),
            second_control_points.index_axis(Axis(0), t).into_iter(),
            bezier_endpoints_2.iter())
            .map(|(start, c1, c2, end)|
                Curve{
                start_point: Coord2(start.0, start.1),
                end_point: Coord2(end.0, end.1),
                control_points: (Coord2(c1.0, c1.1), Coord2(c2.0, c2.1))})
            .collect();
    
        for r in rendering_passes {
            let noise = r.0;
            let color = r.1;
            let angle_gen = Uniform::new_inclusive(-1.0*noise, noise).unwrap();
            for c in all_bezier_curves.iter() {
                draw_curve(&mut img, c, dots, angle_gen, &mut rng, &color);
            }
        }

        frames.push(apng::load_dynamic_image(DynamicImage::ImageRgba8(img)).unwrap()); 
    }

    println!("Rendering APNG...");
    let path = Path::new(r"out.png");
    let mut out = BufWriter::new(File::create(path).unwrap());

    let config = apng::create_config(&frames, None).unwrap();
    let mut encoder = Encoder::new(&mut out, config).unwrap();
    let frame = Frame {
        delay_num: Some(1),
        delay_den: Some(24),
        ..Default::default()
    };

    encoder.encode_all(frames, Some(&frame)).unwrap();
}
