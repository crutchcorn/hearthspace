use super::*;

fn hold(compositor: &HeadlessCompositor, point: (f64, f64)) -> Value {
    action(
        compositor,
        format!("touch-down screen 0 {} {}", point.0, point.1),
    );
    action(compositor, "touch-frame screen");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let menu = context(compositor);
        if !menu.is_null() {
            return menu;
        }
        assert!(
            Instant::now() < deadline,
            "stationary touch did not open context menu"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn canvas_long_press_opens_before_up_and_release_preserves_menu() {
    let (mut compositor, mut client, _, _) = fixture();
    let menu = hold(&compositor, (1100., 700.));
    assert_eq!(menu["ids"], json!([]));
    map_menu(&mut client, &menu);
    action(&compositor, "touch-up screen 0");
    action(&compositor, "touch-frame screen");
    assert_eq!(context(&compositor), menu);
    close(&compositor, &menu);
    // A fresh pointer context still works; the gesture left no button latch.
    right_click(&compositor, (1100., 700.));
    assert!(!context(&compositor).is_null());
    finish(&mut compositor);
}

#[test]
fn desktop_item_long_press_selects_item_instead_of_activating_it() {
    let (mut compositor, _client, _, _) = fixture();
    let position = point(&compositor, "file:61");
    let menu = hold(&compositor, position);
    assert_eq!(menu["ids"], json!(["file:61"]));
    action(&compositor, "touch-up screen 0");
    action(&compositor, "touch-frame screen");
    assert_eq!(context(&compositor), menu);
    finish(&mut compositor);
}

#[test]
fn removed_item_cannot_turn_a_held_touch_into_a_background_menu() {
    let (mut compositor, mut client, _, items) = fixture();
    let position = point(&compositor, "file:61");
    action(
        &compositor,
        format!("touch-down screen 0 {} {}", position.0, position.1),
    );
    action(&compositor, "touch-frame screen");
    client.destroy(items[0]);
    // Wait beyond the hold deadline; destruction must not retarget to canvas.
    thread::sleep(Duration::from_millis(750));
    assert!(context(&compositor).is_null());
    action(&compositor, "touch-up screen 0");
    action(&compositor, "touch-frame screen");
    assert!(context(&compositor).is_null());
    finish(&mut compositor);
}

#[test]
fn application_surface_does_not_open_canvas_context_on_hold() {
    let (mut compositor, _client, _, _) = fixture();
    action(&compositor, "touch-down screen 0 740 350");
    action(&compositor, "touch-frame screen");
    thread::sleep(Duration::from_millis(750));
    assert!(context(&compositor).is_null());
    action(&compositor, "touch-up screen 0");
    action(&compositor, "touch-frame screen");
    assert!(context(&compositor).is_null());
    finish(&mut compositor);
}

#[test]
fn canvas_widget_long_press_opens_its_widget_menu() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    action(&compositor, "canvas-search-motion false");
    action(
        &compositor,
        format!(
            "canvas-search-register {}",
            json!({"offset":0,"entries":[
                {"id":"widget:launcher","title":"Add App launcher","search_text":"launcher widget apps"}
            ]})
        ),
    );
    action(
        &compositor,
        "canvas-search-open {\"x\":340,\"y\":280,\"filter\":\"widgets\"}",
    );
    let session = query(&compositor, "canvas-search-status")["session"].clone();
    action(
        &compositor,
        format!(
            "canvas-search-activate {}",
            json!({"session":session,"id":"widget:launcher"})
        ),
    );
    let layout = query(&compositor, "layout-status");
    let output = &layout["outputs"][0];
    let widget = output["widgets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|widget| widget["kind"] == "launcher")
        .unwrap();
    let id = widget["id"].as_str().unwrap();
    let mut client = connect(&compositor);
    client.add(
        hearthspace_common::frame_layout::frame_widget_app_id(output["output"].as_str(), id),
        (54, 54),
        (0, 0),
        [0, 255, 0, 255],
    );
    let menu = hold(&compositor, (360., 300.));
    assert_eq!(menu["ids"], json!([format!("widget:{id}")]));
    action(&compositor, "touch-up screen 0");
    action(&compositor, "touch-frame screen");
    assert_eq!(context(&compositor), menu);
    finish(&mut compositor);
}
