use nota_score::*;
use nota_script::parse;
use MusicPosition::*;

#[test]
fn registers_spelling_and_keyboard_agree() {
    for (key, n, step, alter) in [("G", 7, 'F', 1), ("Bb", 1, 'B', -1), ("Em", 6, 'E', 0)] {
        let p = degree_pitch(key, n, 0).unwrap();
        assert_eq!((p.step, p.alter), (step, alter));
        assert_eq!(
            pitch_keyboard(key, 38, true, 0).unwrap().pitches[n as usize - 1],
            p
        );
        assert_eq!(
            staff_pitch(p.staff_step().unwrap(), fifths(key).unwrap()).unwrap(),
            p
        );
        assert_eq!(
            input_pitch(
                key,
                38,
                Some(p.staff_step().unwrap()),
                InputName::Step(step),
                Register::Nearby
            )
            .unwrap(),
            p
        );
        assert_eq!(
            input_pitch(
                key,
                38,
                Some(p.staff_step().unwrap()),
                InputName::Degree(n),
                Register::Above
            )
            .unwrap(),
            Pitch {
                octave: p.octave + 1,
                ..p
            }
        );
    }
    let b = Pitch {
        step: 'B',
        octave: 3,
        alter: 0,
    };
    let c = Pitch {
        step: 'C',
        octave: 4,
        alter: 0,
    };
    assert_eq!(b.semitone(1).unwrap(), c);
    assert_eq!(c.semitone(-1).unwrap(), b);
    for (p, d) in [(b, 1), (c, -1)] {
        assert_eq!(
            Pitch { alter: 2 * d, ..p }
                .semitone(-d)
                .unwrap()
                .semitone(-d)
                .unwrap(),
            p
        );
        assert_eq!(
            Pitch { alter: 2 * d, ..p }.semitone(d).unwrap(),
            Pitch {
                alter: 2 * d,
                ..p.semitone(d).unwrap()
            }
        );
    }
}

#[test]
fn changes_on_long_notes_and_empty_bars_are_staff_local() {
    let mut score=parse("[nota key=G,time=4/4] !group(brace){!staff(upper,treble){!at(1/2){!toClef(alto)} C5/1 | !toKey(Bb) !toTime(3/4) !at(1/4){!toClef(tenor)} G4/2.} !staff(lower,bass){D2/2 !onStaff(upper){F4/2} | E2/2.}}").unwrap();
    score.music_mut().unwrap().measures[1].voices.clear();
    let time = timing(&score).unwrap();
    let m = score.music().unwrap();
    let idx = ContextIndex::new(m, &time).unwrap();
    let events = m.index().unwrap().sequence;
    let first = idx.at(Before(events[0])).unwrap();
    assert_eq!(first.clef, Clef::Treble);
    assert_eq!(idx.at(After(events[0])).unwrap().clef, Clef::Alto);
    let cross = idx.at(Before(events[2])).unwrap();
    assert_eq!(
        (cross.owner, cross.staff, cross.clef),
        (m.staves().nth(1).unwrap().id, first.staff, Clef::Alto)
    );
    assert_eq!(cross.reference, Some(15));
    let measure = m.measures[1].id;
    assert_eq!(first.signatures.next_key, Some(measure));
    for (n, clef) in [(0, Clef::Alto), (1, Clef::Tenor), (2, Clef::Tenor)] {
        let ctx = idx
            .at(Fixed {
                measure,
                voice: first.voice,
                beat: Fraction::new(n, 4).unwrap(),
            })
            .unwrap();
        assert_eq!((ctx.key, ctx.clef, ctx.reference), ("Bb", clef, Some(35)));
        assert_eq!(ctx.signatures.meter, Some(measure));
        assert_eq!(
            ctx.pitch(InputName::Step('B'), Register::Nearby)
                .unwrap()
                .alter,
            -1
        );
    }
}
