use yofi::config::Config;
use yofi::mode::Mode;
use yofi::state::State;
use yofi::window::Params;

pub enum Action {
    Type(&'static str),
    NextItem,
    /// Simulate `count` frame callbacks at `fps` to advance marquee animation.
    SimulateFrames {
        count: u32,
        fps: u32,
    },
}

fn to_entries(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub fn test_entries() -> Vec<String> {
    to_entries(&[
        "Firefox",
        "Chromium",
        "Terminal",
        "Files",
        "Settings",
        "Calculator",
        "Text Editor",
        "Music Player",
    ])
}

pub fn test_entries_with_long_name() -> Vec<String> {
    to_entries(&[
        "Very Long Application Name That Definitely Does Not Fit In The Window",
        "Firefox",
        "Chromium",
        "Terminal",
    ])
}

fn unpremultiply_to_rgba(buffer: &[u32]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(buffer.len() * 4);
    for &px in buffer {
        let a = (px >> 24) & 0xff;
        let r = (px >> 16) & 0xff;
        let g = (px >> 8) & 0xff;
        let b = px & 0xff;
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            rgba.push((r * 255 / a) as u8);
            rgba.push((g * 255 / a) as u8);
            rgba.push((b * 255 / a) as u8);
            rgba.push(a as u8);
        }
    }
    rgba
}

fn save_png(path: &str, width: u32, height: u32, rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("failed to create PNG file");
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("failed to write PNG header");
    writer
        .write_image_data(rgba)
        .expect("failed to write PNG data");
}

fn make_diff_image(expected: &[u8], actual: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut diff = Vec::with_capacity(expected.len());
    for (exp, act) in expected.chunks_exact(4).zip(actual.chunks_exact(4)) {
        if exp == act {
            // Matching pixel: dim grayscale
            let gray = ((exp[0] as u16 + exp[1] as u16 + exp[2] as u16) / 3 / 3) as u8;
            diff.extend_from_slice(&[gray, gray, gray, 255]);
        } else {
            // Differing pixel: bright red
            diff.extend_from_slice(&[255, 0, 0, 255]);
        }
    }
    // Pad if sizes differ (dimension mismatch)
    let total = (width as usize) * (height as usize) * 4;
    diff.resize(total, 0);
    diff
}

fn load_png_rgba(path: &str) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).unwrap_or_else(|_| {
        panic!("fixture not found: {path}\nRun with YOFI_BLESS=1 to generate reference snapshots")
    });
    let decoder = png::Decoder::new(file);
    let mut reader = decoder.read_info().unwrap();
    let mut rgba = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut rgba).unwrap();
    rgba.truncate(info.buffer_size());
    (info.width, info.height, rgba)
}

pub fn run_regression(name: &str, entries: Vec<String>, actions: &[Action]) {
    run_regression_with_padding(name, entries, actions, (0, 0));
}

