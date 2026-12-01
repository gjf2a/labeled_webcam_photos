use fixedstr::fstr;
use futures::StreamExt;
use nokhwa::{
    Camera,
    pixel_format::{LumaFormat, RgbFormat},
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
};
use std::sync::Arc;

use crossbeam::atomic::AtomicCell;
use labeled_webcam_photos::LabeledPhotoGallery;
use r2r::{Context, Node, Publisher, QosProfile, std_msgs::msg::String as Ros2String};

const PERIOD: u64 = 100;
const FIXED_STR_SIZE: usize = 256;

#[derive(Clone, Copy, Eq, PartialEq)]
struct PhotoRequest {
    label: fstr<FIXED_STR_SIZE>,
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        println!("Usage: knn_photo_node robot_name project_name");
        return;
    }

    let robot_name = args[0].as_str();
    let project_name = args[1].as_str();

    let gallery = LabeledPhotoGallery::from_disk(project_name).unwrap();
    if let Err(e) = runner(robot_name, gallery) {
        eprintln!("Unrecoverable error: {e}");
    }
}

fn runner(robot_name: &str, gallery: LabeledPhotoGallery) -> anyhow::Result<()> {
    let label_topic = format!("/{robot_name}_image_label");
    let context = Context::create()?;
    let node_name = format!("{robot_name}_image_labeler");
    let mut node = Node::create(context, node_name.as_str(), "")?;
    let publisher =
        node.create_publisher::<Ros2String>(label_topic.as_str(), QosProfile::sensor_data())?;
    println!("Publishing image label on topic {label_topic}");

    let snapshot_topic = format!("/{robot_name}_snapshot");
    println!("Listening for snapshot requests on topic {snapshot_topic}");
    let mut sub = node.subscribe::<Ros2String>(&snapshot_topic, QosProfile::sensor_data())?;
    let photo_request = Arc::new(AtomicCell::new(None));
    let pr = photo_request.clone();
    let sub_boxed = Box::pin(async move {
        println!("Subscriber is running");
        while let Some(msg) = sub.next().await {
            let label = fstr::make(&msg.data);
            println!("Received request for snapshot with label {label}");
            pr.swap(Some(PhotoRequest { label }));
        }
    });

    let running = Arc::new(AtomicCell::new(true));
    let r = running.clone();
    ctrlc::set_handler(move || r.store(false))?;

    let r = running.clone();
    std::thread::spawn(move || image_handler(gallery, publisher, photo_request, r));
    smol::block_on(async {
        //smol::spawn(image_handler(gallery, publisher, photo_request)).detach();
        smol::spawn(sub_boxed).detach();
        while running.load() {
            node.spin_once(std::time::Duration::from_millis(PERIOD));
        }
    });
    Ok(())
}

fn image_handler(
    mut gallery: LabeledPhotoGallery,
    publisher: Publisher<Ros2String>,
    photo_request: Arc<AtomicCell<Option<PhotoRequest>>>,
    running: Arc<AtomicCell<bool>>,
) {
    let mut camera = Camera::new(
        CameraIndex::Index(0),
        RequestedFormat::new::<LumaFormat>(RequestedFormatType::AbsoluteHighestFrameRate),
    )
    .unwrap();

    camera.open_stream().unwrap();

    while running.load() {
        let frame = camera.frame().unwrap();
        let img = frame.decode_image::<RgbFormat>().unwrap();
        match photo_request.swap(None) {
            None => {
                let msg = Ros2String {
                    data: gallery.label_for(&img),
                };
                if let Err(e) = publisher.publish(&msg) {
                    eprintln!("Error publishing {msg:?}: {e}");
                }
            }
            Some(request) => {
                println!("About to save snapshot with label {}", request.label);
                if let Err(e) = gallery.record_photo(&request.label, &img) {
                    eprintln!(
                        "Error {e} trying to record photo with label {}",
                        request.label
                    );
                }
            }
        }
    }
}
