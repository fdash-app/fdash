//! How large an image is drawn, which rendition of it is asked for and what comes next to it, as the web app's image
//! viewer answered (`shared/vectors.json`).

#![expect(
    clippy::unwrap_used,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::image::{
    Extent, Offer, SizeLevel, Step, Zoom, ask_again, fit_scale, fitted_size, image_siblings,
    is_image_name, is_too_small, needed_edge, percent, saved_zoom, source_after, step_index,
    step_zoom,
};
use fdash_app_model::{Entry, NameOrder};
use fdash_contracts::{Contract as _, EntryDto};
use fdash_json::Json;
use support::{Vector, name_of, vectors};

fn images(name: &str) -> Vec<Vector> {
    let cases = vectors().get("images").get(name).items();
    assert!(!cases.is_empty(), "{name}");
    cases
}

fn extent(value: &Vector) -> Option<Extent> {
    let side = |name: &str| value.get(name).number();
    Some(Extent::new(side("width")?, side("height")?))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "whole numbers of the vectors"
)]
fn whole(value: &Vector) -> u64 {
    value.number().unwrap() as u64
}

fn parts<const N: usize>(value: &Vector) -> [Vector; N] {
    value.items().try_into().unwrap()
}

#[test]
fn an_image_is_fitted_as_in_the_web_app() {
    for case in images("fits") {
        let [image, stage, scale] = parts(&case);
        let answer = fit_scale(extent(&image).unwrap(), extent(&stage).unwrap());
        assert_eq!(Some(answer), scale.number(), "{case:?}");
    }
    for case in images("fitted") {
        let level = SizeLevel::from_text(&case.get("level").text().unwrap());
        let stage = extent(&case.get("stage")).unwrap();
        let ratio = case.get("ratio").number().unwrap();
        let edge = fitted_size(level, stage, ratio, extent(&case.get("source")));
        assert_eq!(edge, whole(&case.get("edge")), "{case:?}");
    }
}

#[test]
fn zoom_steps_as_in_the_web_app() {
    for case in images("zooms") {
        let [scale, larger, smaller, text] = parts(&case);
        let scale = scale.number().unwrap();
        let step = |is_in| match step_zoom(scale, is_in) {
            Zoom::Scale(scale) => Some(scale),
            Zoom::Fit => None,
        };
        assert_eq!(step(true), larger.number(), "{case:?}");
        assert_eq!(step(false), smaller.number(), "{case:?}");
        assert_eq!(Some(percent(scale)), text.text(), "{case:?}");
    }
    for case in images("saved") {
        let [stored, zoom] = parts(&case);
        let expected = zoom.number().map_or(Zoom::Fit, Zoom::Scale);
        assert_eq!(saved_zoom(stored.number()), expected, "{case:?}");
    }
}

#[test]
fn the_same_rendition_is_asked_for() {
    for case in images("again") {
        let offer = Offer {
            token: String::new(),
            edge: whole(&case.get("edge")),
            source: extent(&case.get("source")),
        };
        let again = ask_again(whole(&case.get("wanted")), &offer);
        assert_eq!(again, case.get("again").is_true(), "{case:?}");
    }
    for case in images("needed") {
        let scale = case.get("scale").number().unwrap();
        let ratio = case.get("ratio").number().unwrap();
        let needed = needed_edge(scale, None, ratio, extent(&case.get("source")));
        assert_eq!(needed, whole(&case.get("needed")), "{case:?}");
        let is_small = is_too_small(needed, Extent::new(1024.0, 768.0));
        assert_eq!(is_small, case.get("isTooSmall").is_true(), "{case:?}");
    }
    for case in images("after") {
        let known = extent(&case.get("source"));
        let decoded = extent(&case.get("decoded")).unwrap();
        let after = source_after(known, decoded, whole(&case.get("edge")));
        assert_eq!(after, extent(&case.get("after")), "{case:?}");
    }
}

fn entry(value: &Vector, order: &NameOrder) -> Entry {
    let name = value.get("displayName").text().unwrap();
    let kind = value.get("kind").text().unwrap();
    let hidden = value.get("isHidden").is_true();
    let json = format!(
        r#"{{"path":{{"rootId":"work","segments":[{name:?}]}},"displayName":{name:?},"kind":"{kind}","mtimeMs":0,"isHidden":{hidden}}}"#
    );
    let dto = EntryDto::parse(Json::parse(&json).unwrap()).unwrap();
    order.entry(&dto).unwrap()
}

#[test]
fn the_images_of_a_folder_come_in_the_same_order() {
    let order = NameOrder::of_letters().unwrap();
    let siblings = vectors().get("images").get("siblings");
    let entries = siblings.get("entries").items();
    let entries: Vec<_> = entries.iter().map(|value| entry(value, &order)).collect();
    let shown = name_of(&siblings.get("shown").text().unwrap());
    let images = image_siblings(&entries, &shown, &order);
    let images: Vec<_> = images.iter().map(ToString::to_string).collect();
    let expected = siblings.get("images").items();
    let expected: Vec<_> = expected.iter().map(|name| name.text().unwrap()).collect();
    assert_eq!(images, expected);
    for case in siblings.get("names").items() {
        let [name, is_image] = parts(&case);
        assert_eq!(
            is_image_name(&name.text().unwrap()),
            is_image.is_true(),
            "{name:?}"
        );
    }
}

#[test]
fn a_step_stays_in_the_folder() {
    let steps = vectors().get("images").get("siblings").get("steps").items();
    for case in steps {
        let [index, count, step, expected] = parts(&case);
        let step = match (step.number(), step.text().as_deref()) {
            (Some(by), _) if by < 0.0 => Step::Previous,
            (Some(_), _) => Step::Next,
            (_, Some("first")) => Step::First,
            _ => Step::Last,
        };
        let to = |value: &Vector| usize::try_from(whole(value)).unwrap();
        let expected = expected
            .number()
            .filter(|index| *index >= 0.0)
            .map(|_| to(&expected));
        assert_eq!(
            step_index(to(&index), to(&count), step),
            expected,
            "{case:?}"
        );
    }
}
