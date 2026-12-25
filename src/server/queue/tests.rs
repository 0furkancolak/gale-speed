use super::*;

const CAPACITY: usize = 3;

fn join(queue: &Arc<TestQueue>) -> Ticket {
    TestQueue::join(queue, CAPACITY).unwrap()
}

#[test]
fn clients_run_in_the_order_they_came() {
    let queue = Arc::default();
    let (first, second, third) = (join(&queue), join(&queue), join(&queue));
    assert!(second.take_turn().is_none());
    let turn = first.take_turn().unwrap();
    assert_eq!((second.position(), third.position()), (1, 2));
    assert!(second.take_turn().is_none());
    drop(turn);
    assert!(third.take_turn().is_none());
    assert!(second.take_turn().is_some());
}

#[test]
fn a_client_that_leaves_makes_room() {
    let queue = Arc::default();
    let (first, second) = (join(&queue), join(&queue));
    assert_eq!(second.position(), 2);
    drop(first);
    assert_eq!(second.position(), 1);
    assert!(second.take_turn().is_some());
}

#[test]
fn a_full_queue_takes_nobody() {
    let queue = Arc::default();
    let waiting = [join(&queue), join(&queue), join(&queue)];
    assert!(TestQueue::join(&queue, CAPACITY).is_none());
    drop(waiting);
    assert!(TestQueue::join(&queue, CAPACITY).is_some());
}
