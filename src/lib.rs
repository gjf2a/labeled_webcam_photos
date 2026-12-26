pub mod decision_tree;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::anyhow;
use hash_histogram::mode;
use image::{
    GrayImage, Luma, Pixel, RgbImage,
    imageops::{FilterType, resize},
};
use imageproc::edges::canny;
use pancurses::A_REVERSE;
use pancurses::Window;

use crate::decision_tree::{DecisionTree, Example};

const K: usize = 5;

pub const CANNY_RESIZE_WIDTH: u32 = 160;
pub const CANNY_RESIZE_HEIGHT: u32 = 120;
pub const CANNY_LO_THRESHOLD: f32 = 100.0;
pub const CANNY_HI_THRESHOLD: f32 = 200.0;

#[derive(Default)]
pub struct LabeledPhotoGallery {
    project_name: String,
    label2photos: HashMap<String, Vec<RgbImage>>,
}

impl LabeledPhotoGallery {
    pub fn from_disk(project_name: &str) -> anyhow::Result<Self> {
        let mut result = Self {
            project_name: project_name.to_string(),
            label2photos: HashMap::default(),
        };
        let project_dir = Path::new(project_name);
        if !project_dir.exists() || !project_dir.is_dir() {
            return Err(anyhow!("{project_name} is not a directory"));
        }

        for label in fs::read_dir(project_dir)? {
            let label = label?;
            let label_str = label.path().to_str().unwrap().to_string();
            let mut photos = vec![];
            for photo in fs::read_dir(label.path())? {
                let photo = photo?;
                let image = image::open(photo.path())?.to_rgb8();
                photos.push(image);
            }
            result.label2photos.insert(label_str, photos);
        }
        Ok(result)
    }

    pub fn label_for(&self, img: &RgbImage) -> String {
        let mut distances = vec![];
        for (label, photos) in self.label2photos.iter() {
            for photo in photos.iter() {
                let dist = euclidean_distance(&img, photo);
                distances.push((dist, label.clone()));
            }
        }
        distances.sort_by(|(d1, _), (d2, _)| d1.partial_cmp(d2).unwrap());
        if distances.len() < K {
            panic!(
                "Only {} examples are available, but K is set to {K}",
                distances.len()
            );
        }
        mode(distances[..K].iter().map(|(_, k)| k)).unwrap()
    }

    pub fn with_labels<I: Iterator<Item = String>>(
        project_name: &str,
        labels: I,
    ) -> anyhow::Result<Self> {
        let result = Self {
            project_name: project_name.to_string(),
            label2photos: labels.map(|s| (s, vec![])).collect(),
        };
        result.create_directories()?;
        Ok(result)
    }

    fn create_directories(&self) -> anyhow::Result<()> {
        let project_dir = Path::new(self.project_name.as_str());
        Self::create_dir_if_needed(project_dir)?;

        for label in self.all_labels().iter() {
            let label_path = project_dir.join(label);
            Self::create_dir_if_needed(label_path.as_path())?;
        }
        Ok(())
    }

    fn create_dir_if_needed(path: &Path) -> anyhow::Result<()> {
        if path.exists() {
            if !path.is_dir() {
                return Err(anyhow!(
                    "'{}' already exists as a file, not a directory.",
                    path.display()
                ));
            }
        } else {
            fs::create_dir(path)?;
        }
        Ok(())
    }

    fn label_dir_path(&self, label: &str) -> anyhow::Result<PathBuf> {
        let project_dir = Path::new(self.project_name.as_str());
        let label_dir = project_dir.join(label);
        if label_dir.is_dir() {
            Ok(label_dir)
        } else {
            Err(anyhow!("{label} does not have a directory defined"))
        }
    }

