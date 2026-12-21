//! Finding a face's marks in a picture, for matching a character to it. On a Mac, Apple's
//! Vision does it, on this machine: the picture goes nowhere. Elsewhere there is none, and the
//! marks are put on by hand.

use std::path::Path;

use wundur_human::likeness::Found;

/// The largest face in a picture, in its own pixels.
#[cfg(target_os = "macos")]
pub fn find(picture: &Path) -> Result<Found, String> {
    use objc2::AnyThread as _;
    use objc2_core_foundation::CGSize;
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{VNDetectFaceLandmarksRequest, VNFaceLandmarkRegion2D, VNImageRequestHandler, VNRequest};

    // As the app reads it, so that the pixels are the same ones; no larger than it needs.
    let img = image::open(picture).map_err(|e| format!("Couldn't read {}: {e}", picture.display()))?;
    let size = CGSize { width: img.width() as f64, height: img.height() as f64 };
    let img = if img.width().max(img.height()) > 2000 { img.resize(2000, 2000, image::imageops::FilterType::Triangle) } else { img };
    let mut png = std::io::Cursor::new(vec![]);
    img.to_rgb8().write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;

    let points = |r: Option<objc2::rc::Retained<VNFaceLandmarkRegion2D>>| -> Vec<[f32; 2]> {
        let Some(r) = r else { return vec![] };
        // SAFETY: Vision gives `pointCount` points, which are the region's as long as it lives.
        let all = unsafe { std::slice::from_raw_parts(r.pointsInImageOfSize(size).as_ptr(), r.pointCount()) };
        all.iter().map(|p| [p.x as f32, (size.height - p.y) as f32]).collect()
    };
    objc2::rc::autoreleasepool(|_| {
        let data = NSData::with_bytes(png.get_ref());
        // SAFETY: the options are empty, and the requests are used on this thread alone.
        unsafe {
            let handler = VNImageRequestHandler::initWithData_options(VNImageRequestHandler::alloc(), &data, &NSDictionary::new());
            let request = VNDetectFaceLandmarksRequest::new();
            let asked: &VNRequest = &request;
            handler.performRequests_error(&NSArray::from_slice(&[asked])).map_err(|e| format!("Couldn't look for a face: {e}"))?;
            let faces = request.results().ok_or("There is no face to be found in the picture.")?;
            let face = faces.iter().max_by(|a, b| a.boundingBox().size.width.total_cmp(&b.boundingBox().size.width)).ok_or("There is no face to be found in the picture.")?;
            let l = face.landmarks().ok_or("There is a face in the picture, but its eyes and mouth can't be made out.")?;
            let one = |r| points(r).first().copied().ok_or("The pupils can't be made out in the picture.");
            Ok(Found {
                outline: points(l.faceContour()),
                eyes: [points(l.leftEye()), points(l.rightEye())],
                brows: [points(l.leftEyebrow()), points(l.rightEyebrow())],
                pupils: [one(l.leftPupil())?, one(l.rightPupil())?],
                nose: points(l.nose()),
                lips: points(l.outerLips()),
                between_lips: points(l.innerLips()),
            })
        }
    })
}

#[cfg(not(target_os = "macos"))]
pub fn find(_: &Path) -> Result<Found, String> {
    Err(NONE.into())
}

/// What there is to say where no face can be looked for.
#[cfg(not(target_os = "macos"))]
pub const NONE: &str = "Faces can be found by themselves only on a Mac so far: put the marks on by hand, the two pupils first.";
