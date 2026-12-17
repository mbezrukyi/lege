use std::path::Path;

use image::RgbaImage;

const PICTURES_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/pictures");
const VARIABLE_THAT_ACCEPTS_NEW_PICTURES: &str = "LEGE_ACCEPT_PICTURES";

pub fn assert_matches_reference(name: &str, picture: &RgbaImage) {
    let reference_path = Path::new(PICTURES_FOLDER).join(format!("{name}.png"));
    let rejected_path = Path::new(PICTURES_FOLDER).join(format!("{name}.new.png"));
    let reference = image::open(&reference_path)
        .ok()
        .map(|reference| reference.into_rgba8());
    if reference.as_ref() == Some(picture) {
        std::fs::remove_file(&rejected_path).ok();
        return;
    }
    std::fs::create_dir_all(PICTURES_FOLDER).unwrap();
    if std::env::var_os(VARIABLE_THAT_ACCEPTS_NEW_PICTURES).is_some() {
        picture.save(&reference_path).unwrap();
        std::fs::remove_file(&rejected_path).ok();
        return;
    }
    picture.save(&rejected_path).unwrap();
    let difference = match reference {
        None => "there is no reference picture".to_string(),
        Some(reference) if reference.dimensions() != picture.dimensions() => format!(
            "the reference picture is {:?} and the window is {:?}",
            reference.dimensions(),
            picture.dimensions()
        ),
        Some(reference) => format!(
            "{} pixels differ",
            reference
                .pixels()
                .zip(picture.pixels())
                .filter(|(expected, drawn)| expected != drawn)
                .count()
        ),
    };
    panic!(
        "the window does not match {}: {difference}. The window is saved as {}. \
         Set {VARIABLE_THAT_ACCEPTS_NEW_PICTURES}=1 to accept it.",
        reference_path.display(),
        rejected_path.display()
    );
}
