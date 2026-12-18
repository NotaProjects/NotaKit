//! Keep the editor snapshot compact. A timing event's measure and voice already
//! come from its parent in the score. Only exact fractions cross the boundary.
use nota_score::{EventId, EventTime, Fraction, Timing};
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Stamp {
    start: Option<Fraction>,
    length: Option<Fraction>,
}

struct Stamps<'a>(&'a BTreeMap<EventId, EventTime>);
impl Serialize for Stamps<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(id, stamp)| {
            (
                id,
                Stamp {
                    start: stamp.start,
                    length: stamp.length,
                },
            )
        }))
    }
}

pub(super) fn timing<S: Serializer>(timing: &Timing, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    let mut view = serializer.serialize_struct("Timing", 5)?;
    view.serialize_field("events", &Stamps(&timing.events))?;
    view.serialize_field("tuplets", &timing.tuplets)?;
    view.serialize_field("capacities", &timing.capacities)?;
    view.serialize_field("totals", &timing.totals)?;
    view.serialize_field("issues", &timing.issues)?;
    view.end()
}
