//! Measures the CPU cost of drawing: `cargo run --release --features 3d --example
//! draw_benchmark -- <scenario>`, with scenario one of `sprites`, `sprites_batched`,
//! `sprites_alternating`, `meshes2d`, `text`, `instanced2d`, `instanced2d_update_few`, `cubes3d`,
//! `cubes3d_batched` or `instanced3d`. The `_batched` variants turn on canvas batching.
//!
//! Each scenario runs several times per frame and prints the average time to record and finish
//! its canvas, and the frame time, per run. Vsync is off, but some platforms (macOS) keep it on
//! anyway: when a frame takes less than a display refresh, the frame time shows the refresh
//! rate instead, and the CPU may slow down while waiting. Compare `draw+finish` times.
use ggez::glam::{Quat, Vec2, Vec3};
use ggez::graphics::{
    Camera3d, Canvas, Canvas3d, Color, DrawMode, DrawParam, DrawParam3d, Image, InstanceArray,
    InstanceArray3d, Mesh, Mesh3d, Mesh3dBuilder, Text,
};
use ggez::{conf, event, Context, GameResult};
use std::time::{Duration, Instant};

const WARMUP_FRAMES: u32 = 30;
/// Each scenario runs this many times per frame, so the CPU stays busy (no idle time for the OS
/// to lower clocks while waiting for vsync) and results are per repeat.
const REPEATS: u32 = 8;
const MEASURED_FRAMES: u32 = 100;

struct Bench {
    scenario: String,
    images: [Image; 2],
    circle: Mesh,
    texts: Vec<Text>,
    instances: InstanceArray,
    update_few_arrays: Vec<InstanceArray>,
    cube: Mesh3d,
    cubes: InstanceArray3d,
    frame: u32,
    draw_time: Duration,
    frame_time: Duration,
    last_frame: Instant,
}

