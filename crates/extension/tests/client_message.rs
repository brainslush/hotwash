//! The parser of clients' messages on any input (`docs/format.md`, "Client message").

use hotwash::client::Clients;
use proptest::prelude::*;

/// A value as a client could send it, right or wrong.
fn value() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(r#""2:1""#.to_owned()),
        Just("any".to_owned()),
        Just("[]".to_owned()),
        any::<i64>().prop_map(|n| format!("\"{n}\"")),
        any::<f64>().prop_map(|n| n.to_string()),
        "[a-z :{}]{0,8}".prop_map(|s| format!("\"{s}\"")),
    ]
}

/// A record: often of a known kind and by the known man at a good time.
fn record() -> impl Strategy<Value = String> {
    let kind = prop_oneof![Just("shot"), Just("hit"), Just("wound"), Just("kill")];
    let time = prop_oneof![Just("\"4000\"".to_owned()), value()];
    let man = prop_oneof![Just("\"2:1\"".to_owned()), value()];
    (kind, time, man, prop::collection::vec(value(), 0..12)).prop_map(|(kind, t, man, rest)| {
        let mut items = vec![format!("\"{kind}\""), t, man];
        items.extend(rest);
        format!("[{}]", items.join(","))
    })
}

proptest! {
    #[test]
    fn any_text_is_read_or_refused(text in any::<String>()) {
        let mut clients = Clients::default();
        clients.take(5, 4500, &text);
        clients.ready(4500, true);
    }

    #[test]
    fn every_record_becomes_a_row_or_is_counted_as_dropped(
        records in prop::collection::vec(record(), 0..20),
    ) {
        let mut clients = Clients::default();
        clients.name("2:1".into(), 1);
        clients.owner(1, 0, 5);
        clients.on(5, 0);
        clients.take(5, 4500, &format!("[{}]", records.join(",")));
        let rows = clients.ready(4500, true).len() as u64;
        prop_assert_eq!(rows + clients.stats()[&5].dropped, records.len() as u64);
    }
}
