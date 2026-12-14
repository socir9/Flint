use std::{collections::HashMap, ops::Range};

#[derive(Clone, Copy)]
struct Row {
    id: i32,
    estimate: f32,
    geometry: u64,
    measured: Option<f32>,
}

impl Row {
    fn height(self) -> f64 {
        f64::from(self.measured.unwrap_or(self.estimate))
    }
}

/// Geometry for the entire loaded history, including rows without delegates.
/// Each height includes the row's spacing. The caller owns any trailing padding.
#[derive(Default)]
pub(super) struct HistoryLayout {
    rows: Vec<Row>,
    indices: HashMap<i32, usize>,
    // Fenwick tree. The first element stores the block ending at row 0.
    sums: Vec<f64>,
}

impl HistoryLayout {
    /// Returns IDs whose old measurements no longer describe their content.
    pub(super) fn reconcile(&mut self, rows: &[(i32, f32, u64)], reset: bool) -> Vec<i32> {
        if !reset
            && !self.rows.is_empty()
            && rows.len() >= self.rows.len()
            && self
                .rows
                .iter()
                .zip(rows)
                .all(|(old, &(id, estimate, geometry))| {
                    old.id == id
                        && old.estimate == estimate_height(estimate)
                        && old.geometry == geometry
                })
        {
            for &(id, estimate, geometry) in &rows[self.rows.len()..] {
                self.append(id, estimate, geometry);
            }
            return Vec::new();
        }

        let mut invalidated = Vec::new();
        self.rows = rows
            .iter()
            .map(|&(id, estimate, geometry)| {
                let estimate = estimate_height(estimate);
                let measured = if reset {
                    None
                } else if let Some(&index) = self.indices.get(&id) {
                    let old = self.rows[index];
                    if old.geometry == geometry && old.estimate == estimate {
                        old.measured
                    } else {
                        invalidated.push(id);
                        None
                    }
                } else {
                    None
                };
                Row {
                    id,
                    estimate,
                    geometry,
                    measured,
                }
            })
            .collect();
        self.indices.clear();
        self.indices.extend(
            self.rows
                .iter()
                .enumerate()
                .map(|(index, row)| (row.id, index)),
        );
        self.rebuild_sums();
        invalidated
    }

    pub(super) fn append(&mut self, id: i32, estimate: f32, geometry: u64) {
        let index = self.rows.len();
        let row = Row { id, estimate: estimate_height(estimate), geometry, measured: None };
        let block_start = index + 1 - block_len(index + 1);
        let mut sum = row.height();
        let mut end = index;
        while end > block_start {
            sum += self.sums[end - 1];
            end -= block_len(end);
        }
        self.indices.insert(id, index);
        self.rows.push(row);
        self.sums.push(sum);
    }

    /// Returns whether the row's geometry inputs changed and whether its height changed.
    pub(super) fn update_geometry(
        &mut self,
        index: usize,
        estimate: f32,
        geometry: u64,
        mounted: bool,
    ) -> (bool, bool) {
        let row = &mut self.rows[index];
        let estimate = estimate_height(estimate);
        if row.geometry == geometry && row.estimate == estimate {
            return (false, false);
        }
        let previous = row.height();
        row.estimate = estimate;
        row.geometry = geometry;
        // A retained delegate reports a new height if its layout actually changes.
        // An unmounted row has only its estimate until it is rendered again.
        if !mounted {
            row.measured = None;
        }
        let delta = row.height() - previous;
        self.adjust_height(index, delta);
        (true, delta != 0.0)
    }

    pub(super) fn invalidate_measurement(&mut self, id: i32) -> bool {
        let Some(&index) = self.indices.get(&id) else {
            return false;
        };
        let row = &mut self.rows[index];
        let previous = row.height();
        row.measured = None;
        let delta = row.height() - previous;
        self.adjust_height(index, delta);
        delta != 0.0
    }

    pub(super) fn clear_measurements(&mut self) {
        for row in &mut self.rows {
            row.measured = None;
        }
        self.rebuild_sums();
    }

    pub(super) fn update_height(&mut self, id: i32, height: f32) -> bool {
        let Some(&index) = self.indices.get(&id) else {
            return false;
        };
        if !height.is_finite() || height <= 0.0 {
            return false;
        }

        let row = &mut self.rows[index];
        let previous = row.height();
        row.measured = Some(height);
        let delta = row.height() - previous;
        if delta == 0.0 {
            return false;
        }
        self.adjust_height(index, delta);
        true
    }

    fn adjust_height(&mut self, index: usize, delta: f64) {
        if delta == 0.0 {
            return;
        }
        let mut end = index + 1;
        while end <= self.sums.len() {
            self.sums[end - 1] += delta;
            end += block_len(end);
        }
    }

    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn height(&self, index: usize) -> f32 {
        self.rows[index].height() as f32
    }

    pub(super) fn total_height(&self) -> f32 {
        to_ui_length(self.prefix(self.rows.len()))
    }

    pub(super) fn index(&self, id: i32) -> Option<usize> {
        self.indices.get(&id).copied()
    }

    pub(super) fn offset(&self, id: i32) -> Option<f32> {
        self.indices
            .get(&id)
            .map(|&index| to_ui_length(self.prefix(index)))
    }