    pub fn record_photo(&mut self, label: &str, img: &RgbImage) -> anyhow::Result<()> {
        if !self.label2photos.contains_key(label) {
            let dir = self.label_dir_path(label)?;
            Self::create_dir_if_needed(&dir)?;
            self.label2photos.insert(label.to_string(), vec![]);
        }
        self.label2photos.get_mut(label).unwrap().push(img.clone());
        let label_dir = self.label_dir_path(label)?;
        let photo_numbers = photo_number_list_from(&label_dir)?;
        let highest = photo_numbers.last().copied().unwrap_or(0);
        println!("{photo_numbers:?}");
        let filename = format!("photo_{}.png", highest + 1);
        println!("filename: {filename}");
        let file_path = label_dir.join(filename);
        img.save(file_path)?;
        println!("saved");
        Ok(())
    }

    pub fn all_labels(&self) -> Vec<String> {
        let mut labels = self.label2photos.keys().cloned().collect::<Vec<_>>();
        labels.sort();
        labels
    }

    pub fn make_menu(&self) -> Menu {
        Menu::from_choices(self.all_labels())
    }

    pub fn make_decision_tree(&self) -> DecisionTree<RgbImage> {
        let mut data = vec![];
        for (label, images) in self.label2photos.iter() {
            for img in images {
                data.push((img.clone(), label.clone()));
            }
        }
        DecisionTree::train(&data)
    }
}

impl Example for RgbImage {
    type Feature = (u32, u32, usize);

    type FeatureValue = u8;

    fn feature_values(&self) -> Vec<(Self::Feature, Self::FeatureValue)> {
        (0..self.width())
            .zip(0..self.height())
            .zip(0..3)
            .map(|((x, y), c)| ((x, y, c as usize), self[(x, y)][c as usize]))
            .collect()
    }

    fn feature_test(&self, testee: &Self::Feature, baseline: &Self::FeatureValue) -> bool {
        self.value_of(testee) <= *baseline
    }

    fn value_of(&self, feature: &Self::Feature) -> Self::FeatureValue {
        self[(feature.0, feature.1)][feature.2]
    }
}

pub fn photo_number_list_from(label_dir: &PathBuf) -> anyhow::Result<Vec<usize>> {
    let mut photo_numbers: Vec<usize> = fs::read_dir(&label_dir)?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| {
            name.split(|c| c == '_' || c == '.')
                .skip(1)
                .next()?
                .parse::<usize>()
                .ok()
        })
        .collect();
    photo_numbers.sort();
    Ok(photo_numbers)
}

// From https://www.perplexity.ai/search/use-the-rust-image-crate-to-fi-RelkEa9VQjOTA7TKiF.yCA
fn euclidean_distance(img1: &RgbImage, img2: &RgbImage) -> f64 {
    assert_eq!(
        img1.dimensions(),
        img2.dimensions(),
        "Image dimensions must match"
    );

    img1.pixels()
        .zip(img2.pixels())
        .map(|(p1, p2)| {
            let channels1 = p1.channels();
            let channels2 = p2.channels();
            channels1
                .iter()
                .zip(channels2.iter())
                .map(|(&c1, &c2)| (c1 as f64 - c2 as f64).powi(2))
                .sum::<f64>()
        })
        .sum()
}

#[derive(Default)]
pub struct Menu {
    choices: Vec<String>,
    choice: usize,
}

impl Menu {
    pub fn from_choices(choices: Vec<String>) -> Self {
        Self { choices, choice: 0 }
    }

    pub fn current_choice(&self) -> &str {
        self.choices[self.choice].as_str()
    }

    pub fn has_multiple_choices(&self) -> bool {
        self.choices.len() > 1
    }

    pub fn up(&mut self) {
        if self.has_multiple_choices() {
            if self.choice == 0 {
                self.choice = self.choices.len() - 1;
            } else {
                self.choice -= 1;
            }
        }
    }

    pub fn down(&mut self) {
        if self.has_multiple_choices() {
            self.choice = (self.choice + 1) % self.choices.len();
        }
    }

