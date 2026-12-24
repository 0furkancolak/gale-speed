use std::thread;

use super::*;

#[test]
fn refuses_when_every_slot_is_taken() {
    let slots = Arc::new(Slots::new(1));
    let guard = Slots::acquire(&slots, Duration::ZERO);
    assert!(guard.is_some());
    assert!(Slots::acquire(&slots, Duration::ZERO).is_none());
    drop(guard);
    assert!(Slots::acquire(&slots, Duration::ZERO).is_some());
}

#[test]
fn waits_for_a_slot_to_be_released() {
    let slots = Arc::new(Slots::new(1));
    let guard = Slots::acquire(&slots, Duration::ZERO).unwrap();
    let waiting = {
        let slots = Arc::clone(&slots);
        thread::spawn(move || Slots::acquire(&slots, Duration::from_secs(10)).is_some())
    };
    drop(guard);
    assert!(waiting.join().unwrap());
}

#[test]
fn panicking_holder_returns_its_slot() {
    let slots = Arc::new(Slots::new(1));
    let guard = Slots::acquire(&slots, Duration::ZERO).unwrap();
    let holder = thread::spawn(move || {
        let _guard = guard;
        panic!("expected by this test");
    });
    assert!(holder.join().is_err());
    assert!(Slots::acquire(&slots, Duration::ZERO).is_some());
}
