//! Truer water's measures (part R4, `docs/superpowers/plans/water-fixes/r4-truer-water.md`): the
//! December review's pour, wide pour and draining pool, measured the same way at every detail. All
//! are measuring runs, by hand, in release, one at a time:
//!
//! `cargo test --release -p bpe-water --test truer -- --ignored --nocapture --test-threads=1 streams`
//!
//! - `WATER_CELLS=3,2,1.5` the cell sizes, `WATER_SECONDS`, `WATER_PULL` the Surface pull,
//!   `WATER_WIDTH` the pour's width; `BPE_WATER_*` replace the engine's numbers
//!   (`BPE_WATER_SKIN_MOST=32 BPE_WATER_AIR_ENCLOSED=0` plays the water as it was before part R4).

use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use bpe_water::draw::{Plain, PlainGpu, PlainLook, View, sets};
use bpe_water::drops::numbers::FRAME;
use bpe_water::scenes::{self, CAVERN, Running, Scene};
use bpe_water::{Drop, Layout, Numbers, SolidField, WaterGpu};
use glam::Vec2;

fn list<T: std::str::FromStr>(name: &str, or: &str) -> Vec<T> {
    let asked = std::env::var(name).unwrap_or_else(|_| or.into());
    asked.split(',').filter_map(|s| s.trim().parse().ok()).collect()
}

fn num<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or)
}

fn card() -> std::sync::Arc<WaterGpu> {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    let info = device.adapter_info();
    println!("# card\t{}\t{:?}\t{}", info.name, info.backend, info.driver_info);
    WaterGpu::new(&device, &queue)
}

fn with_pull(mut scene: Scene) -> Scene {
    for feel in &mut scene.feels {
        feel.surface_pull = num("WATER_PULL", feel.surface_pull);
    }
    scene
}

/// The liquid drops' places, world pixels.
fn liquid(drops: &[Drop], layout: &Layout) -> Vec<Vec2> {
    drops.iter().filter(|d| !d.is_air()).map(|d| layout.to_world(Vec2::from(d.x))).collect()
}

/// The drops joined to the spout (each within `link` pixels of one already joined, from the drops
/// within two spacings under the spout across its width): the lowest one's y.
fn joined_to_spout(points: &[Vec2], spout: Vec2, width: f32, link: f32) -> Option<f32> {
    let key = |p: Vec2| ((p.x / link).floor() as i32, (p.y / link).floor() as i32);
    let mut bins: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, p) in points.iter().enumerate() {
        bins.entry(key(*p)).or_default().push(k);
    }
    let mut seen = vec![false; points.len()];
    let mut queue = VecDeque::new();
    for (k, p) in points.iter().enumerate() {
        if (p.y - spout.y) >= -link && (p.y - spout.y) <= 2.0 * link && (p.x - spout.x).abs() <= 0.5 * width + link {
            seen[k] = true;
            queue.push_back(k);
        }
    }
    let mut lowest: Option<f32> = None;
    while let Some(k) = queue.pop_front() {
        let p = points[k];
        lowest = Some(lowest.map_or(p.y, |l: f32| l.max(p.y)));
        let (bx, by) = key(p);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(list) = bins.get(&(bx + dx, by + dy)) {
                    for &j in list {
                        if !seen[j] && points[j].distance_squared(p) <= link * link {
                            seen[j] = true;
                            queue.push_back(j);
                        }
                    }
                }
            }
        }
    }
    lowest
}

/// The plain drawing of `run` on a whole screen, full size (1080 x 1920, world pixel (x, y) at
/// (x + 540, y + 960)).
fn drawn(plain: &mut Plain, run: &Running) -> Vec<u8> {
    plain.draw(&run.water.drop_buffers(), &View::screen(1.0), &PlainLook::default());
    plain.read()
}

