//! Where captions go on screen.

use super::*;

fn boxes(items: &[UiDrawItem]) -> Vec<[f32; 4]> {
    items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Rectangle(r) => Some([r.position[0], r.position[1], r.size[0], r.size[1]]),
            _ => None,
        })
        .collect()
}

fn words(items: &[UiDrawItem]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|item| match item {
            UiDrawItem::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn captions_sit_at_the_bottom_middle_over_the_hotbar_the_nearest_first() {
    let lines = [
        "Mill Street. Doors open on the left.".to_owned(),
        "Please stand clear, the doors are closing.".to_owned(),
    ];
    let items = caption_items(&lines, 1.0, &[], 1920, 1080);
    assert_eq!(
        words(&items),
        lines
            .map(|l| l)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    let boxes = boxes(&items);
    assert_eq!(boxes.len(), 2);
    for b in &boxes {
        let middle = b[0] + b[2] * 0.5;
        assert!((middle - 960.0).abs() < 1.0, "{b:?}");
        assert!(
            b[1] + b[3] <= 1080.0 - BOTTOM + 0.5,
            "clear of the hotbar: {b:?}"
        );
    }
    assert!(boxes[0][1] < boxes[1][1], "the nearest on top");
    assert!(caption_items(&[], 1.0, &[], 1920, 1080).is_empty());
}

#[test]
fn a_long_caption_wraps_inside_its_box_and_bigger_text_makes_it_bigger() {
    let long = ["word ".repeat(60)];
    let one = boxes(&caption_items(&long, 1.0, &[], 1280, 720))[0];
    assert!(one[2] <= 1280.0 * MOST_SHARE + 0.5);
    assert!(one[3] > FONT_SIZE * 2.0, "more than one row: {one:?}");
    let big = boxes(&caption_items(&long, 2.0, &[], 1280, 720))[0];
    assert!(big[3] > one[3]);
}

#[test]
fn captions_move_up_clear_of_the_touch_controls() {
    let lines = ["A Copper Line train to Harbor Point is arriving.".to_owned()];
    // A button in the middle of where the caption would go.
    let button = [700.0, 560.0, 200.0, 200.0];
    let at = boxes(&caption_items(&lines, 1.0, &[button], 1600, 900))[0];
    assert!(!overlaps(at, button), "{at:?}");
    assert!(at[1] + at[3] <= button[1]);
    // One off to the side leaves it where it was.
    let side = [0.0, 600.0, 300.0, 300.0];
    let free = boxes(&caption_items(&lines, 1.0, &[side], 1600, 900))[0];
    assert!((free[1] + free[3] - (900.0 - BOTTOM)).abs() < 0.5);
}
