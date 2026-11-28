//! Preview creation yields to the editor and to acknowledged native buffers.
use super::*;
use crate::ui::canvas_search::{Bounds, ResultEntry, Snapshot, apply_snapshot};
use hearthspace_desktop::app_catalog::AppCatalog;

struct Fixture {
    state: ShellState,
    _directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let applications = directory.path().join("applications");
        std::fs::create_dir(&applications).unwrap();
        for name in ["alpha", "beta"] {
            std::fs::write(
                applications.join(format!("{name}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\nExec=true\n"),
            )
            .unwrap();
        }
        let mut state = ShellState::new("/unused".into(), vec!["output".into()]);
        state.catalog = AppCatalog::load_from_data_dirs(vec![directory.path().into()]);
        Self {
            state,
            _directory: directory,
        }
    }

    fn snapshot(&self, ready: bool) -> Snapshot {
        Snapshot {
            version: 1,
            active: true,
            session: 1,
            field_ready: ready,
            field: Bounds {
                width: 420.,
                height: 54.,
                ..Default::default()
            },
            results: ["alpha", "beta"]
                .map(|name| ResultEntry {
                    id: format!("app:{name}.desktop"),
                    title: name.into(),
                    kind: "app".into(),
                    selected: false,
                    mapped: false,
                })
                .into(),
            ..Default::default()
        }
    }

    fn apps(&self) -> Vec<&str> {
        self.state
            .canvas_search
            .result_windows
            .keys()
            .filter(|id| id.starts_with("app:"))
            .map(String::as_str)
            .collect()
    }
}

#[test]
fn editor_maps_before_any_cold_catalog_window_is_created() {
    let mut f = Fixture::new();
    let snapshot = f.snapshot(false);
    apply_snapshot(&mut f.state, snapshot);
    assert!(f.apps().is_empty());
    let windows = super::super::windows(&f.state);
    assert_eq!(
        windows.len(),
        super::super::controls::window_ids().len() + 1
    );
}

#[test]
fn one_preview_is_admitted_until_its_native_buffer_is_acknowledged() {
    let mut f = Fixture::new();
    let mut snapshot = f.snapshot(true);
    apply_snapshot(&mut f.state, snapshot.clone());
    assert_eq!(f.apps(), ["app:alpha.desktop"]);
    let first = f.state.canvas_search.result_windows["app:alpha.desktop"];
    snapshot.revision += 1;
    apply_snapshot(&mut f.state, snapshot.clone());
    assert_eq!(f.apps(), ["app:alpha.desktop"]);
    snapshot.results[0].mapped = true;
    apply_snapshot(&mut f.state, snapshot.clone());
    assert_eq!(f.apps(), ["app:alpha.desktop", "app:beta.desktop"]);
    assert_eq!(
        f.state.canvas_search.result_windows["app:alpha.desktop"],
        first
    );
    apply_snapshot(&mut f.state, snapshot);
    assert_eq!(f.apps().len(), 2);
}

#[test]
fn pending_query_does_not_allocate_previews_for_an_older_broader_query() {
    let mut f = Fixture::new();
    let mut snapshot = f.snapshot(true);
    apply_snapshot(&mut f.state, snapshot.clone());
    super::super::change_query(&mut f.state, "beta".into());
    apply_snapshot(&mut f.state, snapshot.clone());
    assert_eq!(f.apps(), ["app:alpha.desktop"]);
    snapshot.query = "beta".into();
    snapshot.results.remove(0);
    apply_snapshot(&mut f.state, snapshot);
    assert!(f.state.canvas_search.pending_edit.is_none());
    assert_eq!(f.apps(), ["app:beta.desktop"]);
}

#[test]
fn removed_catalog_entries_do_not_block_the_remaining_preview_queue() {
    let mut f = Fixture::new();
    let mut snapshot = f.snapshot(true);
    snapshot.results[0].id = "app:removed.desktop".into();
    apply_snapshot(&mut f.state, snapshot);
    assert_eq!(f.apps(), ["app:beta.desktop"]);
}

#[test]
fn closing_search_retires_inflight_previews_before_the_next_session() {
    let mut f = Fixture::new();
    let mut snapshot = f.snapshot(true);
    apply_snapshot(&mut f.state, snapshot.clone());
    let retired = f.state.canvas_search.result_windows["app:alpha.desktop"];
    apply_snapshot(
        &mut f.state,
        Snapshot {
            version: 1,
            ..Default::default()
        },
    );
    assert!(f.apps().is_empty());
    snapshot.session = 2;
    snapshot.field_ready = false;
    apply_snapshot(&mut f.state, snapshot.clone());
    assert!(f.apps().is_empty());
    snapshot.field_ready = true;
    apply_snapshot(&mut f.state, snapshot);
    assert_ne!(
        f.state.canvas_search.result_windows["app:alpha.desktop"],
        retired
    );
}

#[test]
fn a_new_session_retires_previews_even_if_the_closed_snapshot_was_coalesced() {
    let mut f = Fixture::new();
    let mut snapshot = f.snapshot(true);
    apply_snapshot(&mut f.state, snapshot.clone());
    let retired = f.state.canvas_search.result_windows["app:alpha.desktop"];
    snapshot.session = 2;
    snapshot.field_ready = false;
    apply_snapshot(&mut f.state, snapshot.clone());
    assert!(f.apps().is_empty());
    snapshot.field_ready = true;
    apply_snapshot(&mut f.state, snapshot);
    assert_ne!(
        f.state.canvas_search.result_windows["app:alpha.desktop"],
        retired
    );
}
