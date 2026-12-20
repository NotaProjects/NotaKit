use nota_score::*;
use serde::{Deserialize, Serialize};

fn one_measure() -> u16 {
    1
}

/// 输入仅接收音乐内容。ID 由会话统一分配，客户端不传目标以外的编号。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InputKind {
    Chord(Vec<Pitch>),
    Rest,
    Rhythm,
    Blank,
    Skip,
    BarRest,
    BlankBar,
    RepeatBeat,
    RepeatBar,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub kind: InputKind,
    pub duration: Option<Duration>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewStaff {
    pub name: String,
    pub clef: Clef,
    #[serde(default)]
    pub brace: bool,
}

/// before、after、group 三者最多指定一项。无锚点时在声部末尾续录。
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Position {
    pub voice: Option<VoiceId>,
    pub measure: Option<MeasureId>,
    pub before: Option<EventId>,
    pub after: Option<EventId>,
    pub group: Option<GroupId>,
    pub stay: bool,
    /// 固定拍号下按拍位写入，区别于显式插入、复制和粘贴片段。
    pub overwrite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Command {
    Relation {
        intent: crate::Relation,
    },
    EditMeasure {
        measure: MeasureId,
        action: crate::MeasureAction,
        voice: Option<VoiceId>,
        policy: Option<crate::RepeatPolicy>,
    },
    Write {
        intent: crate::WriteIntent,
    },
    Rhythm {
        events: Vec<EventId>,
        duration: Duration,
    },
    Erase {
        events: Vec<EventId>,
        note: Option<NoteId>,
        mode: crate::EraseMode,
    },
    EditTuplet {
        events: Vec<EventId>,
        action: crate::TupletAction,
    },
    Batch {
        commands: Vec<Command>,
    },
    SetView {
        view: View,
    },
    SetHeader {
        title: Option<String>,
        subtitle: Option<String>,
        lyricist: Option<String>,
        composer: Option<String>,
        arranger: Option<String>,
        credit: Option<String>,
    },
    SetPrint {
        print: Print,
    },
    SetSymbols {
        symbols: Vec<String>,
    },
    SpliceSymbols {
        at: usize,
        remove: usize,
        insert: Vec<String>,
    },
    ClearKey {
        measure: MeasureId,
    },
    ClearMeter {
        measure: MeasureId,
    },
    PasteMeasures {
        measures: Vec<Vec<(VoiceId, Vec<Node>)>>,
        marks: Vec<Mark>,
        after: MeasureId,
    },
    PasteEvents {
        nodes: Vec<Node>,
        marks: Vec<Mark>,
        after: EventId,
    },
    CopyRange {
        start: EventId,
        end: EventId,
        #[serde(default)]
        at: Position,
    },
    SplitVoice {
        start: EventId,
        end: EventId,
        name: String,
        staff: Option<NewStaff>,
    },
    MoveToVoice {
        start: EventId,
        end: EventId,
        voice: VoiceId,
    },
    MakeGrace {
        start: EventId,
        end: EventId,
        after: bool,
    },
    GroupStaves {
        staves: Vec<StaffId>,
        brace: bool,
    },
    SetKey {
        measure: Option<MeasureId>,
        key: String,
        #[serde(default)]
        cancel: bool,
    },
    SetMeter {
        measure: Option<MeasureId>,
        meter: Meter,
    },
    SetClef {
        staff: StaffId,
        clef: Clef,
    },
    SetBarNumber {
        measure: MeasureId,
        number: Option<String>,
    },
    SetTupletBracket {
        group: GroupId,
        bracket: Option<bool>,
    },
    SetPartInstrument {
        part: PartId,
        instrument: Option<String>,
    },
    SetVoiceInstrument {
        voice: VoiceId,
        instrument: Option<String>,
    },
    RenamePart {
        part: PartId,
        name: String,
    },
    RenameStaff {
        staff: StaffId,
        name: String,
    },
    RenameVoice {
        voice: VoiceId,
        name: String,
    },
    SetPickup {
        measure: MeasureId,
        pickup: bool,
    },
    SetBoundary {
        boundary: BoundaryId,
        line: Option<Barline>,
        flow: Option<Flow>,
    },

    Insert {
        #[serde(default)]
        at: Position,
        input: Input,
    },
    Replace {
        event: EventId,
        input: Input,
    },
    SetPitch {
        note: NoteId,
        pitch: Pitch,
    },
    SetAccidental {
        note: NoteId,
        accidental: Accidental,
    },
    SetNotehead {
        note: NoteId,
        head: Notehead,
    },
    AddNote {
        event: EventId,
        pitch: Pitch,
    },
    DeleteNote {
        note: NoteId,
    },
    SetDuration {
        event: EventId,
        duration: Duration,
    },
    SetHidden {
        event: EventId,
        hidden: bool,
    },
    SetStaff {
        event: EventId,
        staff: Option<StaffId>,
    },
    DeleteEvent {
        event: EventId,
    },
    DeleteEvents {
        events: Vec<EventId>,
    },
    ReplaceWithRests {
        events: Vec<EventId>,
    },
    Grace {
        event: EventId,
        after: bool,
        input: Input,
    },

    Tuplet {
        start: EventId,
        end: EventId,
        actual: u16,
        normal: u16,
        unit: u16,
        bracket: Option<bool>,
    },
    AbsorbNext {
        group: GroupId,
    },
    Tremolo {
        start: EventId,
        end: EventId,
        strokes: u8,
    },
    Ungroup {
        group: GroupId,
    },
    DeleteGroup {
        group: GroupId,
    },
    AddMark {
        kind: MarkKind,
    },
    SetMark {
        mark: MarkId,
        kind: MarkKind,
    },
    DeleteMark {
        mark: MarkId,
        #[serde(default)]
        cascade: bool,
    },

    ContinueMeasure {
        voice: VoiceId,
    },
    InsertMeasure {
        before: Option<MeasureId>,
        voice: Option<VoiceId>,
        #[serde(default)]
        keep_relative: bool,
    },
    /// 在指定小节或选音之后插入作答空。没有选音则追加到末尾。
    InsertBlankMeasures {
        after: Option<MeasureId>,
        #[serde(default = "one_measure")]
        count: u16,
    },
    ClearMeasure {
        measure: MeasureId,
    },
    DeleteMeasure {
        measure: MeasureId,
        #[serde(default)]
        keep_relative: bool,
        #[serde(default)]
        cascade: bool,
    },
    SetAbsent {
        measure: MeasureId,
        voice: VoiceId,
        absent: bool,
    },
    FillBar {
        voice: Option<VoiceId>,
        measure: Option<MeasureId>,
        kind: InputKind,
    },
    FillBars {
        voice: Option<VoiceId>,
        start: Option<MeasureId>,
        count: u16,
        kind: BarGroupKind,
    },
    GroupBars {
        voice: VoiceId,
        start: MeasureId,
        end: MeasureId,
        kind: BarGroupKind,
    },
    ExpandRepeat {
        group: GroupId,
    },
    ExpandBar {
        voice: VoiceId,
        measure: MeasureId,
    },
    AddPart {
        name: String,
        staff: String,
        voice: String,
        clef: Clef,
    },
    AddStaff {
        part: PartId,
        name: String,
        voice: String,
        clef: Clef,
    },
    AddVoice {
        staff: StaffId,
        name: String,
    },
    DeleteVoice {
        voice: VoiceId,
    },
    DeleteStaff {
        staff: StaffId,
    },
    DeletePart {
        part: PartId,
    },
}