impl event::EventHandler for Bench {
    fn update(&mut self, _ctx: &mut Context) -> GameResult {
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let now = Instant::now();
        if self.frame >= WARMUP_FRAMES {
            self.frame_time += now - self.last_frame;
        }
        self.last_frame = now;
        let start = Instant::now();
        let time = self.frame as f32 * 0.01;
        for repeat in 0..REPEATS {
            match self.scenario.as_str() {
                "sprites" | "sprites_batched" | "sprites_alternating" => {
                    let alternate = self.scenario == "sprites_alternating";
                    let mut canvas = Canvas::from_frame(ctx, Color::BLACK);
                    canvas.set_batching(self.scenario == "sprites_batched");
                    for index in 0..10_000 {
                        let image = &self.images[if alternate { index % 2 } else { 0 }];
                        let x = (index % 100) as f32 * 8.0 + time;
                        let y = (index / 100) as f32 * 6.0;
                        canvas.draw(image, DrawParam::new().dest(Vec2::new(x, y)));
                    }
                    canvas.finish(ctx)?;
                }
                "meshes2d" => {
                    let mut canvas = Canvas::from_frame(ctx, Color::BLACK);
                    for index in 0..10_000 {
                        let x = (index % 100) as f32 * 8.0 + time;
                        let y = (index / 100) as f32 * 6.0;
                        canvas.draw(&self.circle, DrawParam::new().dest(Vec2::new(x, y)));
                    }
                    canvas.finish(ctx)?;
                }
                "text" => {
                    let mut canvas = Canvas::from_frame(ctx, Color::BLACK);
                    for (index, text) in self.texts.iter().enumerate() {
                        let x = (index % 20) as f32 * 40.0;
                        let y = (index / 20) as f32 * 24.0 + time;
                        canvas.draw(text, DrawParam::new().dest(Vec2::new(x, y)));
                    }
                    canvas.finish(ctx)?;
                }
                "instanced2d" => {
                    self.instances.set((0..100_000).map(|index| {
                        let x = (index % 400) as f32 * 2.0 + time;
                        let y = (index / 400) as f32 * 2.0;
                        DrawParam::new()
                            .dest(Vec2::new(x, y))
                            .scale(Vec2::splat(0.1))
                    }));
                    let mut canvas = Canvas::from_frame(ctx, Color::BLACK);
                    canvas.draw(&self.instances, DrawParam::new());
                    canvas.finish(ctx)?;
                }
                "instanced2d_update_few" => {
                    // 100,000 instances set once; then 100 of them change each frame. Each run has
                    // its own array: a second change to one array in a frame gets new buffers.
                    let instances = &mut self.update_few_arrays[repeat as usize];
                    if instances.instances().is_empty() {
                        instances.set((0..100_000).map(|index| {
                            let x = (index % 400) as f32 * 2.0;
                            let y = (index / 400) as f32 * 2.0;
                            DrawParam::new()
                                .dest(Vec2::new(x, y))
                                .scale(Vec2::splat(0.1))
                        }));
                    }
                    for index in 0..100_u32 {
                        let moved_index = (self.frame * 100 + index) % 100_000;
                        instances.update(
                            moved_index,
                            DrawParam::new()
                                .dest(Vec2::new(time * 10.0, index as f32))
                                .scale(Vec2::splat(0.1)),
                        );
                    }
                    let mut canvas = Canvas::from_frame(ctx, Color::BLACK);
                    canvas.draw(&*instances, DrawParam::new());
                    canvas.finish(ctx)?;
                }
                "cubes3d" | "cubes3d_batched" => {
                    let mut canvas = Canvas3d::from_frame(ctx, Color::BLACK);
                    canvas.set_batching(self.scenario == "cubes3d_batched");
                    canvas.set_projection(camera_matrix());
                    for index in 0..10_000 {
                        let position = Vec3::new((index % 100) as f32, 0.0, (index / 100) as f32);
                        canvas.draw(
                            &self.cube,
                            DrawParam3d::default()
                                .position(position)
                                .rotation(Quat::from_rotation_y(time + index as f32)),
                        );
                    }
                    canvas.finish(ctx)?;
                }
                "instanced3d" => {
                    self.cubes.set((0..100_000).map(|index| {
                        let position = Vec3::new((index % 316) as f32, 0.0, (index / 316) as f32);
                        DrawParam3d::default()
                            .position(position)
                            .rotation(Quat::from_rotation_y(time + index as f32))
                    }));
                    let mut canvas = Canvas3d::from_frame(ctx, Color::BLACK);
                    canvas.set_projection(camera_matrix());
                    canvas.draw(&self.cubes, DrawParam3d::default());
                    canvas.finish(ctx)?;
                }
                other => {
                    return Err(ggez::GameError::CustomError(format!(
                        "unknown scenario '{other}'"
                    )))
                }
            }
        }
        if self.frame >= WARMUP_FRAMES {
            self.draw_time += start.elapsed();
        }
        self.frame += 1;
        if self.frame == WARMUP_FRAMES + MEASURED_FRAMES {
            let frames = (MEASURED_FRAMES * REPEATS) as f64;
            println!(
                "{:<20} draw+finish {:>7.3} ms   frame {:>7.3} ms",
                self.scenario,
                self.draw_time.as_secs_f64() * 1000.0 / frames,
                self.frame_time.as_secs_f64() * 1000.0 / frames
            );
            ctx.request_quit();
        }
        Ok(())
    }
}

fn camera_matrix() -> ggez::mint::ColumnMatrix4<f32> {
    let mut camera = Camera3d::default();
    camera.transform.position = Vec3::new(-20.0, 30.0, -20.0).into();
    camera.transform.yaw = 45.0_f32.to_radians();
    camera.transform.pitch = -35.0_f32.to_radians();
    camera.to_matrix()
}

fn main() -> GameResult {
    let scenario = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "sprites".to_string());
    let builder = ggez::ContextBuilder::new("draw_benchmark", "ggez")
        .window_setup(conf::WindowSetup::default().vsync(false))
        .window_mode(conf::WindowMode::default().dimensions(800.0, 600.0));
    event::run(builder, move |ctx| {
        let cube = Mesh3dBuilder::new().cube(Vec3::splat(0.5)).build(ctx);
        Ok(Bench {
            images: [
                Image::from_color(ctx, 4, 4, Some(Color::WHITE)),
                Image::from_color(ctx, 4, 4, Some(Color::RED)),
            ],
            circle: Mesh::new_circle(ctx, DrawMode::fill(), Vec2::ZERO, 3.0, 0.5, Color::GREEN)?,
            texts: (0..500)
                .map(|index| Text::new(format!("t{index}")))
                .collect(),
            instances: InstanceArray::new(ctx, None),
            update_few_arrays: (0..REPEATS)
                .map(|_| InstanceArray::new(ctx, None))
                .collect(),
            cubes: InstanceArray3d::new(ctx, None, cube.clone()),
            cube,
            scenario: scenario.clone(),
            frame: 0,
            draw_time: Duration::ZERO,
            frame_time: Duration::ZERO,
            last_frame: Instant::now(),
        })
    })
}
