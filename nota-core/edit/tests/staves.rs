mod common;
use common::*;
use nota_edit::*;
use nota_score::*;
use nota_script::write;

const PAIR: &str = "!staff(u,treble){C4} !staff(l,bass){G3}";

#[test]
fn brace_and_ungroup_preserve_notes_and_allow_saving_the_source() {
    let mut e = editor(PAIR);
    let original = e.score().clone();
    let ids = events(&e);
    let staves = music(&e).staves().map(|s| s.id).collect();
    e.apply_checked(
        Command::GroupStaves {
            staves,
            brace: true,
        },
        |s| write(s).map(drop),
    )
    .unwrap();
    assert_eq!(music(&e).parts.len(), 1);
    assert_eq!(
        write(e.score()).unwrap(),
        format!("!group(brace){{{PAIR}}}")
    );
    let group = e.selection().group.unwrap();
    e.apply_checked(Command::Ungroup { group }, |s| write(s).map(drop))
        .unwrap();
    assert_eq!(music(&e).parts.len(), 2);
    assert_eq!(write(e.score()).unwrap(), PAIR);
    assert_eq!(events(&e), ids);
    e.undo();
    e.undo();
    assert_eq!(e.score(), &original);
}

#[test]
fn explicit_part_metadata_survives_grouping() {
    let mut source = editor(PAIR).score().clone();
    source.music_mut().unwrap().parts[0].name = "I".into();
    let parts = source.music().unwrap().parts.clone();
    let staves = source.music().unwrap().staves().map(|s| s.id).collect();
    let mut e = EditorSession::new(source).unwrap();
    e.apply(Command::GroupStaves {
        staves,
        brace: true,
    })
    .unwrap();
    assert_eq!(music(&e).parts, parts);
}

#[test]
fn deleting_a_staffs_only_voice_leaves_an_editable_default_voice() {
    let mut e = editor(PAIR);
    let original = e.score().clone();
    let voice = music(&e).parts[0].voices[0].id;
    e.apply_checked(Command::DeleteVoice { voice }, |s| write(s).map(drop))
        .unwrap();
    let out = write(e.score()).unwrap();
    let mut reopened = editor(&out);
    assert_eq!(music(&reopened).voices().count(), 2);
    assert_eq!(events(&reopened).len(), 1);
    assert_eq!(music(&reopened).parts[0].staves[0].clef, Clef::Treble);
    let at = Position {
        voice: Some(music(&reopened).parts[0].voices[0].id),
        ..Default::default()
    };
    reopened
        .apply(Command::Insert {
            at,
            input: chord('D', 4),
        })
        .unwrap();
    assert_eq!(write(reopened.score()).unwrap(), PAIR.replace("C4", "D4"));
    e.undo();
    assert_eq!(e.score(), &original);
}
