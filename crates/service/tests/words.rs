//! Every code the service answers with has its sentence.

use erle_core::words::sentence;

/// What stands between the parentheses that this text begins inside of.
fn within(text: &str) -> &str {
    let mut deep = 1;
    let end = text.char_indices().find(|(_, c)| {
        deep += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        deep == 0
    });
    &text[..end.expect("it is closed").0]
}

#[test]
fn every_code_that_is_answered_has_a_sentence() {
    let mut codes = Vec::new();
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let source = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for call in source.split("refuse(").skip(1).map(within).filter(|call| !call.starts_with("code: ")) {
            let said: Vec<String> = call.split('"').skip(1).step_by(2).map(String::from).collect();
            // Not a code written out: one of these, which are tried below, or a reason in words.
            let known = ["editors::NONE", "trouble.code()", "&why"].iter().any(|end| call.ends_with(end));
            assert!(known || !said.is_empty(), "refuse({call}): is there a sentence for it?");
            codes.extend(said);
        }
    }
    assert!(codes.len() > 30, "only {} found", codes.len());
    codes.extend([erle_service::editors::NONE, erle_service::editors::NO_SIGN_IN].map(String::from));
    use erle_service::vault::Trouble;
    codes.extend([Trouble::Name, Trouble::NotThere, Trouble::Taken, Trouble::Changed, Trouble::Folder(String::new())].map(|t| t.code().to_string()));
    for code in codes {
        assert!(sentence(&code).is_some(), "\"{code}\" has no sentence in crates/core/src/words.rs");
    }
}
