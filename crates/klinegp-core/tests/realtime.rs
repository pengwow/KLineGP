//! P5 `DirtyFlag`：多次 mark 合并、每次 take 最多消费一次、clear 与累计统计。

use klinegp_core::realtime::DirtyFlag;

#[test]
fn new_is_clean_with_zero_counters() {
    let flag = DirtyFlag::new();
    assert!(!flag.is_dirty());
    assert_eq!(flag.marks(), 0);
    assert_eq!(flag.consumes(), 0);
    assert_eq!(flag, DirtyFlag::default());
}

#[test]
fn mark_returns_true_only_on_clean_to_dirty_transition() {
    let mut flag = DirtyFlag::new();
    assert!(flag.mark());
    assert!(flag.is_dirty());
    assert!(!flag.mark());
    assert!(!flag.mark());
    assert!(flag.is_dirty());
    assert_eq!(flag.marks(), 3);
    assert_eq!(flag.consumes(), 0);
}

#[test]
fn take_consumes_once_and_second_take_returns_false() {
    let mut flag = DirtyFlag::new();
    assert!(flag.mark());
    assert!(flag.take());
    assert!(!flag.is_dirty());
    assert!(!flag.take());
    assert_eq!(flag.marks(), 1);
    assert_eq!(flag.consumes(), 1);
}

#[test]
fn take_on_clean_does_not_increment_consumes() {
    let mut flag = DirtyFlag::new();
    assert!(!flag.take());
    assert!(!flag.take());
    assert_eq!(flag.marks(), 0);
    assert_eq!(flag.consumes(), 0);
    assert!(!flag.is_dirty());
}

#[test]
fn multiple_marks_coalesce_into_a_single_consume() {
    let mut flag = DirtyFlag::new();
    for _ in 0..5 {
        flag.mark();
    }
    assert_eq!(flag.marks(), 5);
    assert!(flag.take());
    assert_eq!(flag.consumes(), 1);
    assert!(!flag.take());
    assert_eq!(flag.consumes(), 1);
    assert_eq!(flag.marks(), 5);
}

#[test]
fn mark_after_take_arms_the_flag_again() {
    let mut flag = DirtyFlag::new();
    assert!(flag.mark());
    assert!(flag.take());
    assert!(flag.mark());
    assert!(flag.is_dirty());
    assert!(flag.take());
    assert_eq!(flag.marks(), 2);
    assert_eq!(flag.consumes(), 2);
}

#[test]
fn clear_drops_dirty_without_counting_a_consume_or_resetting_counters() {
    let mut flag = DirtyFlag::new();
    flag.mark();
    flag.mark();
    flag.take();
    flag.mark();
    assert!(flag.is_dirty());
    flag.clear();
    assert!(!flag.is_dirty());
    assert!(!flag.take());
    assert_eq!(flag.marks(), 3);
    assert_eq!(flag.consumes(), 1);
    assert!(flag.mark());
    assert_eq!(flag.marks(), 4);
}

#[test]
fn dirty_flag_is_copy_and_equality_tracks_visible_state() {
    let mut flag = DirtyFlag::new();
    flag.mark();
    let copied = flag;
    assert_eq!(flag, copied);
    assert!(flag.take());
    assert_ne!(flag, copied);
    assert!(copied.is_dirty());
}
