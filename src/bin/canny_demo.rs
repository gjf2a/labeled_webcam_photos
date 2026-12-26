use image::imageops::{FilterType, resize};
use imageproc::edges::canny;
use labeled_webcam_photos::{
    CANNY_HI_THRESHOLD, CANNY_LO_THRESHOLD, CANNY_RESIZE_HEIGHT, CANNY_RESIZE_WIDTH, Menu,
};
use nokhwa::{
    Camera,
    pixel_format::LumaFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use pancurses::{Input, endwin, initscr, noecho};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() == 2 {
        println!("Usage: canny_demo [low_threshold high_threshold]");
        Ok(())
    } else if args.len() == 1 {
        curses_loop(CANNY_LO_THRESHOLD, CANNY_HI_THRESHOLD)
    } else {
        curses_loop(args[1].parse().unwrap(), args[2].parse().unwrap())
    }
}

fn curses_loop(low_threshold: f32, high_threshold: f32) -> anyhow::Result<()> {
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
    loop {
        frames += 1;
        let fps = frames as f64 / start.elapsed().as_secs_f64();
        let (wrows, wcols) = window.get_max_yx();

        let frame = camera.frame()?;
        let image = frame.decode_image::<LumaFormat>()?;
        let header = format!(
            "Type `q` to exit\nimage width: {} height: {}\nterminal rows: {wrows} cols: {wcols}\n{fps:.2} fps;\n",
            image.width(),
            image.height()
        );
        let image = resize(
            &image,
            CANNY_RESIZE_WIDTH,
            CANNY_RESIZE_HEIGHT,
            FilterType::Nearest,
        );
        let edges = canny(&image, low_threshold, high_threshold);
        menu.show_in_terminal(&window, header.as_str(), &edges, false, |_, _| None);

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
