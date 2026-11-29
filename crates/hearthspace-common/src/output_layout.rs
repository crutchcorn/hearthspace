//! Keep active displays connected by shared edges without overlapping their interiors.
//! Geometry is logical; persistence, connector identity and preview lifetimes belong
//! to callers. Existing connected groups move rigidly when a hole must be closed.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy)]
struct Wide {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

impl From<Rect> for Wide {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x.into(),
            y: r.y.into(),
            w: r.width.into(),
            h: r.height.into(),
        }
    }
}
impl Wide {
    fn right(self) -> i64 {
        self.x + self.w
    }
    fn bottom(self) -> i64 {
        self.y + self.h
    }
    fn moved(self, dx: i64, dy: i64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
    fn overlaps(self, b: Self) -> bool {
        self.x < b.right() && b.x < self.right() && self.y < b.bottom() && b.y < self.bottom()
    }
    fn touches(self, b: Self) -> bool {
        ((self.right() == b.x || b.right() == self.x) && self.y < b.bottom() && b.y < self.bottom())
            || ((self.bottom() == b.y || b.bottom() == self.y)
                && self.x < b.right()
                && b.x < self.right())
    }
    fn offsets_to(self, b: Self) -> [(i64, i64); 4] {
        let dx = 0.clamp(b.x - self.right() + 1, b.right() - self.x - 1);
        let dy = 0.clamp(b.y - self.bottom() + 1, b.bottom() - self.y - 1);
        [
            (b.x - self.right(), dy),
            (b.right() - self.x, dy),
            (dx, b.y - self.bottom()),
            (dx, b.bottom() - self.y),
        ]
    }
}

/// The anchor retains its position. Other already-connected groups retain their
/// relative placement and join at the nearest collision-free edge. Corner-only
/// contact is not a mouse crossing. Return None if coordinates cannot fit i32.
/// Inputs are not mutated, including when the layout is unrepresentable.
pub fn repair(rectangles: &[Rect], anchor: usize) -> Option<Vec<Rect>> {
    if rectangles.is_empty() {
        return Some(Vec::new());
    }
    if anchor >= rectangles.len() || rectangles.iter().any(|r| r.width <= 0 || r.height <= 0) {
        return None;
    }
    let mut rects: Vec<Wide> = rectangles.iter().copied().map(Wide::from).collect();
    let mut placed = vec![anchor];
    let mut groups = groups_without(&rects, anchor);
    while !groups.is_empty() {
        let mut best = None;
        for (group_index, group) in groups.iter().enumerate() {
            for &member in group {
                for &fixed in &placed {
                    for (dx, dy) in rects[member].offsets_to(rects[fixed]) {
                        if group.iter().any(|&i| {
                            placed
                                .iter()
                                .any(|&j| rects[i].moved(dx, dy).overlaps(rects[j]))
                        }) {
                            continue;
                        }
                        let distance =
                            i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy);
                        if best.as_ref().is_none_or(|&(cost, _, _, _)| distance < cost) {
                            best = Some((distance, group_index, dx, dy));
                        }
                    }
                }
            }
        }
        let (_, index, dx, dy) = best?;
        for i in groups.remove(index) {
            rects[i] = rects[i].moved(dx, dy);
            placed.push(i);
        }
    }
    // Usually zero. At coordinate limits translate the entire arrangement,
    // rather than independently clamping displays and introducing overlaps.
    let fit = |horizontal: bool| {
        let min = rects
            .iter()
            .map(|r| if horizontal { r.x } else { r.y })
            .min()?;
        let max = rects
            .iter()
            .map(|r| if horizontal { r.right() } else { r.bottom() })
            .max()?;
        let lower = max - i64::from(i32::MAX);
        let upper = min - i64::from(i32::MIN);
        (lower <= upper).then(|| 0.clamp(lower, upper))
    };
    let dx = fit(true)?;
    let dy = fit(false)?;
    rects
        .iter()
        .zip(rectangles)
        .map(|(r, old)| {
            Some(Rect {
                x: i32::try_from(r.x - dx).ok()?,
                y: i32::try_from(r.y - dy).ok()?,
                ..*old
            })
        })
        .collect()
}

fn groups_without(rects: &[Wide], anchor: usize) -> Vec<Vec<usize>> {
    let mut remaining: Vec<_> = (0..rects.len()).filter(|&i| i != anchor).collect();
    let mut groups = Vec::new();
    while let Some(first) = remaining.first().copied() {
        remaining.remove(0);
        let mut group = vec![first];
        let mut cursor = 0;
        while cursor < group.len() {
            let member = group[cursor];
            let mut i = 0;
            while i < remaining.len() {
                let next = remaining[i];
                if rects[member].touches(rects[next])
                    && !group.iter().any(|&j| rects[j].overlaps(rects[next]))
                {
                    group.push(remaining.remove(i));
                } else {
                    i += 1;
                }
            }
            cursor += 1;
        }
        groups.push(group);
    }
    groups
}

#[cfg(test)]
mod tests;