pub fn run_regression_with_padding(
    name: &str,
    entries: Vec<String>,
    actions: &[Action],
    padding: (u32, u32),
) {
    let config = Config::default();

    let mode = Mode::dialog_from_lines(entries);
    let mut state = State::new(mode);

    let params: Params = config.param();
    let scale = params.scale.unwrap_or(1);
    let content_w = params.width * u32::from(scale);
    let content_h = params.height * u32::from(scale);
    let buf_w = (content_w + 2 * padding.0) as i32;
    let buf_h = (content_h + 2 * padding.1) as i32;

    let mut buffer = vec![0u32; (buf_w * buf_h) as usize];
    let viewport = yofi::Viewport::full(buf_w, buf_h).inset(
        (padding.0 as f32, padding.1 as f32),
        (content_w as f32, content_h as f32),
    );

    for action in actions {
        match action {
            Action::Type(s) => state.append_to_input(s),
            Action::NextItem => state.next_item(),
            Action::SimulateFrames { count, fps } => {
                // First render establishes overflow_width via the feedback channel.
                yofi::render_to_buffer(&config, &mut state, scale, &mut buffer, viewport);
                let frame_ms = 1000 / fps;
                for i in 0..*count {
                    state.update_marquee(i * frame_ms);
                }
            }
        }
    }

    yofi::render_to_buffer(&config, &mut state, scale, &mut buffer, viewport);

    let actual_rgba = unpremultiply_to_rgba(&buffer);
    let (w, h) = (buf_w as u32, buf_h as u32);

    let fixture = format!("tests/fixtures/{name}.png");
    let new_file = format!("tests/fixtures/{name}.new.png");
    let diff_file = format!("tests/fixtures/{name}.diff.png");

    if std::env::var("YOFI_BLESS").is_ok() {
        save_png(&fixture, w, h, &actual_rgba);
        eprintln!("blessed: {fixture}");
    } else {
        let (rw, rh, reference_rgba) = load_png_rgba(&fixture);
        assert!(
            rw == w && rh == h,
            "dimension mismatch for '{name}': expected {rw}x{rh}, got {w}x{h}"
        );
        if actual_rgba != reference_rgba {
            save_png(&new_file, w, h, &actual_rgba);
            let diff = make_diff_image(&reference_rgba, &actual_rgba, w, h);
            save_png(&diff_file, w, h, &diff);
            panic!(
                "pixel mismatch for '{name}'\n  \
                 new: {new_file}\n  \
                 diff: {diff_file}\n  \
                 Run with YOFI_BLESS=1 to update"
            );
        }
    }
}

pub fn run_partial_matches_full(
    name: &str,
    config_toml: &str,
    entries: Vec<String>,
    actions: &[Action],
) {
    let config = if config_toml.is_empty() {
        Config::default()
    } else {
        let path = std::env::temp_dir().join(format!("yofi-test-{name}.toml"));
        std::fs::write(&path, config_toml).expect("write test config");
        let config = Config::load(Some(path.clone())).expect("load test config");
        let _ = std::fs::remove_file(path);
        config
    };
    let mut state = State::new(Mode::dialog_from_lines(entries));

    let params: Params = config.param();
    let scale = params.scale.unwrap_or(1);
    let (w, h) = (
        params.width * u32::from(scale),
        params.height * u32::from(scale),
    );
    let viewport = yofi::Viewport::full(w as i32, h as i32);
    let mut incremental = vec![0u32; (w * h) as usize];

    for action in actions {
        match action {
            Action::Type(s) => state.append_to_input(s),
            Action::NextItem => state.next_item(),
            Action::SimulateFrames { .. } => panic!("frames are simulated by this helper"),
        }
    }

    yofi::render_to_buffer(&config, &mut state, scale, &mut incremental, viewport);
    state.clear_dirty();

    let mut partial_renders = 0;
    for i in 0..180u32 {
        state.update_marquee(i * 1000 / 60);
        if !state.is_dirty() {
            continue;
        }
        if state.is_marquee_only_dirty() {
            partial_renders += 1;
        }
        yofi::render_to_buffer(&config, &mut state, scale, &mut incremental, viewport);
        state.clear_dirty();
    }
    assert!(
        partial_renders > 0,
        "'{name}': partial render path never taken"
    );

    let mut full = vec![0u32; (w * h) as usize];
    state.mark_dirty();
    yofi::render_to_buffer(&config, &mut state, scale, &mut full, viewport);

    if incremental != full {
        let expected = unpremultiply_to_rgba(&full);
        let actual = unpremultiply_to_rgba(&incremental);
        let new_file = format!("tests/fixtures/{name}.new.png");
        let diff_file = format!("tests/fixtures/{name}.diff.png");
        save_png(&new_file, w, h, &actual);
        save_png(&diff_file, w, h, &make_diff_image(&expected, &actual, w, h));
        let differing = incremental
            .iter()
            .zip(&full)
            .filter(|(a, b)| a != b)
            .count();
        panic!(
            "'{name}': incremental render differs from full render in {differing} pixels \
             after {partial_renders} partial renders\n  new: {new_file}\n  diff: {diff_file}"
        );
    }
}
