//! Against the model itself: `ERLE_TIDY=<its folder> cargo test -p erle-tidy -- --ignored`.

use erle_tidy::Tidy;

fn open() -> Tidy {
    Tidy::open(std::env::var("ERLE_TIDY").expect("ERLE_TIDY is the folder the model is in").as_ref()).unwrap()
}

#[test]
#[ignore = "needs the model"]
fn said_and_written() {
    let tidy = open();
    for (heard, written) in [
        ("um so the the lira dropped twenty per cent in march and uh we ate all of it", "So the lira dropped twenty per cent in march and we ate all of it."),
        ("Let's meet on Tuesday, sorry, Wednesday at three.", "Let's meet on Wednesday at three."),
        ("i don't want to touch prices before april no wait before may", "I don't want to touch prices before may."),
        ("we should we should tell Ingrid before the ninth", "We should tell Ingrid before the ninth."),
        ("Nobody on the board knows yet, you know.", "Nobody on the board knows yet."),
        ("That's how the that's how the light gets in", "That's how the light gets in."),
        // How somebody talks, and not a slip.
        ("I mean what I say and I say what I mean.", "I mean what I say and I say what I mean."),
        ("You know the one I mean the blue one by the harbour.", "You know the one I mean the blue one by the harbour."),
        ("She had had enough.", "She had had enough."),
        ("It's kind of a mess but it's my mess.", "It's kind of a mess but it's my mess."),
        ("Not March, not April.", "Not March, not April."),
        ("Please scratch that itch for me.", "Please scratch that itch for me."),
        ("I mean every word of it.", "I mean every word of it."),
        ("We want a big big change.", "We want a big big change."),
        ("That that he said was wrong.", "That that he said was wrong."),
        ("If you have to go you have to go.", "If you have to go you have to go."),
        ("She would rather stay at home.", "She would rather stay at home."),
        ("The cat will scratch that sofa.", "The cat will scratch that sofa."),
        ("She had a son, no daughters.", "She had a son, no daughters."),
        ("We talked for years and years.", "We talked for years and years."),
        // What was said wrong goes, with the words that take it back.
        ("Let's meet at nine actually make it ten.", "Let's meet at ten."),
        ("We ship Monday scratch that Tuesday.", "We ship Tuesday."),
        ("The soup needs salt no pepper.", "The soup needs pepper."),
        ("Ask Åse, sorry, ask Ragnhild about the tram.", "Ask Ragnhild about the tram."),
        ("We're meeting Håkon in Tromsø, I mean in Bodø.", "We're meeting Håkon in Bodø."),
        ("It cost forty quid, no, fifty quid.", "It cost fifty quid."),
        ("Um, twenty people came.", "Twenty people came."),
        ("I was going, um, to say it.", "I was going to say it."),
        // Another language is not touched.
        ("er du hjemme i morgen", "er du hjemme i morgen"),
        ("Det er er litt rart. Um, but I like it.", "Det er er litt rart. But I like it."),
        ("", ""),
        ("Um.", "Um."),
    ] {
        assert_eq!(tidy.tidy(heard).unwrap(), written);
    }
}

#[test]
#[ignore = "needs the model"]
fn a_long_one_is_read_to_its_end() {
    let tidy = open();
    let one = "We went down to the harbour and um the boats were in. ";
    let written = tidy.tidy(&one.repeat(80)).unwrap();
    assert_eq!(written.matches("harbour").count(), 80);
    assert_eq!(written.matches("um").count(), 0);
}
