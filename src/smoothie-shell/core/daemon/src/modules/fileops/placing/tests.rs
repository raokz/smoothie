use super::*;

#[test]
fn temp_names_are_hidden_marked_and_fit_a_name() {
    let placer = Placer::new(JobId(7), MountKind::Local);
    assert_eq!(
        placer.temp_name(OsStr::new("a.txt")),
        ".a.txt.smoothie-part-7"
    );
    let long = "x".repeat(255);
    assert_eq!(placer.temp_name(OsStr::new(&long)).len(), 255);
}

#[test]
fn long_names_are_cut_between_characters() {
    let placer = Placer::new(JobId(7), MountKind::Local);
    let wide = "日".repeat(85);

    let temp = placer.temp_name(OsStr::new(&wide));

    assert!(temp.len() <= LONGEST_NAME_BYTES);
    assert!(temp.to_str().is_some(), "{temp:?}");
}