/// How far down the drawn liquid stays joined to the spout: the lowest world y of the liquid's
/// pixels (blue) joined through each other (8 ways) to the spout's row.
fn drawn_join(pixels: &[u8], spout: Vec2, width: f32) -> f32 {
    let (w, h) = (1080i32, 1920i32);
    let wet = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        let k = 4 * (y * w + x) as usize;
        let (r, b) = (i32::from(pixels[k]), i32::from(pixels[k + 2]));
        b > 150 && b > r + 60
    };
    let mut seen = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
    let row = (spout.y + 960.0 + 3.0) as i32;
    for x in ((spout.x - 0.5 * width) as i32 + 540)..=((spout.x + 0.5 * width) as i32 + 540) {
        if wet(x, row) {
            seen[(row * w + x) as usize] = true;
            queue.push_back((x, row));
        }
    }
    let mut lowest = row;
    while let Some((x, y)) = queue.pop_front() {
        lowest = lowest.max(y);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (a, b) = (x + dx, y + dy);
                if wet(a, b) && !seen[(b * w + a) as usize] {
                    seen[(b * w + a) as usize] = true;
                    queue.push_back((a, b));
                }
            }
        }
    }
    lowest as f32 - 960.0
}

/// The pool's top: the highest 4 px row from which every row down to the floor is at least half
/// covered across the cavern (each drop counting a spacing across).
fn pool_top(points: &[Vec2], spacing: f32) -> f32 {
    let (r, mid) = CAVERN;
    let floor = mid + r;
    let rows = ((floor + 960.0) / 4.0).ceil() as usize;
    let mut cover = vec![0.0f32; rows + 1];
    for p in points {
        let k = ((p.y + 960.0) / 4.0).floor();
        if k >= 0.0 && (k as usize) <= rows {
            cover[k as usize] += spacing * spacing / 4.0;
        }
    }
    let width_at = |y: f32| {
        // (The stadium's width at y.)
        let d = (y.abs() - mid).max(0.0);
        2.0 * (r * r - d * d).max(0.0).sqrt()
    };
    let mut top = floor;
    for k in (0..rows).rev() {
        let y = k as f32 * 4.0 - 960.0 + 2.0;
        let w = width_at(y);
        if w < 8.0 {
            continue;
        }
        if cover[k] / w >= 0.5 {
            top = y - 2.0;
        } else {
            break;
        }
    }
    top
}

/// The review's pour at each detail: how far down the stream stays joined to its spout (its lowest
/// joined drop) as a share of the fall from the spout to the pool's top, every quarter second, and the
/// pace. `WATER_LINK` the joining distance in drop spacings (1.5).
#[test]
#[ignore = "a measuring run: by hand"]
fn streams() {
    let gpu = card();
    let seconds: f32 = num("WATER_SECONDS", 4.0);
    let width: f32 = num("WATER_WIDTH", 40.0);
    let link_spacings: f32 = num("WATER_LINK", 3.0);
    let drawing = PlainGpu::new(gpu.device(), gpu.queue());
    let from: f32 = num("WATER_FROM", 1.5);
    println!("# cell\tt\tdrawn joined to y\tdrops joined to y\tpool top\tdrawn share\tsteps\tdrops\twall s");
    for cell in list::<f32>("WATER_CELLS", "3,2,1.5") {
        // (`WATER_OPEN=1`: the stream alone, falling out of the bottom of a narrow column.)
        let open = num("WATER_OPEN", 0u32) != 0;
        let scene = with_pull(if open { scenes::review_stream(cell, width) } else { scenes::review_pour(cell, width) });
        let spout = scene.pours[0].place;
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        run.water.set_edges_shut(!open);
        let layout = run.water.layout();
        let least = bpe_water::drops::LEAST_WALL * cell;
        let carved = SolidField::build_least(scene.layout, &sets::carved(&scene.solids, least), least);
        let mut plain = Plain::new(drawing.clone(), &carved, run.water.numbers().wall_off);
        let spacing = 0.5 * cell;
        let mut wall = 0.0f64;
        let mut shares = Vec::new();
        let mut steps = 0u64;
        let mut frames = 0u64;
        let mut t = 0.25f32;
        while t <= seconds + 1e-4 {
            let at = Instant::now();
            let until = (t / FRAME).round() as u32;
            while run.water.frames() < until {
                run.frame();
                steps += u64::from(run.water.steps_last_frame());
                frames += 1;
            }
            run.water.wait();
            wall += at.elapsed().as_secs_f64();
            let drops = run.water.read();
            let points = liquid(&drops, &layout);
            let top = pool_top(&points, spacing);
            let low = joined_to_spout(&points, spout, width, link_spacings * spacing).unwrap_or(spout.y);
            let pixels = drawn(&mut plain, &run);
            let seen = drawn_join(&pixels, spout, width);
            // (`WATER_OUT` and `WATER_SHOT_AT` (seconds): the drawing's middle 300 px, saved.)
            if let Ok(out) = std::env::var("WATER_OUT")
                && list::<f32>("WATER_SHOT_AT", "").iter().any(|s| (s - t).abs() < 1e-3)
            {
                let (x0, w) = (390usize, 300usize);
                let crop: Vec<u8> = (0..1920usize)
                    .flat_map(|y| pixels[4 * (y * 1080 + x0)..4 * (y * 1080 + x0 + w)].to_vec())
                    .collect();
                let pull = num("WATER_PULL", 0.5f32);
                let path = std::path::Path::new(&out).join(format!("stream-c{cell}-p{pull}-t{t}.png"));
                bpe_water::probe::save_png(&path, &crop, w as u32, 1920).expect("the stream");
            }
            let share = ((seen - spout.y) / (top - spout.y)).clamp(0.0, 1.0);
            if t >= from - 1e-4 {
                shares.push(share);
            }
            println!(
                "{cell}\t{t:.2}\t{seen:.0}\t{low:.0}\t{top:.0}\t{share:.3}\t{:.1}\t{}\t{wall:.1}",
                steps as f64 / frames.max(1) as f64,
                points.len()
            );
            t += 0.25;
        }
        shares.sort_by(f32::total_cmp);
        let median = shares.get(shares.len() / 2).copied().unwrap_or(0.0);
        let mean = shares.iter().sum::<f32>() / shares.len().max(1) as f32;
        println!(
            "# {cell} px\tjoined share from {from} s: median {median:.3}, mean {mean:.3}\tsteps a frame {:.1}\twall {wall:.1} s for {seconds} s",
            steps as f64 / frames.max(1) as f64
        );
    }
}

