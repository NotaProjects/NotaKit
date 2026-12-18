mod fill;
mod rebar;
pub(crate) mod rests;
mod rhythm;

pub(crate) use rhythm::fit_duration;

use nota_score::*;

// 改时值和重分小节都可能需要把一个音拆成多段，逐音连接和弦。
fn continuation(e: &Event, ids: &mut Ids, ties: &mut Vec<Mark>) -> Event {
    let mut next = Event::new(ids.alloc(), e.kind.clone(), None);
    next.staff = e.staff;
    next.hidden = e.hidden;
    if let EventKind::Chord(notes) = &mut next.kind {
        for note in notes {
            let from = note.id;
            note.id = ids.alloc();
            note.accidental = Accidental::Auto;
            ties.push(Mark {
                id: ids.alloc(),
                kind: MarkKind::Tie { from, to: note.id },
            });
        }
    }
    next
}
