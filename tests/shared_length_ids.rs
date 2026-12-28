//! Two overall sizes between the same two curved ends (#477): the reporter's two overlapping
//! discs, 52 mm along x and 54 mm along y between faces 0 and 6. Each size has an id of its own,
//! is saved on its own, and no saved answer moves from one to the other.

mod common;

use serde_json::{Map, Value, json};
use specify_pmi::part::{self, File, LoadedPart};
use specify_pmi::{api, carry, resume, rules};

const OLD: &str = "length:planes:0-6";
const X: &str = "length:planes:0-6-0";
const Y: &str = "length:planes:0-6-1";

fn load(name: &str) -> LoadedPart {
    let path = common::fixtures().join("shared_ends").join(name);
    part::load(&path, None).unwrap()
}

fn file(bytes: Vec<u8>) -> File {
    File::of_bytes(std::path::Path::new("part.step"), bytes).unwrap()
}

/// `loaded` with `edits` saved, opened again.
fn saved(loaded: &LoadedPart, edits: Value) -> LoadedPart {
    part::load_bytes("saved.step", common::apply_edits(loaded, edits).bytes).unwrap()
}

fn row(analysis: &Value, id: &str) -> Value {
    let rows = analysis["table"]["rows"].as_array().unwrap();
    let found: Vec<_> = rows.iter().filter(|r| r["id"] == id).collect();
    assert_eq!(found.len(), 1, "{id}: {found:?}");
    found[0].clone()
}

fn has_row(analysis: &Value, id: &str) -> bool {
    let rows = analysis["table"]["rows"].as_array().unwrap();
    rows.iter().any(|r| r["id"] == id)
}