/// The review's draining pool: the share of the liquid under the floor each second.
#[test]
#[ignore = "a measuring run: by hand"]
fn drains() {
    let gpu = card();
    let seconds: f32 = num("WATER_SECONDS", 6.0);
    for cell in list::<f32>("WATER_CELLS", "3,2,1.5") {
        let scene = with_pull(scenes::review_gap(cell));
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let layout = run.water.layout();
        let at = Instant::now();
        let mut line = format!("{cell} px");
        for s in 1..=(seconds.round() as u32) {
            run.run_to(s as f32);
            let points = liquid(&run.water.read(), &layout);
            let under = points.iter().filter(|p| p.y > 30.0).count();
            line += &format!("\t{s} s {:.3}", under as f32 / points.len().max(1) as f32);
        }
        println!("{line}\twall {:.1} s", at.elapsed().as_secs_f64());
    }
}

/// How long the review's pour (`WATER_WIDTH`, into the cavern) takes to play on this card at each of
/// `WATER_CELLS` and `WATER_PULLS` (Surface pull): `WATER_SECONDS` of water, the wall seconds for each
/// second of it, as a final takes (step 1: the time grows with the slider).
#[test]
#[ignore = "a measuring run: by hand"]
fn timing() {
    let gpu = card();
    let seconds: f32 = num("WATER_SECONDS", 4.0);
    let width: f32 = num("WATER_WIDTH", 40.0);
    println!("# cell\tSurface pull\tsteps a frame\tdrops\twall s\twall s a second of water");
    for cell in list::<f32>("WATER_CELLS", "2,1.5") {
        for pull in list::<f32>("WATER_PULLS", "0.2,0.5,1") {
            let mut scene = scenes::review_pour(cell, width);
            for feel in &mut scene.feels {
                feel.surface_pull = pull;
            }
            let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
            let until = (seconds / FRAME).round() as u32;
            let at = Instant::now();
            let mut steps = 0u64;
            while run.water.frames() < until {
                run.frame();
                steps += u64::from(run.water.steps_last_frame());
            }
            // (Reading the drops waits for the card to finish.)
            let drops = run.water.read().len();
            let wall = at.elapsed().as_secs_f64();
            println!(
                "{cell}\t{pull}\t{:.1}\t{drops}\t{wall:.1}\t{:.2}",
                steps as f64 / f64::from(until.max(1)),
                wall / f64::from(seconds)
            );
        }
    }
}

