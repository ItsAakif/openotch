use std::path::Path;

use super::*;

fn probe() -> JournalProbe {
    JournalProbe {
        journal_id: 7,
        first_usn: 100,
        next_usn: 500,
        lowest_valid_usn: 100,
    }
}

fn cursor(next_usn: i64) -> JournalCursor {
    JournalCursor {
        journal_id: 7,
        next_usn,
    }
}

#[test]
fn cursor_validation_catches_changed_journal_wrap_and_ahead() {
    assert_eq!(validate_cursor(cursor(200), &probe()), Ok(()));
    assert_eq!(
        validate_cursor(
            JournalCursor {
                journal_id: 8,
                next_usn: 200
            },
            &probe()
        ),
        Err(UsnError::ChangedJournal)
    );
    assert_eq!(
        validate_cursor(cursor(99), &probe()),
        Err(UsnError::Wrapped)
    );
    assert_eq!(
        validate_cursor(cursor(501), &probe()),
        Err(UsnError::Corrupt(String::from(
            "cursor is ahead of the journal"
        )))
    );
}

#[test]
fn plan_delta_bounds_events_and_advances_cursor() {
    let delta = JournalDelta {
        events: vec![WatchEvent::Overflow; 2],
        next_usn: 600,
    };
    let (next, events) = plan_delta(cursor(200), &probe(), delta).expect("plan");
    assert_eq!(
        next,
        JournalCursor {
            journal_id: 7,
            next_usn: 600
        }
    );
    assert_eq!(events.len(), 2);
    let backwards = JournalDelta {
        events: Vec::new(),
        next_usn: 150,
    };
    assert!(matches!(
        plan_delta(cursor(200), &probe(), backwards),
        Err(UsnError::Corrupt(_))
    ));
}

#[test]
fn fake_journal_reports_calls_deny_and_wrapped_delta() {
    let fake = FakeJournal::with_results(
        Ok(probe()),
        Ok(JournalDelta {
            events: vec![WatchEvent::Created {
                path: std::path::PathBuf::from(r"C:\Openotch\new.txt"),
                is_dir: false,
            }],
            next_usn: 700,
        }),
    );
    let root = Path::new(r"C:\");
    let probed = fake.probe(root).expect("probe");
    assert_eq!(probed, probe());
    let delta = fake
        .read_delta(root, cursor(200), &probed, MAX_JOURNAL_DELTA_EVENTS)
        .expect("delta");
    assert_eq!(delta.next_usn, 700);
    assert_eq!(delta.events.len(), 1);
    assert_eq!(fake.calls(), (1, 1));

    fake.set_delta(Err(UsnError::Denied(String::from("access denied"))));
    assert!(matches!(
        fake.read_delta(root, cursor(200), &probed, 10),
        Err(UsnError::Denied(_))
    ));

    fake.set_delta(Ok(JournalDelta {
        events: Vec::new(),
        next_usn: 200,
    }));
    assert_eq!(
        fake.read_delta(root, cursor(50), &probed, 10),
        Err(UsnError::Wrapped)
    );
}

#[test]
fn system_journal_delta_is_honestly_unavailable_without_path_mapping() {
    let result = SystemJournal.read_delta(
        Path::new(r"C:\"),
        cursor(200),
        &probe(),
        MAX_JOURNAL_DELTA_EVENTS,
    );
    assert!(matches!(result, Err(UsnError::Unavailable(_))));
}
