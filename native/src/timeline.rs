use serde_json::{Value, json};
#[derive(Default)]
pub struct Timeline {
    past: Vec<Value>,
    future: Vec<Value>,
    copies: Vec<Value>,
    current: Value,
}
impl Timeline {
    pub fn reset(&mut self, data: Value) {
        let mut state = data;
        let copies = state
            .as_object_mut()
            .and_then(|obj| obj.remove("copies"))
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        *self = Self {
            current: state,
            copies,
            ..Default::default()
        };
    }
    pub fn push(&mut self, state: Value) {
        if state == self.current {
            return;
        }
        if !self.current.is_null() {
            self.past.push(std::mem::take(&mut self.current));
            if self.past.len() > 80 {
                self.past.remove(0);
            }
        }
        self.current = state;
        self.future.clear();
    }
    pub fn copy(&mut self) -> bool {
        if self.current.is_null() || self.copies.len() >= 12 {
            return false;
        }
        self.copies.push(self.current.clone());
        true
    }
    pub fn count(&self) -> usize {
        self.copies.len()
    }
    pub fn select(&mut self, n: usize) -> Option<Value> {
        match n {
            0 => {
                let v = self.past.pop()?;
                self.future.push(std::mem::replace(&mut self.current, v));
            }
            1 => {
                let v = self.future.pop()?;
                self.past.push(std::mem::replace(&mut self.current, v));
            }
            _ => {
                let v = self.copies.get(n - 2)?.clone();
                self.push(v);
            }
        }
        Some(self.current.clone())
    }
    pub fn save(&self) -> Value {
        let mut v = self.current.clone();
        v["copies"] = json!(self.copies);
        v
    }
}
#[test]
fn undo_branch_and_reopen() {
    let mut t = Timeline::default();
    t.reset(json!({"x":1}));
    assert!(t.copy());
    t.push(json!({"x":2}));
    t.push(json!({"x":2}));
    assert_eq!(t.select(0).unwrap()["x"], 1);
    assert_eq!(t.select(1).unwrap()["x"], 2);
    t.select(0);
    t.push(json!({"x":3}));
    assert_eq!(t.select(1), None);
    t.reset(t.save());
    assert_eq!(t.select(2).unwrap()["x"], 1);
    assert_eq!(t.select(0).unwrap()["x"], 3);
}