/// The review's wide pour: the pool's holes (4 px squares in the cavern under `WATER_HOLES_FROM` (y,
/// -600: under the tap's mouth) that no liquid drop reaches, which the open air at the cavern's top
/// does not reach through other such squares) and the air in it, every tenth of a second, and how
/// much of the holes has been a hole for over a second; the same for the empty holes (squares with no
/// air drop either: the ragged black holes the review saw).
#[test]
#[ignore = "a measuring run: by hand"]
fn pockets() {
    let gpu = card();
    let seconds: f32 = num("WATER_SECONDS", 6.0);
    let width: f32 = num("WATER_WIDTH", 120.0);
    let px = 4.0f32;
    let (cols, rows) = ((1080.0 / px) as usize, (1920.0 / px) as usize);
    println!(
        "# cell\tt\tholes px2\tover 1 s px2\toldest s\tair drops\tpool top\tsteps\tholes with air px2\t\
         empty px2\tempty over 1 s px2\toldest empty s"
    );
    let from: f32 = num("WATER_HOLES_FROM", -600.0);
    for cell in list::<f32>("WATER_CELLS", "3") {
        let scene = with_pull(scenes::review_pour(cell, width));
        let mut run: Running = scene.start(&gpu, Numbers::from_env_for(cell));
        let layout = run.water.layout();
        let open: Vec<bool> = (0..cols * rows)
            .map(|k| {
                let p = Vec2::new((k % cols) as f32 * px - 540.0 + 0.5 * px, (k / cols) as f32 * px - 960.0 + 0.5 * px);
                run.field.at(p) > 0.5 * px
            })
            .collect();
        // (Holes are counted only 8 px and more off the rock: the liquid rests a little off a face,
        // so the squares along it are a sliver no drop is in, not a hole.)
        let inner: Vec<bool> = (0..cols * rows)
            .map(|k| {
                let p = Vec2::new((k % cols) as f32 * px - 540.0 + 0.5 * px, (k / cols) as f32 * px - 960.0 + 0.5 * px);
                run.field.at(p) > 8.0
            })
            .collect();
        let mut age = vec![0u32; cols * rows];
        let mut empty_age = vec![0u32; cols * rows];
        // (Squares that held air drops this tenth of a second.)
        let mut aired = vec![false; cols * rows];
        let at = Instant::now();
        let mut k = 1u32;
        while (k as f32) * 0.1 <= seconds + 1e-4 {
            let t = k as f32 * 0.1;
            run.run_to(t);
            let drops = run.water.read();
            let mut full = vec![false; cols * rows];
            let mut air = 0usize;
            let mut points = Vec::new();
            for d in &drops {
                let p = layout.to_world(Vec2::from(d.x));
                // (Air drops are not liquid: a pocket full of air is still a hole until it rises.)
                if d.is_air() {
                    air += 1;
                    let (c, r) = (((p.x + 540.0) / px).floor(), ((p.y + 960.0) / px).floor());
                    if c >= 0.0 && r >= 0.0 && (c as usize) < cols && (r as usize) < rows {
                        aired[r as usize * cols + c as usize] = true;
                    }
                    continue;
                }
                points.push(p);
                let (c, r) = (((p.x + 540.0) / px).floor(), ((p.y + 960.0) / px).floor());
                if c >= 0.0 && r >= 0.0 && (c as usize) < cols && (r as usize) < rows {
                    full[r as usize * cols + c as usize] = true;
                }
            }
            let top = pool_top(&points, 0.5 * cell);
            // (`WATER_SEAL` squares: the open air does not pass gaps in the liquid that narrow, so a
            // hole that a thread or a crack joins to the air for a moment still counts.)
            let seal: i64 = num("WATER_SEAL", 0i64);
            let walled: Vec<bool> = if seal > 0 {
                (0..cols * rows)
                    .map(|i| {
                        let (c, r) = ((i % cols) as i64, (i / cols) as i64);
                        (-seal..=seal).any(|dy| {
                            (-seal..=seal).any(|dx| {
                                let (x, y) = (c + dx, r + dy);
                                x >= 0
                                    && y >= 0
                                    && (x as usize) < cols
                                    && (y as usize) < rows
                                    && full[y as usize * cols + x as usize]
                            })
                        })
                    })
                    .collect()
            } else {
                full.clone()
            };
            // The open air: every empty square joined to the empty squares over `from` (the cavern's top,
            // which the pool never reaches).
            let mut reached = vec![false; cols * rows];
            let mut queue = VecDeque::new();
            for (i, r) in reached.iter_mut().enumerate() {
                let y = (i / cols) as f32 * px - 960.0;
                if open[i] && !walled[i] && y < from {
                    *r = true;
                    queue.push_back(i);
                }
            }
            while let Some(i) = queue.pop_front() {
                let (c, r) = (i % cols, i / cols);
                let mut near = Vec::with_capacity(4);
                if c > 0 {
                    near.push(i - 1);
                }
                if c + 1 < cols {
                    near.push(i + 1);
                }
                if r > 0 {
                    near.push(i - cols);
                }
                if r + 1 < rows {
                    near.push(i + cols);
                }
                for j in near {
                    if open[j] && !walled[j] && !reached[j] {
                        reached[j] = true;
                        queue.push_back(j);
                    }
                }
            }
            // (And the squares the seal walled off beside the open air: the room along the water's
            // own face is open air, not a hole.)
            if seal > 0 {
                let edge: Vec<usize> = (0..cols * rows).filter(|&i| reached[i]).collect();
                for i in edge {
                    let (c, r) = ((i % cols) as i64, (i / cols) as i64);
                    for dy in -seal..=seal {
                        for dx in -seal..=seal {
                            let (x, y) = (c + dx, r + dy);
                            if x >= 0 && y >= 0 && (x as usize) < cols && (y as usize) < rows {
                                let j = y as usize * cols + x as usize;
                                if open[j] && !full[j] {
                                    reached[j] = true;
                                }
                            }
                        }
                    }
                }
            }
            let (mut holes, mut old, mut oldest, mut with_air) = (0usize, 0usize, 0u32, 0usize);
            let (mut empty, mut empty_old, mut empty_oldest) = (0usize, 0usize, 0u32);
            // (Only under `from`: the tap's mouth keeps holes of its own, a thin film's, which part R4
            // leaves.)
            let pool_from = (((from + 960.0) / px).max(0.0) as usize).min(rows);
            for i in 0..cols * rows {
                let hole = i / cols >= pool_from && inner[i] && !full[i] && !reached[i];
                age[i] = if hole { age[i] + 1 } else { 0 };
                empty_age[i] = if hole && !aired[i] { empty_age[i] + 1 } else { 0 };
                if hole {
                    holes += 1;
                    with_air += usize::from(aired[i]);
                    oldest = oldest.max(age[i]);
                    if age[i] > 10 {
                        old += 1;
                    }
                }
                if empty_age[i] > 0 {
                    empty += 1;
                    empty_oldest = empty_oldest.max(empty_age[i]);
                    if empty_age[i] > 10 {
                        empty_old += 1;
                    }
                }
            }
            if let Ok(out) = std::env::var("WATER_OUT")
                && list::<u32>("WATER_DOTS_AT", "").contains(&k)
            {
                let (pixels, w, h) = bpe_water::probe::picture(&drops, &run.field, num("WATER_DOTS_SCALE", 1.0));
                let path = std::path::Path::new(&out).join(format!("pockets-c{cell}-t{k}.png"));
                bpe_water::probe::save_png(&path, &pixels, w, h).expect("the dots");
                // (And the holes by age: empty red a second and older, orange younger; with air, purple
                // a second and older, lilac younger; liquid blue.)
                let map: Vec<u8> = (0..cols * rows)
                    .flat_map(|i| {
                        if empty_age[i] > 10 {
                            [230, 40, 40, 255]
                        } else if empty_age[i] > 0 {
                            [240, 160, 40, 255]
                        } else if age[i] > 10 {
                            [140, 60, 200, 255]
                        } else if age[i] > 0 {
                            [200, 160, 240, 255]
                        } else if full[i] {
                            [60, 110, 200, 255]
                        } else if open[i] {
                            [30, 30, 34, 255]
                        } else {
                            [200, 200, 200, 255]
                        }
                    })
                    .collect();
                let path = std::path::Path::new(&out).join(format!("holes-c{cell}-t{k}.png"));
                bpe_water::probe::save_png(&path, &map, cols as u32, rows as u32).expect("the holes");
            }
            if k.is_multiple_of(5) {
                println!(
                    "{cell}\t{t:.1}\t{:.0}\t{:.0}\t{:.1}\t{air}\t{top:.0}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.1}",
                    holes as f32 * px * px,
                    old as f32 * px * px,
                    oldest as f32 * 0.1,
                    run.water.steps_last_frame(),
                    with_air as f32 * px * px,
                    empty as f32 * px * px,
                    empty_old as f32 * px * px,
                    empty_oldest as f32 * 0.1
                );
            }
            k += 1;
        }
        println!("# {cell} px\twall {:.1} s", at.elapsed().as_secs_f64());
    }
}

