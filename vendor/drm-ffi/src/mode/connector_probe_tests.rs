//! Exercise the real two-stage query, substituting only the kernel ioctl.
use super::*;

fn reply(query: &mut drm_mode_get_connector, count: u32) {
    if count > 0 && query.count_modes >= count && query.modes_ptr != 0 {
        for index in 0..count as usize {
            let value = drm_mode_modeinfo {
                clock: 100 + index as u32,
                ..Default::default()
            };
            // Emulate the kernel only when the caller supplied enough storage.
            unsafe {
                (query.modes_ptr as *mut drm_mode_modeinfo)
                    .add(index)
                    .write(value)
            };
        }
    }
    query.count_modes = count;
    query.count_props = 0;
    query.count_encoders = 0;
}

#[test]
fn disconnected_cached_queries_never_implicitly_probe() {
    let mut modes = Vec::new();
    let empty_pointer = modes.as_ptr() as u64;
    let mut requests = Vec::new();
    for _ in 0..2 {
        let info =
            get_connector_with_query(42, None, None, Some(&mut modes), None, false, |query| {
                assert_eq!(query.connector_id, 42);
                requests.push((query.count_modes, query.modes_ptr));
                assert_ne!(query.modes_ptr, empty_pointer);
                reply(query, 0);
                Ok(())
            })
            .unwrap();
        assert_eq!(info.count_modes, 0);
        assert!(modes.is_empty());
    }
    assert_eq!(requests.len(), 4);
    assert!(requests
        .iter()
        .all(|(capacity, pointer)| *capacity == 1 && *pointer != 0));
}

#[test]
fn cached_query_without_a_modes_buffer_never_probes() {
    let mut calls = 0;
    get_connector_with_query(42, None, None, None, None, false, |query| {
        calls += 1;
        assert_eq!(query.count_modes, 1);
        assert_ne!(query.modes_ptr, 0);
        reply(query, 0);
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 2);
}

#[test]
fn connected_cached_query_copies_all_reported_modes() {
    let mut modes = Vec::new();
    let mut calls = 0;
    get_connector_with_query(42, None, None, Some(&mut modes), None, false, |query| {
        calls += 1;
        assert!(query.count_modes > 0);
        reply(query, 2);
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(
        modes.iter().map(|m| m.clock).collect::<Vec<_>>(),
        [100, 101]
    );
}

#[test]
fn hotplug_between_size_and_data_queries_retries_without_forcing_a_probe() {
    let mut modes = Vec::new();
    let mut calls = 0;
    get_connector_with_query(42, None, None, Some(&mut modes), None, false, |query| {
        calls += 1;
        assert!(query.count_modes > 0);
        reply(query, if calls == 1 { 0 } else { 2 });
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 3);
    assert_eq!(
        modes.iter().map(|m| m.clock).collect::<Vec<_>>(),
        [100, 101]
    );
}

#[test]
fn explicit_hardware_refresh_still_requests_a_probe() {
    let mut modes = Vec::new();
    let mut capacities = Vec::new();
    get_connector_with_query(42, None, None, Some(&mut modes), None, true, |query| {
        capacities.push(query.count_modes);
        reply(query, 0);
        Ok(())
    })
    .unwrap();
    assert_eq!(capacities, [0, 0]);
}

#[test]
fn failed_data_query_returns_the_ioctl_error_without_inventing_modes() {
    let mut modes = Vec::new();
    let mut calls = 0;
    let error = get_connector_with_query(42, None, None, Some(&mut modes), None, false, |query| {
        calls += 1;
        if calls == 2 {
            return Err(io::Error::other("fixture ioctl failure"));
        }
        reply(query, 0);
        Ok(())
    })
    .unwrap_err();
    assert_eq!(calls, 2);
    assert_eq!(error.to_string(), "fixture ioctl failure");
    assert!(modes.is_empty());
}
