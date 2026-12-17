use nota_score::{performance::*, play_order, timing};
use nota_script::parse;

fn play(s: &str) -> Timeline {
    let score = parse(s).unwrap();
    let tl = build(&score).unwrap();
    assert_eq!(
        tl.bars.iter().map(|b| b.bar).collect::<Vec<_>>(),
        play_order(&score).unwrap()
    );
    tl
}
fn pitches(t: &Timeline) -> Vec<u8> {
    t.notes.iter().map(|n| n.pitch).collect()
}

#[test]
fn shared_beats_ties_and_tempo_map() {
    let t = play(
        "[nota time=4/4] !voice(a){!tempo(60) <C4~ E4> <C4 F4> !tempo(120) A4/2} !voice(b){G3/1}",
    );
    assert_eq!(t.anchors[0].events.len(), 2);
    assert_eq!(t.notes.iter().filter(|n| n.start == 0.).count(), 3);
    assert_eq!(pitches(&t), [60, 64, 55, 65, 69]);
    assert_eq!(t.notes[0].end, 2.);
    assert_eq!(t.notes[2].end, 3.);
    assert_eq!(t.duration, 3.);
    let t = play("<C4~(2) C4> <C4 C4>");
    assert_eq!(t.notes.len(), 3);
    assert_eq!(t.notes[0].end_beat, 2.);
    assert_eq!(t.notes[1].end_beat, 1.);
}

#[test]
fn timing_is_authoritative() {
    let s = "C4/8.. !triplet{D4/8 E4/8 F4/8} R/2. _/8 X";
    let score = parse(s).unwrap();
    let exact = timing(&score).unwrap();
    let t = play(s);
    for n in &t.notes {
        let e = exact.events[&n.event];
        assert_eq!(n.beat, e.start.unwrap().as_f64() * 4.);
        assert!((n.end_beat - n.beat - e.length.unwrap().as_f64() * 4.).abs() < 1e-8);
    }
    assert_eq!(pitches(&t), [60, 62, 64, 65, 76]);
    assert!(t.notes.last().unwrap().percussion);
    assert!(play("[nota time=2/4] !empty | !barRest | _/2")
        .notes
        .is_empty());
}
#[test]
fn navigation_cuts_a_sustained_note() {
    let t = play("[nota time=2/4] !tempo(60) C4/2 | !segno !at(1/4){!toCoda} G4/2 | A4/2 !dsAlCoda | !coda B4/2");
    assert_eq!(pitches(&t), [60, 67, 69, 67, 71]);
    assert_eq!(t.bars[3].occurrence, 2);
    assert_eq!(t.notes[3].end, 7.);
    assert_eq!(t.duration, 9.);
    let t = play("|: C4 | [1 D4] :| [2 E4]");
    assert_eq!(pitches(&t), [60, 62, 60, 64]);
}
#[test]
fn repeat_source_and_pickup() {
    let t = play("[nota time=6/8] !tempo(60,unit=4.) C4/4. !repeatBeat | G4/2. | !repeatBars(2)");
    assert_eq!(pitches(&t), [60, 60, 67, 60, 60, 67]);
    assert_eq!(t.duration, 8.);
    assert_eq!(t.clicks.len(), 8);
    assert_ne!(t.notes[0].event, t.notes[3].event);
    let t = play("[nota time=4/4] !pickup G4 | C5/1 | C5/2.");
    assert_eq!(t.beats, 8.);
    assert!(!t.clicks[0].down && t.clicks[1].down);
}
#[test]
fn expressive_playback_keeps_the_bar_length() {
    let t = play(
        "!p !cresc{!8va{C4 D4 E4}} !accent !staccato F4 | !grace{D4/16} C4 !afterGrace{G4/16}",
    );
    assert_eq!(pitches(&t), [72, 74, 76, 65, 62, 60, 67]);
    assert!(t.notes[0].velocity < t.notes[2].velocity);
    assert_eq!(t.notes[3].end_beat, 3.5);
    assert_eq!(t.beats, 5.);
    assert_eq!(t.notes[6].end_beat, 5.);
}

#[test]
fn skipped_endings_and_fixed_fine() {
    let t = play("|: !tempo(60) C4 | [1 !tempo(120) D4] :| [2 E4] | F4");
    assert_eq!(pitches(&t), [60, 62, 60, 64, 65]);
    assert_eq!(t.duration, 4.5);
    let t = play("[nota time=2/4] !at(1/4){!fine} C4 D4 | E4/2 !dcAlFine");
    assert_eq!(pitches(&t), [60, 62, 64, 60]);
    assert_eq!(t.beats, 5.);
}

#[test]
fn grace_keeps_tie_and_meter_changes_align_voices() {
    let t = play("C4 ~ !grace{D4/16} C4");
    assert_eq!(pitches(&t), [60, 62]);
    assert_eq!(t.notes[0].end_beat, 2.);
    let t = play("[nota time=2/4] !voice(a){!tempo(60) C4/2 | !toTime(6/8) !toKey(G) F#4/2.} !voice(b){G3/2 | !skip/4. A3/4.}");
    assert_eq!(t.bars[1].meter, Some([6, 8]));
    assert_eq!(t.bars[1].fifths, 1);
    assert_eq!(t.clicks.len(), 4);
    assert!(t.clicks[2].down);
    assert_eq!(t.clicks[3].time, t.notes[3].start);
    assert_eq!(t.notes[3].start, 3.5);
    assert!(play("!fermata C4 !trill D4").warnings.len() >= 2);
}

#[test]
fn percussion_change_applies_to_the_staff_and_preview() {
    let s = "[nota time=3/4] !staff(s,treble){!voice(a){C4 !toClef(percussion) C4 !toClef(bass) C4} !voice(b){D4 D4 D4}}";
    let score = parse(s).unwrap();
    let t = play(s);
    assert_eq!(pitches(&t), [60, 62, 76, 76, 60, 62]);
    for n in &t.notes {
        let tone = &audition(&score, n.event, None).unwrap()[0];
        assert_eq!((tone.percussion, tone.pitch), (n.percussion, n.pitch));
    }
}

#[test]
fn simultaneous_marks_keep_playback_priority_after_export() {
    for source in [
        "!at(0){!tempo(60)} !tempo(90) C4 D4",
        "!at(0,global){!p} !at(before,global){!mf} C4 D4",
        "!at(0){!toClef(treble)} !toClef(percussion) C4 D4",
        "!voice(a){!tempo(60) C4 D4} !voice(b){!tempo(90) E4 F4}",
    ] {
        let mut score = parse(source).unwrap();
        score.music_mut().unwrap().marks.reverse();
        let original = build(&score).unwrap();
        let text = nota_script::write(&score).unwrap();
        let reopened = play(&text);
        let sounds = |t: &Timeline| {
            t.notes
                .iter()
                .map(|n| (n.pitch, n.start, n.end, n.velocity, n.percussion))
                .collect::<Vec<_>>()
        };
        assert_eq!(sounds(&original), sounds(&reopened), "{text}");
        assert_eq!(nota_script::write(&parse(&text).unwrap()).unwrap(), text);
    }
}