/// A thin pour (`WATER_CELLS_WIDE` cells wide, a whole screen down, `scenes::thin_pour`) at the steps
/// `BPE_WATER_FLOOR` / `BPE_WATER_MOST_STEPS` ask: each frame, the fastest sideways speed, how far
/// any drop is above the spout, and the steps.
#[test]
#[ignore = "a measuring run: by hand"]
fn calm() {
    let gpu = card();
    let frames: u32 = num("WATER_FRAMES", 20);
    let wide: f32 = num("WATER_CELLS_WIDE", 7.0);
    println!("# cell\tframe\tsideways px/s\tabove spout px\tdrops\tsteps");
    for cell in list::<f32>("WATER_CELLS", "3") {
        let mut scene = scenes::thin_pour(cell, wide);
        for feel in &mut scene.feels {
            feel.surface_pull = num("WATER_PULL", 0.5);
        }
        scene.pours[0].until = num("WATER_UNTIL", scene.pours[0].until);
        scene.pours[0].speed = num("WATER_SPEED", scene.pours[0].speed);
        scene.gravity *= num("WATER_GRAVITY", 1.0f32);
        let pour = scene.pours[0];
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let (mut worst_side, mut worst_up) = (0.0f32, 0.0f32);
        for frame in 0..frames {
            run.frame();
            let layout = run.water.layout();
            let (mut side, mut up) = (0.0f32, 0.0f32);
            let drops = run.water.read();
            for d in &drops {
                let at = layout.to_world(Vec2::from(d.x));
                side = side.max(d.v[0].abs() * layout.cell);
                up = up.max(pour.place.y - at.y);
            }
            worst_side = worst_side.max(side);
            worst_up = worst_up.max(up);
            if let Ok(out) = std::env::var("WATER_OUT")
                && list::<u32>("WATER_DOTS_AT", "").contains(&frame)
            {
                let (pixels, w, h) = bpe_water::probe::picture(&drops, &run.field, num("WATER_DOTS_SCALE", 4.0));
                let path = std::path::Path::new(&out).join(format!("calm-c{cell}-f{frame}.png"));
                bpe_water::probe::save_png(&path, &pixels, w, h).expect("the dots");
            }
            println!("{cell}\t{frame}\t{side:.0}\t{up:.1}\t{}\t{}", drops.len(), run.water.steps_last_frame());
        }
        println!("# {cell} px\tworst sideways {worst_side:.0} px/s\tworst above {worst_up:.1} px");
    }
}

