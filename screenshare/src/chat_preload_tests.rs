//! Exercise the production admission/dispatch boundary, including synchronous callbacks.
use super::*;

#[test]
fn explicit_preview_save_and_existing_preload_survive_automatic_interest() {
    for existing in [
        None,
        Some(AttachmentIntent::Preload),
        Some(AttachmentIntent::Preview),
        Some(AttachmentIntent::Save),
    ] {
        let key = ("conversation".to_owned(), 17, 35);
        let intents = RefCell::new(HashMap::new());
        if let Some(intent) = existing {
            intents.borrow_mut().insert(key.clone(), intent);
        }
        // An identical message/index in another conversation must be independent.
        let other = ("other".to_owned(), 17, 35);
        intents
            .borrow_mut()
            .insert(other.clone(), AttachmentIntent::Save);
        let mut attempted = HashSet::new();
        let mut delivered = Vec::new();
        dispatch_attachment_preloads(
            "conversation",
            vec![(0, 17, 35)],
            &mut attempted,
            &intents,
            |id, index| {
                delivered.push((id, index));
                assert_eq!(
                    intents.borrow().get(&key).copied(),
                    Some(existing.unwrap_or(AttachmentIntent::Preload))
                );
            },
        );
        assert_eq!(delivered, [(17, 35)]);
        assert!(attempted.contains(&("conversation".into(), 17, 35)));
        assert_eq!(intents.borrow().get(&other), Some(&AttachmentIntent::Save));
    }
}

#[test]
fn visible_precedes_prefetch_with_stable_order_and_four_request_limit() {
    let intents = RefCell::new(HashMap::new());
    let mut attempted = HashSet::new();
    let mut delivered = Vec::new();
    // Arrival order interleaves prefetch, visible, and offscreen cards.
    dispatch_attachment_preloads(
        "conversation",
        vec![
            (1, 7, 31),
            (2, 8, 90),
            (0, 9, 33),
            (1, 10, 34),
            (0, 11, 35),
            (1, 12, 36),
            (0, 13, 37),
        ],
        &mut attempted,
        &intents,
        |id, index| delivered.push((id, index)),
    );
    assert_eq!(delivered, [(9, 33), (11, 35), (13, 37), (7, 31)]);
    assert_eq!(attempted.len(), 4);
    assert_eq!(intents.borrow().len(), 4);
    assert!(!intents
        .borrow()
        .contains_key(&("conversation".into(), 12, 36)));
}

#[test]
fn prefetch_is_admitted_but_offscreen_never_fetches_or_records_intent() {
    for (priority, expected) in [(0, 1), (1, 1), (2, 0)] {
        let intents = RefCell::new(HashMap::new());
        let mut attempted = HashSet::new();
        let mut delivered = Vec::new();
        dispatch_attachment_preloads(
            "conversation",
            vec![(priority, 5, 40)],
            &mut attempted,
            &intents,
            |id, index| delivered.push((id, index)),
        );
        assert_eq!(delivered.len(), expected, "priority {priority}");
        assert_eq!(attempted.len(), expected);
        assert_eq!(intents.borrow().len(), expected);
    }
}
