use super::{Cell, Role};
use crate::HistoryPage;
impl HistoryPage {
    pub(super) fn cells(&self, bounds: [f64; 4], height: f64, gap: f64) -> Vec<Cell> {
        let mut cells = Vec::new();
        let [x, w, top, bottom] = bounds;
        let width = w.min(780.);
        let left = x + (w - width) / 2.;
        let button = (width / 5.).min(90.);
        let arrow = button * 0.65;
        let mut edge = left + width;
        for (key, size) in [
            ("Done", button),
            ("Clear all", button),
            ("Next", arrow),
            ("Prev", arrow),
        ] {
            edge -= size;
            cells.push(Cell::new(key, Role::Tool, edge, 8., size, top - 12.));
        }
        cells.push(Cell::new(
            "History title",
            Role::Tool,
            left,
            8.,
            edge - left,
            top - 12.,
        ));
        if self.rows.is_empty() {
            cells.push(Cell::new(
                "No copied text yet",
                Role::Backdrop,
                left,
                top,
                width,
                bottom - top,
            ));
        }
        for (i, (id, _)) in self.rows.iter().enumerate() {
            cells.push(Cell::new(
                &format!("Clip:{id}"),
                Role::Key,
                left,
                top + i as f64 * (height + gap),
                width,
                height,
            ));
        }

        cells
    }
}
