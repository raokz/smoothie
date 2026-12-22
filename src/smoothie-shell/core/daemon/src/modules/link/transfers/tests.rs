use super::*;

fn row(id: u64, state: &str, done: u64, total: u64) -> Row {
    sent(id, state, done, total, "")
}

fn sent(id: u64, state: &str, done: u64, total: u64, detail: &str) -> Row {
    (
        id,
        "phone-key".into(),
        true,
        state.into(),
        done,
        total,
        detail.into(),
        "big.bin".into(),
        Vec::new(),
    )
}

fn received(id: u64, state: &str, name: &str, saved: &[(&str, u64)]) -> Row {
    let total = saved.iter().map(|(_, size)| size).sum();
    (
        id,
        "k".into(),
        false,
        state.into(),
        total,
        total,
        String::new(),
        name.into(),
        saved
            .iter()
            .map(|(path, size)| ((*path).to_owned(), *size))
            .collect(),
    )
}

fn states(transfers: &Transfers) -> Vec<(u64, String)> {
    transfers
        .json(&|_| "Phone".into())
        .iter()
        .map(|t| {
            (
                t["id"].as_u64().unwrap(),
                t["state"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn rows_merge_by_id_and_the_newest_comes_first() {
    let mut transfers = Transfers::default();
    assert_eq!(transfers.merge(row(1, "sending", 0, 10)), Arrival::New);
    assert_eq!(transfers.merge(row(2, "sending", 0, 10)), Arrival::New);
    assert_eq!(transfers.merge(row(1, "done", 10, 10)), Arrival::Known);
    assert_eq!(
        states(&transfers),
        [(2, "sending".into()), (1, "done".into())]
    );
    assert_eq!(transfers.finished(), 1);
}

#[test]
fn each_transfer_has_its_second_line_ready() {
    let mut transfers = Transfers::default();
    transfers.merge(sent(1, "sending", 312_000_000, 840_000_000, ""));
    transfers.merge(received(2, "done", "a.jpg", &[("/d/a.jpg", 6_100_000)]));
    transfers.merge(sent(3, "canceled", 1_000_000, 4_000_000, ""));
    transfers.merge(sent(4, "failed", 0, 9, "the link dropped"));
    let lines: Vec<(Value, Value)> = transfers
        .json(&|_| "Tab".into())
        .iter()
        .map(|t| (t["detail"].clone(), t["sized"].clone()))
        .collect();
    assert_eq!(
        lines,
        [
            (json!("Failed · the link dropped"), json!(false)),
            (json!("Cancelled"), json!(true)),
            (json!(""), json!(true)),
            (json!("To Tab"), json!(true)),
        ]
    );
    let names: Vec<Value> = transfers
        .json(&|_| "Tab".into())
        .iter()
        .map(|t| t["name"].clone())
        .collect();
    assert_eq!(names, ["big.bin", "big.bin", "a.jpg", "big.bin"]);
}

#[test]
fn only_a_received_file_names_where_it_was_saved() {
    let mut transfers = Transfers::default();
    transfers.merge(received(1, "done", "a.jpg", &[("/d/a.jpg", 9)]));
    transfers.merge(received(2, "receiving", "b.jpg", &[]));
    transfers.merge(sent(3, "done", 9, 9, "Sent big.bin to Tab"));
    let paths: Vec<Value> = transfers
        .json(&|_| "Tab".into())
        .iter()
        .map(|t| t["path"].clone())
        .collect();
    assert_eq!(paths, [Value::Null, Value::Null, json!("/d/a.jpg")]);
}

#[test]
fn a_transfer_is_stamped_once_when_it_ends() {
    let mut transfers = Transfers::default();
    let ended = |transfers: &Transfers| transfers.json(&|_| "Tab".into())[0]["ended"].clone();
    transfers.merge(row(1, "sending", 1, 9));
    assert_eq!(ended(&transfers), Value::Null);
    transfers.merge(row(1, "done", 9, 9));
    let stamp = ended(&transfers);
    assert!(stamp.as_i64().is_some_and(|ms| ms > 0));
    transfers.merge(row(1, "done", 9, 9));
    assert_eq!(ended(&transfers), stamp);
}

#[test]
fn progress_spans_the_running_transfers_only() {
    let mut transfers = Transfers::default();
    assert!((transfers.progress() - NO_PROGRESS).abs() < f64::EPSILON);
    transfers.merge(row(1, "sending", 30, 100));
    transfers.merge(row(2, "sending", 70, 100));
    transfers.merge(row(3, "done", 5, 5));
    assert!((transfers.progress() - 0.5).abs() < f64::EPSILON);
}

#[test]
fn a_received_file_is_named_after_where_it_was_saved() {
    let mut transfers = Transfers::default();
    transfers.merge(received(
        4,
        "done",
        "a b.pdf",
        &[("/home/x/Downloads/a b (2).pdf", 9)],
    ));
    assert_eq!(transfers.json(&|_| String::new())[0]["name"], "a b (2).pdf");
    assert_eq!(
        transfers.saved_file(4, 0),
        Some(Path::new("/home/x/Downloads/a b (2).pdf"))
    );
}

#[test]
fn several_received_files_run_as_one_row_and_arrive_as_one_row_each() {
    let mut transfers = Transfers::default();
    transfers.merge(received(6, "receiving", "3 videos", &[("/d/a.mp4", 100)]));
    let running = transfers.json(&|_| "Phone".into());
    assert_eq!(running.len(), 1);
    assert_eq!(running[0]["name"], "3 videos");
    assert_eq!(running[0]["path"], Value::Null);
    assert_eq!(transfers.saved_file(6, 0), None);

    transfers.merge(received(
        6,
        "done",
        "3 videos",
        &[("/d/a.mp4", 100), ("/d/b.mp4", 20), ("/d/c (2).mp4", 3)],
    ));
    let arrived: Vec<(Value, Value, Value, Value)> = transfers
        .json(&|_| "Phone".into())
        .iter()
        .map(|t| {
            (
                t["file"].clone(),
                t["name"].clone(),
                t["path"].clone(),
                t["total"].clone(),
            )
        })
        .collect();
    assert_eq!(
        arrived,
        [
            (json!(0), json!("a.mp4"), json!("/d/a.mp4"), json!(100)),
            (json!(1), json!("b.mp4"), json!("/d/b.mp4"), json!(20)),
            (
                json!(2),
                json!("c (2).mp4"),
                json!("/d/c (2).mp4"),
                json!(3)
            ),
        ]
    );
    assert_eq!(transfers.saved_file(6, 2), Some(Path::new("/d/c (2).mp4")));
    assert_eq!(transfers.saved_file(6, 3), None);
    assert_eq!(transfers.finished(), 1);
}

#[test]
fn a_restarted_service_fails_what_it_no_longer_lists_and_clearing_keeps_running_ones() {
    let mut transfers = Transfers::default();
    transfers.merge(row(1, "sending", 0, 10));
    transfers.merge(row(2, "sending", 0, 10));
    transfers.merge(row(3, "refused", 0, 10));
    let new_keys = transfers.running_now(vec![row(2, "sending", 4, 10), row(5, "sending", 0, 1)]);
    assert_eq!(new_keys, ["phone-key"]);
    assert_eq!(
        states(&transfers),
        [
            (5, "sending".into()),
            (3, "refused".into()),
            (2, "sending".into()),
            (1, "failed".into())
        ]
    );
    transfers.clear_finished();
    assert_eq!(
        states(&transfers),
        [(5, "sending".into()), (2, "sending".into())]
    );
    assert!(transfers.is_running(2));
    assert!(!transfers.is_running(1));
}
