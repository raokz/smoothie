pub(super) struct Ring {
    values: Vec<f64>,
    at: usize,
    count: usize,
}

impl Ring {
    pub(super) fn new(size: usize) -> Ring {
        Ring {
            values: vec![0.0; size],
            at: 0,
            count: 0,
        }
    }

    pub(super) fn push(&mut self, value: f64) {
        let size = self.values.len();
        self.values[self.at] = value;
        self.at = (self.at + 1) % size;
        self.count = size.min(self.count + 1);
    }

    pub(super) fn ago(&self, back: usize) -> f64 {
        let size = self.values.len();
        self.values[(self.at + 2 * size - 1 - back) % size]
    }

    pub(super) fn count(&self) -> usize {
        self.count
    }

    pub(super) fn oldest_first_into(&self, out: &mut Vec<f64>) {
        out.clear();
        out.extend((0..self.count).map(|i| self.ago(self.count - 1 - i)));
    }

    pub(super) fn clear(&mut self) {
        self.values.fill(0.0);
        self.at = 0;
        self.count = 0;
    }
}