/// A blob set on a floor (`scenes::blob`, `WATER_SIDE` px, Wetting `WATER_WETTING`) at the steps
/// `BPE_WATER_FLOOR` / `BPE_WATER_MOST_STEPS` ask: each frame, the fastest drop and the steps.
#[test]
#[ignore = "a measuring run: by hand"]
fn rest() {
    let gpu = card();
    let frames: u32 = num("WATER_FRAMES", 30);
    let side: f32 = num("WATER_SIDE", 60.0);
    for cell in list::<f32>("WATER_CELLS", "3") {
        let mut scene = scenes::blob(cell, side, num("WATER_WETTING", 0.5));
        for feel in &mut scene.feels {
            feel.surface_pull = num("WATER_PULL", 0.5);
        }
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let mut worst = 0.0f32;
        for frame in 0..frames {
            run.frame();
            let layout = run.water.layout();
            let drops = run.water.read();
            let fastest = drops.iter().map(|d| glam::Vec2::from(d.v).length() * layout.cell).fold(0.0f32, f32::max);
            worst = worst.max(fastest);
            if frame % 5 == 4 {
                println!("{cell}\t{frame}\t{fastest:.0}\t{}\t{}", drops.len(), run.water.steps_last_frame());
            }
        }
        println!("# {cell} px\tfastest {worst:.0} px/s");
    }
}

