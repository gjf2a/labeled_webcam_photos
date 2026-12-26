use chrono::Local;
use labeled_webcam_photos::LabeledPhotoGallery;

fn main() -> anyhow::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1 {
        println!("Usage: create_decision_tree project_name");
        return Ok(());
    }

    let project_name = args[0].as_str();

    let gallery = LabeledPhotoGallery::from_disk(project_name)?;
    let tree = gallery.make_decision_tree();
    let now = Local::now();
    let tree_filename = format!(
        "{project_name}_tree_{}.json",
        now.format("%Y_%m_%d_%H_%M_%S")
    );
    let output = serde_json::to_string(&tree)?;
    std::fs::write(&tree_filename, &output)?;
    Ok(())
}
