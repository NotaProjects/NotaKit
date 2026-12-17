use serde::{Deserialize, Serialize};

pub trait Identity: From<u32> + Into<u32> + Copy {}
macro_rules! identities {
    ($($name:ident),+) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u32);
        impl From<u32> for $name { fn from(v:u32)->Self { Self(v) } }
        impl From<$name> for u32 { fn from(v:$name)->u32 { v.0 } }
        impl Identity for $name {}
    )+}
}
identities!(PartId, StaffId, VoiceId, MeasureId, BoundaryId, EventId, NoteId, GroupId, MarkId);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ids(pub u32);
impl Ids {
    pub fn alloc<T: Identity>(&mut self) -> T {
        self.0 = self.0.checked_add(1).expect("object limit exceeded");
        self.0.into()
    }
}