/// A still box's pool at `WATER_CELLS` (default 3): the share of its height it keeps after
/// `WATER_SECONDS` (default 2) and how fast its drops still move (`WATER_LEVEL`, default 0.6).
#[test]
#[ignore = "a measure for part R4, not a check"]
fn keeps() {
    let gpu = card();
    for cell in list::<f32>("WATER_CELLS", "3") {
        let scene = scenes::still_box(cell, num("WATER_LEVEL", 0.6));
        let floor = 450.0 - 0.5 * cell.max(3.0);
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let layout = run.water.layout();
        let top = |drops: &[bpe_water::Drop]| {
            drops.iter().map(|d| layout.to_world(glam::Vec2::from(d.x)).y).fold(f32::MAX, f32::min)
        };
        let top0 = top(&run.water.read());
        let seconds: f32 = num("WATER_SECONDS", 2.0);
        let frames = (seconds * 60.0).round() as u32;
        for frame in 0..frames {
            run.frame();
            if frame % 30 == 29 {
                let drops = run.water.read();
                let kept = (floor - top(&drops)) / (floor - top0);
                let rms = (drops.iter().map(|d| glam::Vec2::from(d.v).length_squared()).sum::<f32>()
                    / drops.len().max(1) as f32)
                    .sqrt()
                    * layout.cell;
                println!("{cell}\t{frame}\tkept {kept:.4}\trms {rms:.1}\tsteps {}", run.water.steps_last_frame());
            }
        }
    }
}

/// A still pool (`scenes::pool_with_hole`) with a round hole `WATER_HOLE` px across (default 200) at
/// `WATER_CELLS` (default 6): every quarter second, the air drops, the empty room under the pool's
/// top (4 px squares no liquid drop is in, not joined to the air over it), and where that room's
/// middle and top are; dots by `WATER_OUT` at the quarter seconds `WATER_DOTS_AT`.
#[test]
#[ignore = "a measure for part R4, not a check"]
fn hole() {
    let gpu = card();
    let seconds: f32 = num("WATER_SECONDS", 3.0);
    let px = 4.0f32;
    println!("# cell\tt\tair drops\tempty px2\tmiddle y\ttop y\tsteps");
    for cell in list::<f32>("WATER_CELLS", "6") {
        let mut scene = scenes::pool_with_hole(cell, false);
        scene.holes[0].radius = 0.5 * num("WATER_HOLE", 200.0f32);
        scene.holes[0].centre.y = num("WATER_HOLE_Y", scene.holes[0].centre.y);
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let layout = run.water.layout();
        let (cols, rows) = ((600.0 / px) as usize, (900.0 / px) as usize);
        let top0 = 450.0 - 540.0;
        for k in 0..=(seconds * 4.0).round() as u32 {
            if k > 0 {
                run.run_to(k as f32 * 0.25);
            }
            let drops = run.water.read();
            let mut full = vec![false; cols * rows];
            let mut air = 0;
            for d in &drops {
                if d.is_air() {
                    air += 1;
                    continue;
                }
                let p = layout.to_world(Vec2::from(d.x));
                let (c, r) = (((p.x + 300.0) / px).floor(), ((p.y + 450.0) / px).floor());
                if c >= 0.0 && r >= 0.0 && (c as usize) < cols && (r as usize) < rows {
                    full[r as usize * cols + c as usize] = true;
                }
            }
            // (The air over the pool: every empty square joined to the empty row 40 px over its top.)
            let mut reached = vec![false; cols * rows];
            let mut queue = VecDeque::new();
            let seed = (((top0 - 40.0 + 450.0) / px) as usize).min(rows - 1);
            for c in 0..cols {
                let i = seed * cols + c;
                if !full[i] {
                    reached[i] = true;
                    queue.push_back(i);
                }
            }
            while let Some(i) = queue.pop_front() {
                let (c, r) = (i % cols, i / cols);
                let near = [
                    (c > 0).then(|| i - 1),
                    (c + 1 < cols).then(|| i + 1),
                    (r > 0).then(|| i - cols),
                    (r + 1 < rows).then(|| i + cols),
                ];
                for j in near.into_iter().flatten() {
                    if !full[j] && !reached[j] {
                        reached[j] = true;
                        queue.push_back(j);
                    }
                }
            }
            // (Only well inside the box: its walls' own gap is not a hole.)
            let (mut n, mut sy, mut ty) = (0usize, 0.0f32, f32::MAX);
            for r in 0..rows {
                for c in 3..cols - 3 {
                    let i = r * cols + c;
                    let y = r as f32 * px - 450.0 + 0.5 * px;
                    if !full[i] && !reached[i] && y > top0 + 8.0 && y < 440.0 {
                        n += 1;
                        sy += y;
                        ty = ty.min(y);
                    }
                }
            }
            println!(
                "{cell}\t{:.2}\t{air}\t{:.0}\t{:.0}\t{:.0}\t{}",
                k as f32 * 0.25,
                n as f32 * px * px,
                sy / n.max(1) as f32,
                if n > 0 { ty } else { 0.0 },
                run.water.steps_last_frame()
            );
            if let Ok(out) = std::env::var("WATER_OUT")
                && list::<u32>("WATER_DOTS_AT", "").contains(&k)
            {
                let (pixels, w, h) = bpe_water::probe::picture(&drops, &run.field, num("WATER_DOTS_SCALE", 1.0));
                let path = std::path::Path::new(&out).join(format!("hole-c{cell}-q{k}.png"));
                bpe_water::probe::save_png(&path, &pixels, w, h).expect("the dots");
            }
        }
    }
}