/// The lengths the file states, in mm, in order of size.
fn lengths(analysis: &Value) -> Vec<f64> {
    let mut out: Vec<f64> = analysis["existing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "Location_LinearDistance")
        .map(|e| (e["value"].as_f64().unwrap() * 1e6).round() / 1e6)
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Each open general row with its suggestion, as the interview asks them.
fn asked(analysis: &Value) -> Vec<(String, String)> {
    let answers = analysis["resume"]["answers"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let questions = rules::questions(analysis, &answers).unwrap();
    rules::open_questions(&questions, &answers)
        .into_iter()
        .filter(|q| q.id.starts_with("length:planes:0-6"))
        .map(|q| {
            let text = q.default.as_ref().unwrap().as_str().unwrap();
            (q.id.clone(), text.to_owned())
        })
        .collect()
}

fn both() -> Vec<(String, String)> {
    vec![
        (X.into(), "52 ±0.3 from face 6".into()),
        (Y.into(), "54 ±0.3 from face 6".into()),
    ]
}

fn refusal(loaded: &LoadedPart, edits: Value) -> String {
    let list = specify_pmi::edits::parse_value(edits).unwrap();
    let failures = specify_pmi::writer::apply::apply(loaded, &list).unwrap_err();
    format!("{failures:?}")
}

#[test]
fn each_size_is_asked_under_an_id_of_its_own() {
    let analysis = api::analyse(&load("two_discs.step")).unwrap();
    assert_eq!(asked(&analysis), both());
    for (id, text) in both() {
        let row = row(&analysis, &id);
        assert_eq!(
            (&row["state"], &row["suggestion"]),
            (&json!("gap"), &json!(text))
        );
    }
    assert!(!has_row(&analysis, OLD));
}

/// Placed at another angle, the frame turns with the part: the ids and sizes are the part's own.
#[test]
fn a_turned_part_has_the_same_ids() {
    let analysis = api::analyse(&load("two_discs_turned.step")).unwrap();
    assert_eq!(asked(&analysis), both());
}

/// Curved ends that bound the part along one axis only keep the ids they had.
#[test]
fn one_size_between_two_curved_ends_keeps_its_id() {
    let analysis = api::analyse(&load("one_size_each.step")).unwrap();
    for id in ["length:planes:2-4", "length:planes:0-5"] {
        assert_eq!(row(&analysis, id)["state"], "gap", "{id}");
    }
}

#[test]
fn both_suggestions_are_saved_together() {
    let out = saved(
        &load("two_discs.step"),
        json!({"accept_suggestions": [X, Y]}),
    );
    let analysis = api::analyse(&out).unwrap();
    assert_eq!(lengths(&analysis), [52.0, 54.0]);
    assert!(
        row(&analysis, X)["value"]
            .as_str()
            .unwrap()
            .starts_with("52")
    );
    assert!(
        row(&analysis, Y)["value"]
            .as_str()
            .unwrap()
            .starts_with("54")
    );
    assert_eq!(asked(&analysis), []);
}

/// Before the fix "±0.05" on the shared id wrote 54 and the 52 was not asked again.
#[test]
fn a_tolerance_on_one_size_leaves_the_other_open() {
    let part = load("two_discs.step");
    for (first, second, stated) in [(X, Y, 52.0), (Y, X, 54.0)] {
        let one = saved(&part, json!({"fill": {first: "±0.05"}}));
        let analysis = api::analyse(&one).unwrap();
        assert_eq!(lengths(&analysis), [stated]);
        assert_eq!(row(&analysis, first)["state"], "stated");
        assert_eq!(row(&analysis, second)["state"], "gap");
        assert_eq!(asked(&analysis).len(), 1);

        // The other is saved after it, beside it.
        let two = saved(&one, json!({"accept_suggestions": [second]}));
        let analysis = api::analyse(&two).unwrap();
        assert_eq!(lengths(&analysis), [52.0, 54.0]);
        assert_eq!(
            row(&analysis, first)["requirements"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            row(&analysis, second)["requirements"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_ne!(
            row(&analysis, first)["requirements"][0]["number"],
            row(&analysis, second)["requirements"][0]["number"]
        );
    }
}

#[test]
fn a_changed_tolerance_stays_on_its_size() {
    let part = saved(
        &load("two_discs.step"),
        json!({"fill": {X: "±0.05", Y: "±0.1"}}),
    );
    let expect = row(&api::analyse(&part).unwrap(), X)["value"].clone();
    let out = saved(
        &part,
        json!({"change": {X: {"to": "±0.02", "expect": expect}}}),
    );
    let analysis = api::analyse(&out).unwrap();
    assert_eq!(row(&analysis, X)["value"], "52 ±0.02");
    assert_eq!(row(&analysis, Y)["value"], "54 ±0.1");
}

#[test]
fn none_turns_down_one_size() {
    let out = saved(&load("two_discs.step"), json!({"fill": {X: "none"}}));
    let analysis = api::analyse(&out).unwrap();
    assert_eq!(row(&analysis, X)["state"], "decided_none");
    assert_eq!(asked(&analysis), [both()[1].clone()]);
}

/// The stored "none" keeps the size it was given for. Were the part's frame turned by a later
/// quiddity, the id would name the other size: the answer is reported and the row asked again.
#[test]
fn a_none_is_not_moved_to_a_size_it_was_not_given_for() {
    let out = saved(&load("two_discs.step"), json!({"fill": {X: "none"}}));
    let payload = Value::Object(resume::stored(&out.bytes).remove(&0).unwrap());
    assert_eq!(payload[resume::LENGTHS], json!({X: 52.0}));

    let mut turned = payload.clone();
    turned[resume::LENGTHS] = json!({X: 54.0});
    let text = String::from_utf8(out.bytes.to_vec()).unwrap();
    let encode = |p: &Value| resume::encode(p);
    let changed = text.replace(&encode(&payload), &encode(&turned));
    assert_ne!(changed, text);
    let again = part::load_bytes("turned.step", changed.into_bytes()).unwrap();
    let analysis = api::analyse(&again).unwrap();
    assert_eq!(asked(&analysis), both());
    let dropped = &analysis["resume"]["dropped_answers"][0];
    assert_eq!(dropped["id"], X);
    assert!(
        dropped["reason"].as_str().unwrap().contains("54 mm"),
        "{dropped}"
    );

    // A file with no lengths beside its answers (another tool's) is read as it stands.
    let mut bare = payload.clone();
    bare.as_object_mut().unwrap().remove(resume::LENGTHS);
    let plain = text.replace(&encode(&payload), &encode(&bare));
    let analysis = api::analyse(&part::load_bytes("bare.step", plain.into_bytes()).unwrap());
    assert_eq!(row(&analysis.unwrap(), X)["state"], "decided_none");
}

/// A file saved before the fix with "none" for the shared id: it turned down both sizes with
/// one answer, so both are asked again, and it is said why.
#[test]
fn an_old_none_goes_to_neither_size() {
    let analysis = api::analyse(&load("two_discs_none_old_id.step.gz")).unwrap();
    assert_eq!(asked(&analysis), both());
    let dropped = analysis["resume"]["dropped_answers"].as_array().unwrap();
    let old: Vec<_> = dropped.iter().filter(|d| d["id"] == OLD).collect();
    assert_eq!(old.len(), 1, "{dropped:?}");
    let reason = old[0]["reason"].as_str().unwrap();
    assert!(reason.contains(X) && reason.contains(Y), "{reason}");
}

/// The same where only one of the two is still open: it must not take the old answer.
#[test]
fn an_old_none_does_not_go_to_the_size_left_open() {
    let one = saved(&load("two_discs.step"), json!({"fill": {Y: "±0.05"}}));
    let analysis = api::analyse(&one).unwrap();
    let answers = Map::from_iter([(OLD.to_owned(), json!("none"))]);
    let (followed, moves) = rules::followed_answers(&analysis, &answers).unwrap();
    assert_eq!((followed, moves), (answers.clone(), vec![]));
    let unasked = rules::unasked_answers(&analysis, &answers).unwrap();
    assert!(unasked.iter().any(|(id, _)| id == OLD), "{unasked:?}");
}

/// A file saved before the fix with "±0.05": it states 54, so 52 is asked.
#[test]
fn an_old_tolerance_is_the_size_the_file_states() {
    let analysis = api::analyse(&load("two_discs_tolerance_old_id.step.gz")).unwrap();
    assert_eq!(lengths(&analysis), [54.0]);
    assert_eq!(row(&analysis, Y)["value"], "54 ±0.05");
    assert_eq!(asked(&analysis), [both()[0].clone()]);
}

/// A saved approval names its length, which says which size it was for.
#[test]
fn an_old_approval_follows_its_length() {
    let analysis = api::analyse(&load("two_discs.step")).unwrap();
    for (id, text) in both() {
        let answers = Map::from_iter([(OLD.to_owned(), json!(text))]);
        let (followed, moves) = rules::followed_answers(&analysis, &answers).unwrap();
        assert_eq!(followed, Map::from_iter([(id.clone(), json!(text))]));
        assert_eq!((moves[0].from.as_str(), &moves[0].to), (OLD, &id));
    }
    for value in ["±0.05", "none", "53 ±0.3 from face 6"] {
        let answers = Map::from_iter([(OLD.to_owned(), json!(value))]);
        let (followed, moves) = rules::followed_answers(&analysis, &answers).unwrap();
        assert_eq!((followed, moves), (answers, vec![]), "{value}");
    }
}

#[test]
fn an_edit_list_with_the_old_id_is_told_the_new_ones() {
    for value in ["±0.05", "none", "54 ±0.3 from face 6"] {
        let why = refusal(&load("two_discs.step"), json!({"fill": {OLD: value}}));
        assert!(why.contains(X) && why.contains(Y), "{value}: {why}");
    }
}

/// Both sizes 53: the value does not tell them apart, the axis stored with a dimension does.
#[test]
fn two_equal_sizes_are_told_apart() {
    let part = load("two_discs_equal.step");
    let analysis = api::analyse(&part).unwrap();
    let [x, y] = [0, 1].map(|i| asked(&analysis)[i].clone());
    assert_eq!((x.0.as_str(), y.0.as_str()), (X, Y));
    assert_eq!(x.1, y.1);

    let one = saved(&part, json!({"fill": {Y: "±0.05"}}));
    let analysis = api::analyse(&one).unwrap();
    assert_eq!(row(&analysis, Y)["state"], "stated");
    assert_eq!(row(&analysis, X)["state"], "gap");
    let two = saved(&one, json!({"accept_suggestions": [X]}));
    assert_eq!(lengths(&api::analyse(&two).unwrap()), [53.0, 53.0]);

    // A changed tolerance keeps the axis with it.
    let change = json!({"change": {Y: {"to": "±0.02", "expect": "53 ±0.05"}}});
    for (file, state) in [(&one, "gap"), (&two, "stated")] {
        let analysis = api::analyse(&saved(file, change.clone())).unwrap();
        assert_eq!(row(&analysis, Y)["value"], "53 ±0.02");
        assert_eq!(row(&analysis, X)["state"], state);
    }

    // An old answer cannot say which it was for, even with its length.
    let analysis = api::analyse(&part).unwrap();
    let answers = Map::from_iter([(OLD.to_owned(), json!(x.1))]);
    let (followed, moves) = rules::followed_answers(&analysis, &answers).unwrap();
    assert_eq!((followed, moves), (answers, vec![]));
}

/// Carried onto the same part turned in space, each requirement stays on its size.
#[test]
fn carry_keeps_each_requirement_on_its_size() {
    let new = load("two_discs_turned.step");
    for (first, second, value) in [(X, Y, "52 ±0.3"), (Y, X, "54 ±0.3")] {
        let old = saved(
            &load("two_discs.step"),
            json!({"accept_suggestions": [first], "fill": {second: "none"}}),
        );
        let outcome = carry::carry(&file(old.bytes.to_vec()), &file(new.bytes.to_vec())).unwrap();
        let out = part::load_bytes("out.step", outcome.bytes.unwrap()).unwrap();
        let analysis = api::analyse(&out).unwrap();
        assert_eq!(row(&analysis, first)["value"], value);
        assert_eq!(row(&analysis, second)["state"], "decided_none");
    }
}

/// Where the part's coordinates are turned instead (another CAD system's export), the frame may
/// not turn with them, and x and y change places: no answer may go to the other size, equal or not.
#[test]
fn carry_never_moves_an_answer_to_the_other_size() {
    for (old, turned, why) in [
        ("baked_0", "baked_90", "in the new revision"),
        ("baked_0", "baked_270", "in the new revision"),
        ("baked_equal_0", "baked_equal_90", "cannot be told"),
        ("baked_equal_0", "baked_equal_270", "cannot be told"),
        ("baked_equal_0", "baked_revised_270", "in the old revision"),
    ] {
        let old = saved(
            &load(&format!("{old}.step")),
            json!({"accept_suggestions": [X], "fill": {Y: "none"}}),
        );
        let new = load(&format!("{turned}.step"));
        let outcome = carry::carry(&file(old.bytes.to_vec()), &file(new.bytes.to_vec())).unwrap();
        let report = json!(outcome.report);
        // At 90 degrees the approved one is refused first for its reversed sides.
        assert!(!not_carried(&report, X).is_empty());
        assert!(not_carried(&report, Y).contains(why), "{turned}: {report}");
        assert_eq!(report["carried"], json!([]));
        assert_eq!(report["decided_none"], json!([]));
    }
}

/// Onto a file that has the answers already, the new file's stand: nothing is listed.
#[test]
fn carry_onto_the_same_answers_lists_nothing() {
    let part = load("two_discs_equal.step");
    let edits = json!({"accept_suggestions": [X], "fill": {Y: "none"}});
    let step = file(saved(&part, edits).bytes.to_vec());
    let report = carry::carry(&step, &step).unwrap().report;
    assert!(report.not_carried.is_empty(), "{}", json!(report));
    assert_eq!(report.verdict(), "ok");
}

/// "none" for the 52 in the old file and for the 54 in the new one, under one id: not the same
/// answer, so the old one is listed.
#[test]
fn carry_tells_a_none_for_each_size_apart() {
    let none = |name: &str| {
        let edits = json!({"fill": {X: "none"}});
        file(saved(&load(name), edits).bytes.to_vec())
    };
    for turned in ["baked_90.step", "baked_270.step"] {
        let report = carry::carry(&none("baked_0.step"), &none(turned))
            .unwrap()
            .report;
        assert!(not_carried(&json!(report), X).contains("measures 54 mm"));
        assert_eq!(report.verdict(), "decide");
    }
}

/// An old "none" that says neither size is listed by carry too, with the reason.
#[test]
fn carry_lists_an_old_none() {
    let old = load("two_discs_none_old_id.step.gz");
    let new = load("two_discs_turned.step");
    let outcome = carry::carry(&file(old.bytes.to_vec()), &file(new.bytes.to_vec())).unwrap();
    let report = json!(outcome.report);
    let reason = not_carried(&report, OLD);
    assert!(reason.contains(X) && reason.contains(Y), "{report}");
    assert_eq!(outcome.report.verdict(), "decide");
}

/// Two solids: the second has a curved face on one of the bounds too, and the 54 is measured to
/// it. The two sizes are between different faces, so the ids stay as they were, and so do answers.
#[test]
fn sizes_between_different_faces_keep_their_ids() {
    let part = load("two_solids.step");
    let analysis = api::analyse(&part).unwrap();
    for (id, size) in [(OLD, "52 "), ("length:planes:0-17", "54 ")] {
        let suggestion = row(&analysis, id)["suggestion"].clone();
        assert!(suggestion.as_str().unwrap().starts_with(size), "{id}");
    }
    assert!(!has_row(&analysis, X));
    let out = saved(&part, json!({"fill": {OLD: "none"}}));
    let analysis = api::analyse(&out).unwrap();
    assert_eq!(row(&analysis, OLD)["state"], "decided_none");
}

/// `loaded` as another tool would write its dimensions: without what Specify stores beside them.
fn anothers(loaded: &LoadedPart) -> LoadedPart {
    let text = String::from_utf8(loaded.bytes.to_vec()).unwrap();
    let bare = text
        .replace("specify dimension plan", "another note")
        .replace("location.length.", "other.");
    assert_ne!(bare, text);
    part::load_bytes("another.step", bare.into_bytes()).unwrap()
}

/// A length with no axis stored goes to the size its value is, and keeps its number however
/// often its tolerance is changed.
#[test]
fn another_tools_length_keeps_its_number() {
    let one = saved(&load("two_discs.step"), json!({"fill": {X: "±0.05"}}));
    let wider = saved(
        &anothers(&one),
        json!({"change": {X: {"to": "±0.2", "expect": "52 ±0.05"}}}),
    );
    let mixed = saved(
        &wider,
        json!({"change": {X: {"to": "±0.02", "expect": "52 ±0.2"}}, "accept_suggestions": [Y]}),
    );
    let analysis = api::analyse(&mixed).unwrap();
    assert_eq!(row(&analysis, X)["value"], "52 ±0.02");
    assert_eq!(row(&analysis, X)["requirements"][0]["number"], "#1");
    assert_eq!(row(&analysis, Y)["requirements"][0]["number"], "#2");
}

/// One that says neither of two equal sizes is kept and reported, and both are asked.
#[test]
fn a_length_that_is_neither_size_is_reported() {
    let one = saved(&load("two_discs_equal.step"), json!({"fill": {X: "±0.05"}}));
    let (analysis, warnings) = api::analyse_reporting(&anothers(&one)).unwrap();
    assert_eq!(asked(&analysis).len(), 2);
    let said = |w: &&String| w.contains(X) && w.contains(Y);
    assert_eq!(warnings.iter().filter(said).count(), 1, "{warnings:?}");
}

/// Why `report` lists `id` as not carried.
fn not_carried(report: &Value, id: &str) -> String {
    let left = report["not_carried"].as_array().unwrap();
    let found: Vec<_> = left.iter().filter(|n| n["id"] == id).collect();
    assert_eq!(found.len(), 1, "{id}: {report}");
    found[0]["reason"].as_str().unwrap().to_owned()
}

/// Onto a part whose sizes are others (53 both ways), neither is taken: they are listed.
#[test]
fn carry_lists_a_requirement_whose_size_differs() {
    let old = saved(
        &load("two_discs.step"),
        json!({"accept_suggestions": [X], "fill": {Y: "none"}}),
    );
    let new = load("two_discs_equal.step");
    let outcome = carry::carry(&file(old.bytes.to_vec()), &file(new.bytes.to_vec())).unwrap();
    let report = json!(outcome.report);
    for id in [X, Y] {
        let reason = not_carried(&report, id);
        assert!(reason.contains("measures 53 mm"), "{id}: {report}");
    }
}
