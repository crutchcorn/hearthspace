use super::*;

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
fn valid(rects: &[Rect]) {
    let rects: Vec<Wide> = rects.iter().copied().map(Wide::from).collect();
    for (i, a) in rects.iter().enumerate() {
        assert!(
            !rects[i + 1..].iter().any(|b| a.overlaps(*b)),
            "overlapping displays"
        );
    }
    let mut seen = vec![0];
    let mut cursor = 0;
    while cursor < seen.len() {
        for i in 0..rects.len() {
            if !seen.contains(&i) && rects[seen[cursor]].touches(rects[i]) {
                seen.push(i);
            }
        }
        cursor += 1;
    }
    assert_eq!(
        seen.len(),
        rects.len(),
        "display unreachable across shared edges"
    );
}
#[test]
fn moving_middle_of_row_to_far_side_closes_the_old_hole() {
    let moved = [
        rect(0, 0, 100, 100),
        rect(300, 0, 100, 100),
        rect(200, 0, 100, 100),
    ];
    let result = repair(&moved, 1).unwrap();
    assert_eq!(result, [rect(100, 0, 100, 100), moved[1], moved[2]]);
    valid(&result);
}
#[test]
fn moving_bridge_to_other_side_preserves_remaining_connected_groups() {
    let moved = [
        rect(0, 0, 100, 100),
        rect(0, -100, 100, 100),
        rect(200, 0, 100, 100),
        rect(200, 100, 100, 100),
    ];
    let result = repair(&moved, 1).unwrap();
    assert_eq!(
        result,
        [
            moved[0],
            moved[1],
            rect(100, 0, 100, 100),
            rect(100, 100, 100, 100)
        ]
    );
    valid(&result);
}
#[test]
fn resizing_upper_display_reconnects_lower_group_as_one_unit() {
    let result = repair(
        &[
            rect(0, 0, 1920, 1080),
            rect(350, 2160, 1920, 1080),
            rect(2270, 2160, 1920, 1080),
        ],
        0,
    )
    .unwrap();
    assert_eq!(
        result,
        [
            rect(0, 0, 1920, 1080),
            rect(350, 1080, 1920, 1080),
            rect(2270, 1080, 1920, 1080)
        ]
    );
    valid(&result);
}
#[test]
fn growing_upper_display_pushes_whole_lower_group_out_of_overlap() {
    let result = repair(
        &[
            rect(0, 0, 3840, 2160),
            rect(350, 1080, 1920, 1080),
            rect(2270, 1080, 1920, 1080),
        ],
        0,
    )
    .unwrap();
    assert_eq!(
        result,
        [
            rect(0, 0, 3840, 2160),
            rect(350, 2160, 1920, 1080),
            rect(2270, 2160, 1920, 1080)
        ]
    );
    valid(&result);
}
#[test]
fn snapping_next_to_one_neighbor_does_not_overlap_another() {
    let result = repair(
        &[
            rect(0, 0, 100, 100),
            rect(200, 0, 100, 100),
            rect(200, 0, 100, 100),
        ],
        1,
    )
    .unwrap();
    valid(&result);
    assert_eq!(result[1], rect(200, 0, 100, 100));
}
#[test]
fn connected_staggered_layout_is_unchanged_and_repair_is_idempotent() {
    let original = [
        rect(-100, -50, 100, 200),
        rect(0, 20, 300, 100),
        rect(130, 120, 100, 100),
    ];
    assert_eq!(repair(&original, 2).unwrap(), original);
    valid(&original);
}
#[test]
fn corner_only_contact_becomes_an_actual_crossing_edge() {
    let original = [rect(0, 0, 100, 100), rect(100, 100, 100, 100)];
    let result = repair(&original, 0).unwrap();
    assert_ne!(result, original);
    valid(&result);
    assert_eq!(repair(&result, 0).unwrap(), result);
}
#[test]
fn extreme_coordinates_translate_together_without_clamping_individual_displays() {
    let result = repair(
        &[
            rect(i32::MAX - 100, 0, 100, 100),
            rect(i32::MIN, 0, 100, 100),
        ],
        0,
    )
    .unwrap();
    valid(&result);
    assert!(
        result
            .iter()
            .all(|r| i64::from(r.x) + i64::from(r.width) <= i64::from(i32::MAX))
    );
}
#[test]
fn invalid_geometry_and_missing_anchor_are_rejected() {
    assert!(repair(&[rect(0, 0, 0, 100)], 0).is_none());
    assert!(repair(&[rect(0, 0, 100, 100)], 1).is_none());
    assert_eq!(repair(&[], 0), Some(vec![]));
}

#[test]
fn growing_middle_display_preserves_order_and_pushes_only_the_right_group() {
    let result = repair(
        &[
            rect(0, 0, 100, 100),
            rect(100, 0, 200, 100),
            rect(200, 0, 100, 100),
            rect(300, 0, 100, 100),
        ],
        1,
    )
    .unwrap();
    assert_eq!(
        result,
        [
            rect(0, 0, 100, 100),
            rect(100, 0, 200, 100),
            rect(300, 0, 100, 100),
            rect(400, 0, 100, 100)
        ]
    );
    valid(&result);
}
#[test]
fn shrinking_middle_display_preserves_order_and_pulls_the_right_group_into_gap() {
    let result = repair(
        &[
            rect(0, 0, 100, 100),
            rect(100, 0, 50, 100),
            rect(200, 0, 100, 100),
            rect(300, 0, 100, 100),
        ],
        1,
    )
    .unwrap();
    assert_eq!(
        result,
        [
            rect(0, 0, 100, 100),
            rect(100, 0, 50, 100),
            rect(150, 0, 100, 100),
            rect(250, 0, 100, 100)
        ]
    );
    valid(&result);
}