/// How strong the skin is at each detail: a 90 x 40 px slab of water (`scenes::blob`'s, lifted
/// off the floor, no gravity) pulls itself round and wobbles; its stretch `(Ixx - Iyy) / (Ixx + Iyy)`
/// each frame, and the time between its first crossings of nothing (half a wobble, which goes as
/// `sqrt(rho R^3 / sigma)`): the same at every detail if Surface pull is the same tension at every
/// detail. `WATER_CELLS` (default 6,4,3,2), `WATER_PULL` (0.5), `WATER_FRAMES` (90).
#[test]
#[ignore = "a measure for part R4, not a check"]
fn wobble() {
    let gpu = card();
    let frames: u32 = num("WATER_FRAMES", 90);
    let (w, h) = (num("WATER_SLAB_W", 90.0f32), num("WATER_SLAB_H", 40.0f32));
    for cell in list::<f32>("WATER_CELLS", "6,4,3,2") {
        let mut scene = scenes::blob(cell, 60.0, 0.5);
        scene.gravity = Vec2::ZERO;
        scene.fills = vec![(Vec2::new(-0.5 * w, -0.5 * h), Vec2::new(0.5 * w, 0.5 * h))];
        for feel in &mut scene.feels {
            feel.surface_pull = num("WATER_PULL", 0.5);
        }
        let mut run = scene.start(&gpu, Numbers::from_env_for(cell));
        let layout = run.water.layout();
        let mut series = Vec::new();
        let mut line = format!("{cell} px");
        for frame in 0..frames {
            run.frame();
            let points = liquid(&run.water.read(), &layout);
            let n = points.len().max(1) as f32;
            let mid = points.iter().copied().sum::<Vec2>() / n;
            let (mut xx, mut yy) = (0.0f32, 0.0f32);
            for p in &points {
                let d = *p - mid;
                xx += d.x * d.x;
                yy += d.y * d.y;
            }
            let s = (xx - yy) / (xx + yy).max(1e-6);
            series.push(s);
            if frame % 3 == 2 {
                line += &format!(" {s:.2}");
            }
        }
        // (The first two times the stretch crosses nothing, between frames.)
        let mut crossings = Vec::new();
        for k in 1..series.len() {
            let (a, b) = (series[k - 1], series[k]);
            if (a > 0.0) != (b > 0.0) {
                crossings.push((k as f32 - 1.0 + a / (a - b)) * FRAME);
            }
        }
        let half = if crossings.len() >= 2 { crossings[1] - crossings[0] } else { f32::NAN };
        println!("{line}");
        println!(
            "# {cell} px\tfirst crossing {:.3} s\thalf a wobble {half:.3} s\tsteps {}",
            crossings.first().copied().unwrap_or(f32::NAN),
            run.water.steps_last_frame()
        );
    }
}
