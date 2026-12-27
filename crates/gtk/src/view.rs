//! What the window says, worked out apart from the window so it can be tested.
use erle_core::check::Found;
use erle_core::spine::{BlockId, Op, Spine};
use std::path::{Path, PathBuf};


/// The characters from `start` to `end`.
pub fn cut(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end.saturating_sub(start)).collect()
}

/// The words a finding is about, which is what is remembered when it is dismissed.
pub fn about(text: &str, found: &Found) -> String {
    cut(text, found.start, found.end)
}

/// Moving a block one place up or down, as the change to ask for. Nothing at either end.
pub fn step(doc: &Spine, id: BlockId, up: bool) -> Option<Op> {
    let blocks = doc.blocks();
    let first = usize::from(doc.properties().is_some());
    let at = blocks.iter().position(|b| b.id == id).filter(|at| *at >= first)?;
    let after = if up {
        if at == first {
            return None;
        }
        (at >= first + 2).then(|| blocks[at - 2].id)
    } else {
        Some(blocks.get(at + 1)?.id)
    };
    Some(Op::Move { id, after })
}

/// The next level when "Heading" is pressed: text, then a heading of each size, then text again.
pub fn next_level(level: u8) -> u8 {
    (level + 1) % 4
}


/// One of the notes that say how Erle behaves, as the list on the left shows it: what it is
/// called, and the line under its title when it is open.
pub fn setting(note: &str) -> (String, &'static str) {
    match note {
        "Settings" => ("Settings".into(), ""),
        "Style sheet" => ("Names and spellings".into(), "What Erle hears = how you spell it"),
        "Erle/Editor" => ("Notes for the editor".into(), ""),
        kind => (kind.trim_start_matches("Templates/Writing/").to_string(), ""),
    }
}

/// Where the folder is remembered between runs.
pub fn remembered(config: &Path) -> PathBuf {
    config.join("erle").join("folder")
}

/// The folder to open: the one asked for, else the one remembered, else the one the service
/// keeps, if it is still there.
pub fn folder(asked: Option<String>, config: &Path) -> Option<PathBuf> {
    asked
        .or_else(|| std::fs::read_to_string(remembered(config)).ok())
        .or_else(|| crate::client::setting(&std::fs::read_to_string(config.join("erle").join("env")).ok()?, "ERLE_FOLDER"))
        .map(|f| PathBuf::from(f.trim_end_matches(['\n', '\r'])))
        .filter(|f| f.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::spine::apply;

    fn doc(blocks: &[(u8, &str, erle_core::spine::Kind)]) -> Spine {
        blocks.iter().fold(Spine::default(), |s, (level, text, kind)| {
            let after = s.blocks().last().map(|b| b.id);
            apply(&s, &Op::Add { after, level: *level, text: (*text).into(), kind: *kind }).unwrap()
        })
    }

    #[test]
    fn a_block_moves_one_place_and_never_above_the_properties() {
        let texts = |d: &Spine| d.blocks().iter().map(|b| b.text.clone()).collect::<Vec<_>>();
        let d = doc(&[(0, "a", erle_core::spine::Kind::Said), (0, "b", erle_core::spine::Kind::Said), (0, "c", erle_core::spine::Kind::Said)]);
        assert_eq!(step(&d, 0, true), None);
        assert_eq!(step(&d, 2, false), None);
        assert_eq!(step(&d, 9, true), None);
        assert_eq!(texts(&apply(&d, &step(&d, 2, true).unwrap()).unwrap()), ["a", "c", "b"]);
        assert_eq!(texts(&apply(&d, &step(&d, 1, true).unwrap()).unwrap()), ["b", "a", "c"]);
        assert_eq!(texts(&apply(&d, &step(&d, 0, false).unwrap()).unwrap()), ["b", "a", "c"]);
        let p = apply(&Spine::default(), &Op::Absorb { markdown: "---\na: b\n---\n\none\n\ntwo\n".into() }).unwrap();
        let (props, one, two) = (p.blocks()[0].id, p.blocks()[1].id, p.blocks()[2].id);
        assert_eq!((step(&p, props, false), step(&p, one, true)), (None, None));
        let moved = apply(&p, &step(&p, two, true).unwrap()).unwrap();
        assert_eq!(moved.blocks().iter().map(|b| b.id).collect::<Vec<_>>(), [props, two, one]);
        assert_eq!((0..5).map(next_level).collect::<Vec<_>>(), [1, 2, 3, 0, 1]);
    }

    #[test]
    fn the_notes_that_say_how_erle_behaves_are_called_what_they_are() {
        assert_eq!(setting("Style sheet").0, "Names and spellings");
        assert_eq!(setting("Erle/Editor").0, "Notes for the editor");
        assert_eq!(setting("Templates/Writing/Board paper"), ("Board paper".into(), ""));
    }

    #[test]
    fn the_folder_is_the_one_asked_for_or_the_one_remembered_if_it_is_still_there() {
        let disk = tempfile::tempdir().unwrap();
        let (config, notes) = (disk.path().join("config"), disk.path().join("Notes"));
        std::fs::create_dir_all(&notes).unwrap();
        assert_eq!(folder(None, &config), None);
        std::fs::create_dir_all(config.join("erle")).unwrap();
        std::fs::write(config.join("erle").join("env"), format!("ERLE_KEY=x\nERLE_FOLDER=\"{}\"\n", notes.display())).unwrap();
        assert_eq!(folder(None, &config), Some(notes.clone()), "the one the service keeps");
        std::fs::remove_file(config.join("erle").join("env")).unwrap();
        assert_eq!(folder(Some(notes.display().to_string()), &config), Some(notes.clone()));
        std::fs::create_dir_all(remembered(&config).parent().unwrap()).unwrap();
        std::fs::write(remembered(&config), format!("{}\n", notes.display())).unwrap();
        assert_eq!(folder(None, &config), Some(notes.clone()));
        std::fs::remove_dir(&notes).unwrap();
        assert_eq!(folder(None, &config), None, "a folder that has gone is asked for again");
    }
}
