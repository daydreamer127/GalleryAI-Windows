use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
thread_local! { static TOKEN:RefCell<Option<Arc<AtomicBool>>>=const{RefCell::new(None)}; }
pub struct Scope(Option<Arc<AtomicBool>>);
impl Scope {
    pub fn new(t: Arc<AtomicBool>) -> Self {
        Self(TOKEN.with(|v| v.replace(Some(t))))
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        TOKEN.with(|v| v.replace(self.0.take()));
    }
}
pub fn token() -> Option<Arc<AtomicBool>> {
    TOKEN.with(|v| v.borrow().clone())
}
pub fn check() -> std::io::Result<()> {
    if token().is_some_and(|v| v.load(Ordering::Acquire)) {
        return Err(std::io::Error::other("任务已取消"));
    }
    Ok(())
}
#[test]
fn cancellation_is_scoped() {
    let cancelled = Arc::new(AtomicBool::new(true));
    let scope = Scope::new(cancelled);
    assert!(check().is_err());
    drop(scope);
    assert!(check().is_ok());
}
