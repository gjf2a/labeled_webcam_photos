use image::RgbImage;
use labeled_webcam_photos::{ImageTerminalTransform, Menu, decision_tree::DecisionTree};
use nokhwa::{
    Camera,
    pixel_format::{LumaFormat, RgbFormat},
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use pancurses::{Input, endwin, initscr, noecho};
use std::{collections::HashSet, time::Instant};

fn main() -> anyhow::Result<()> {
    let filename = std::env::args().skip(1).next().ok_or(anyhow::anyhow!(
        "Usage: live_tree_classifier tree_file.json"
    ))?;
    let tree = serde_json::from_str::<DecisionTree<RgbImage>>(&std::fs::read_to_string(filename)?)?;
    curses_loop(tree)
}

fn curses_loop(tree: DecisionTree<RgbImage>) -> anyhow::Result<()> {
    let mut menu = Menu::default();

    let mut camera = Camera::new(
        CameraIndex::Index(0),
        RequestedFormat::new::<LumaFormat>(RequestedFormatType::AbsoluteHighestFrameRate),
    )?;

    camera.open_stream()?;

    let window = initscr();
    window.keypad(true);
    window.nodelay(true);
    noecho();

    let start = Instant::now();
    let mut frames = 0;
    let mut transform = None;
    loop {
        frames += 1;
        let fps = frames as f64 / start.elapsed().as_secs_f64();
        let (wrows, wcols) = window.get_max_yx();
        let frame = camera.frame()?;
        let full_img = frame.decode_image::<RgbFormat>()?;
        let (label, trail) = tree.classification_trail(&full_img);
        let label = label.split('/').skip(1).next().unwrap();
        let trail = transform.map_or(HashSet::new(), |transform: ImageTerminalTransform| {
            trail
                .iter()
                .map(|((x, y, _), _)| transform.term_coords_from(*x, *y))
                .collect::<HashSet<_>>()
        });
        let curses_img = frame.decode_image::<LumaFormat>()?;
        let (min_height, max_height) = tree.min_max_height();
        let size = tree.size();
        let header = format!(
            "Tree category: {label}\nnodes: {size} height: min: {min_height} max: {max_height} trail size: {} {:?}\nType `q` to exit\nimage width: {} height: {}\nterminal rows: {wrows} cols: {wcols}\n{fps:.2} fps;\n",
            trail.len(), trail,
            curses_img.width(),
            curses_img.height()
        );
        let t = menu.show_in_terminal(&window, header.as_str(), &curses_img, false, |x, y| {
            if trail.contains(&(x, y)) {
                Some(label.chars().next().unwrap().to_ascii_uppercase())
            } else {
                None
            }
        });
        transform = Some(t);

        if let Some(k) = window.getch() {
            if k == Input::Character('q') {
                break;
            } else if k == Input::KeyUp {
                menu.up();
            } else if k == Input::KeyDown {
                menu.down();
            }
        }
    }

    endwin();
    Ok(())
}