    pub(super) fn anchor(&self, y: f32) -> Option<(i32, f32)> {
        if self.rows.is_empty() {
            return None;
        }

        let y = nonnegative(y).min(self.prefix(self.rows.len()));
        let index = self.count_prefix_ends(y, true).min(self.rows.len() - 1);
        Some((self.rows[index].id, to_ui_length(y - self.prefix(index))))
    }

    pub(super) fn range(&self, y: f32, viewport: f32, overscan: f32) -> Range<usize> {
        let y = nonnegative(y);
        let overscan = nonnegative(overscan);
        let start = (y - overscan).max(0.0);
        let end = y + nonnegative(viewport) + overscan;
        let first = self.count_prefix_ends(start, true);
        if start == end {
            return first..first;
        }

        // The window is half-open. Exclude rows starting exactly at its end.
        let past_last = (self.count_prefix_ends(end, false) + 1).min(self.rows.len());
        first..past_last
    }

    fn rebuild_sums(&mut self) {
        self.sums.clear();
        self.sums.extend(self.rows.iter().map(|row| row.height()));
        for end in 1..=self.sums.len() {
            let parent = end + block_len(end);
            if parent <= self.sums.len() {
                self.sums[parent - 1] += self.sums[end - 1];
            }
        }
    }

    fn prefix(&self, mut end: usize) -> f64 {
        let mut sum = 0.0;
        while end > 0 {
            sum += self.sums[end - 1];
            end -= block_len(end);
        }
        sum
    }

    fn count_prefix_ends(&self, target: f64, include_equal: bool) -> usize {
        let mut end = 0;
        let mut sum = 0.0;
        let mut step = self.sums.len().next_power_of_two();
        while step > 0 {
            let next = end + step;
            if next <= self.sums.len() {
                let next_sum = sum + self.sums[next - 1];
                if next_sum < target || (include_equal && next_sum == target) {
                    sum = next_sum;
                    end = next;
                }
            }
            step /= 2;
        }
        end
    }
}

fn block_len(end: usize) -> usize {
    end & end.wrapping_neg()
}

fn estimate_height(height: f32) -> f32 {
    if height.is_finite() && height > 0.0 {
        height
    } else {
        1.0
    }
}

fn nonnegative(length: f32) -> f64 {
    if length.is_nan() {
        0.0
    } else {
        f64::from(length.clamp(0.0, f32::MAX))
    }
}

fn to_ui_length(length: f64) -> f32 {
    length.clamp(0.0, f64::from(f32::MAX)) as f32
}

#[cfg(test)]
mod tests {
    use super::HistoryLayout;

    #[test]
    fn heterogeneous_rows_use_measured_geometry() {
        let mut layout = HistoryLayout::default();
        layout.reconcile(&[(10, 30.0, 0), (11, 40.0, 0), (12, 24.0, 0)], false);
        assert!(layout.update_height(11, 180.0));
        assert!(!layout.update_height(11, f32::NAN));
        assert_eq!(layout.total_height(), 234.0);
        assert_eq!(layout.range(30.0, 180.0, 0.0), 1..2);
        assert_eq!(layout.range(30.0, 180.0, 1.0), 0..3);
        assert_eq!(layout.anchor(100.0), Some((11, 70.0)));

        layout.clear_measurements();
        assert_eq!(layout.total_height(), 94.0);
    }

    #[test]
    fn prepend_preserves_anchor_identity_and_within_row_distance() {
        let mut layout = HistoryLayout::default();
        layout.reconcile(&[(10, 30.0, 0), (11, 40.0, 0), (12, 24.0, 0)], false);
        assert!(layout.update_height(10, 50.0));
        let (id, within) = layout.anchor(60.0).unwrap();
        assert_eq!((id, within), (11, 10.0));

        let prepended = [
            (8, 77.0, 0),
            (9, 23.0, 0),
            (10, 30.0, 0),
            (11, 40.0, 0),
            (12, 24.0, 0),
        ];
        layout.reconcile(&prepended, false);
        let restored = layout.offset(id).unwrap() + within;
        assert_eq!(restored, 160.0);
        assert_eq!(layout.anchor(restored), Some((id, within)));

        layout.reconcile(&prepended, true);
        assert_eq!(layout.offset(id), Some(130.0));
    }

    #[test]
    fn offscreen_range_stays_small_after_appending_to_large_history() {
        let mut layout = HistoryLayout::default();
        let rows: Vec<_> = (0..10_000)
            .map(|id| (id, if id % 2 == 0 { 20.0 } else { 80.0 }, 0))
            .collect();
        layout.reconcile(&rows[..100], false);
        assert!(layout.update_height(25, 100.0));
        layout.reconcile(&rows, false);

        assert_eq!(layout.len(), 10_000);
        assert_eq!(layout.total_height(), 500_020.0);
        let y = layout.offset(8_000).unwrap();
        assert_eq!(y, 400_020.0);
        assert_eq!(layout.range(y, 100.0, 0.0), 8_000..8_002);
        assert_eq!(layout.range(y, 250.0, 45.0), 7_999..8_006);
    }

    #[test]
    fn changed_content_discards_measurement_even_if_estimate_is_unchanged() {
        let mut layout = HistoryLayout::default();
        layout.reconcile(&[(10, 30.0, 0), (11, 40.0, 0)], false);
        assert!(layout.update_height(10, 110.0));
        assert!(layout.update_height(11, 60.0));
        assert_eq!(
            layout.reconcile(&[(10, 30.0, 1), (11, 40.0, 0)], false),
            vec![10]
        );
        assert_eq!(layout.total_height(), 90.0);
    }
}