    pub fn show_in_terminal<F: Fn(u32, u32) -> Option<char>>(
        &self,
        terminal: &Window,
        header: &str,
        img: &GrayImage,
        taken: bool,
        highlighter: F,
    ) -> ImageTerminalTransform {
        let header_size = header.lines().count();
        terminal.clear();
        for (row, line) in header.lines().enumerate() {
            terminal.mvaddstr(row as i32, 0, line);
        }
        for row in 0..self.choices.len() {
            if row == self.choice {
                terminal.attron(A_REVERSE);
            }
            terminal.mvaddstr((row + header_size) as i32, 0, self.choices[row].as_str());
            terminal.attroff(A_REVERSE);
        }

        let (height, width) = terminal.get_max_yx();
        let wh = ImageTerminalTransform {
            img_width: img.width(),
            img_height: img.height(),
            term_width: width,
            term_height: height - header_size as i32,
        };
        let (scaled_width, scaled_height) = wh.target_terminal_width_height();

        let resized = resize(img, scaled_width, scaled_height, FilterType::Nearest);
        if taken {
            terminal.attron(A_REVERSE);
        }
        for (row, row_pixels) in resized.rows().enumerate() {
            for (col, pixel) in row_pixels.enumerate() {
                let c = highlighter(col as u32, row as u32).unwrap_or(gray2char(pixel.0[0]));
                terminal.mvaddch(
                    (row + header_size + self.choices.len()) as i32,
                    col as i32,
                    c,
                );
            }
        }
        terminal.attroff(A_REVERSE);
        terminal.refresh();
        wh
    }
}

const ENCODINGS: [char; 10] = [' ', '.', ':', ';', '!', '?', '+', '*', '@', '#'];

pub struct ImageTerminalTransform {
    pub img_width: u32,
    pub img_height: u32,
    pub term_width: i32,
    pub term_height: i32,
}

impl ImageTerminalTransform {
    pub fn target_terminal_width_height(&self) -> (u32, u32) {
        let term_height = self.term_height as u32;
        let term_width = self.term_width as u32;
        if term_width < term_height {
            (term_width, term_height * self.img_height / self.img_width)
        } else {
            (term_width * self.img_width / self.img_height, term_height)
        }
    }

    pub fn image_coords_from(&self, term_col: usize, term_row: usize) -> (u32, u32) {
        (
            (term_col as u32) * self.img_width / (self.term_width as u32),
            (term_row as u32) * self.img_height / (self.term_height as u32),
        )
    }

    pub fn term_coords_from(&self, img_col: u32, img_row: u32) -> (u32, u32) {
        (
            img_col * (self.term_width as u32) / self.img_width,
            img_row * (self.term_height as u32) / self.img_height,
        )
    }
}

fn gray2char(gray: u8) -> char {
    let gap = 1 + (u8::MAX / ENCODINGS.len() as u8);
    ENCODINGS[(gray / gap) as usize]
}

pub fn groundline(image: &GrayImage) -> Vec<u32> {
    let image = resize(
        image,
        CANNY_RESIZE_WIDTH,
        CANNY_RESIZE_HEIGHT,
        FilterType::Nearest,
    );
    let edges = canny(&image, CANNY_LO_THRESHOLD, CANNY_HI_THRESHOLD);
    let mut result = vec![];
    for x in 0..image.width() {
        result.push(CANNY_RESIZE_HEIGHT - highest_y_on(&edges, x) - 1);
    }
    result
}

fn highest_y_on(image: &GrayImage, x: u32) -> u32 {
    (0..image.height())
        .rev()
        .find(|y| image.get_pixel(x, *y)[0] > 0)
        .unwrap_or(0)
}

pub fn groundline_image(groundline: &Vec<u32>) -> GrayImage {
    let mut result = GrayImage::new(CANNY_RESIZE_WIDTH, CANNY_RESIZE_HEIGHT);
    for (x, height) in groundline.iter().enumerate() {
        for y in 0..*height {
            result.put_pixel(x as u32, CANNY_RESIZE_HEIGHT - y - 1, Luma([255]));
        }
    }
    result
}
