use crate::events::groups::Group;
use crate::locate::{event_mut, measure_index};
use crate::session::Transaction;
use crate::{Command, Selection};
use nota_score::*;

impl Transaction {
    pub(crate) fn run_edit(&mut self, command: Command, previous: &NotaScore) -> Result<()> {
        // 单独改音不会移动事件。只有延音线依赖端点音高，涉及它或批量修改时仍走完整引用修复。
        if let Command::SetPitch { note, .. } = command {
            let tied = previous.music()?.marks.iter().any(
                |m| matches!(m.kind, MarkKind::Tie { from, to } if from == note || to == note),
            );
            if !tied {
                return self.execute(command);
            }
        }
        self.run(command, previous)
    }

    pub(crate) fn run(&mut self, command: Command, previous: &NotaScore) -> Result<()> {
        let command = match command {
            Command::Relation { intent } => Command::Batch {
                commands: intent.commands(self.state.score.music()?)?,
            },
            Command::EditMeasure {
                measure,
                action,
                voice,
                policy,
            } => Command::Batch {
                commands: crate::measure_commands(
                    self.state.score.music()?,
                    measure,
                    action,
                    voice,
                    policy,
                )?,
            },
            Command::Write { intent } => {
                return self.run(intent.plan(previous.music()?)?, previous)
            }
            Command::Rhythm { events, duration } => {
                let commands = events
                    .into_iter()
                    .rev()
                    .map(|event| Command::SetDuration { event, duration })
                    .collect();
                return self.run(Command::Batch { commands }, previous);
            }
            Command::Erase { events, note, mode } => {
                return self.erase(events, note, mode, previous)
            }
            Command::EditTuplet { events, action } => {
                return self.edit_tuplet(events, action, previous)
            }
            other => other,
        };
        if let Command::Batch { commands } = command {
            // 同一次移调中的两端都改完后再判断延音线是否仍然成立。
            // 批改时值时，后一步可能覆盖前一步新建的延音线，须逐步修复引用。
            if matches!(commands.as_slice(), [Command::SetDuration { .. }])
                || commands.iter().all(|c| {
                    matches!(
                        c,
                        Command::SetPitch { .. }
                            | Command::SetAccidental { .. }
                            | Command::SetNotehead { .. }
                    )
                })
            {
                for c in commands {
                    self.execute(c)?;
                }
                self.relink(previous)?;
                return Ok(());
            }
            for c in commands {
                if matches!(c, Command::Batch { .. }) {
                    return Err("批量操作不支持嵌套".into());
                }
                let old = self.state.score.clone();
                self.run(c, &old)?;
                self.state.score.validate()?;
            }
            return Ok(());
        }
        self.execute(command)?;
        self.relink(previous)?;
        Ok(())
    }

    fn execute(&mut self, command: Command) -> Result<()> {
        use Command::*;
        match command {
            SetView { view } => {
                self.state.score.view = view;
                return Ok(());
            }
            SetSymbols { symbols } => return self.set_symbols(symbols),
            SpliceSymbols { at, remove, insert } => return self.splice_symbols(at, remove, insert),
            SetHeader {
                title,
                subtitle,
                lyricist,
                composer,
                arranger,
                credit,
            } => {
                self.state.score.title = title;
                self.state.score.subtitle = subtitle;
                self.state.score.lyricist = lyricist;
                self.state.score.composer = composer;
                self.state.score.arranger = arranger;
                self.state.score.credit = credit;
                return Ok(());
            }
            SetPrint { print } => {
                self.state.score.print = print;
                return Ok(());
            }
            DeleteMark { mark, cascade } => return self.delete_mark(mark, cascade),
            _ => {}
        }
        let music = self.state.score.music_mut()?;
        match command {
            ClearKey { measure } => {
                let i = measure_index(music, measure)?;
                music.measures[i].key = None;
                music.measures[i].cancel = false;
            }
            ClearMeter { measure } => self.change_meter(Some(measure), None)?,
            PasteMeasures {
                measures,
                marks,
                after,
            } => self.paste_measures(measures, marks, after)?,
            PasteEvents {
                nodes,
                marks,
                after,
            } => self.paste_events(nodes, marks, after)?,
            CopyRange { start, end, at } => self.copy_range(start, end, at)?,
            SplitVoice {
                start,
                end,
                name,
                staff,
            } => self.split_voice(start, end, name, staff)?,
            MoveToVoice { start, end, voice } => self.move_to_voice(start, end, voice)?,
            MakeGrace { start, end, after } => self.make_grace(start, end, after)?,
            GroupStaves { staves, brace } => self.group_staves(staves, brace)?,
            Relation { .. }
            | EditMeasure { .. }
            | Write { .. }
            | Rhythm { .. }
            | Erase { .. }
            | EditTuplet { .. }
            | Batch { .. }
            | SetSymbols { .. }
            | SpliceSymbols { .. }
            | SetView { .. }
            | SetHeader { .. }
            | SetPrint { .. }
            | DeleteMark { .. } => unreachable!(),
            SetKey {
                key,
                cancel,
                measure,
            } => {
                let i = measure
                    .map(|id| measure_index(music, id))
                    .transpose()?
                    .unwrap_or(0);
                if i == 0 {
                    if cancel {
                        return Err("初始调号不能指定取消前调".into());
                    }
                    music.key = key;
                } else {
                    music.measures[i].key = Some(key);
                    music.measures[i].cancel = cancel;
                }
            }
            SetMeter { meter, measure } => self.change_meter(measure, Some(meter))?,
            SetClef { staff, clef } => {
                music
                    .parts
                    .iter_mut()
                    .flat_map(|p| &mut p.staves)
                    .find(|s| s.id == staff)
                    .ok_or("找不到谱表")?
                    .clef = clef;
            }
            SetBarNumber { measure, number } => {
                let i = measure_index(music, measure)?;
                music.measures[i].number = number;
            }
            SetTupletBracket { group, bracket } => {
                let slot = crate::locate::Slot::find(music, crate::locate::Target::Group(group))?;
                let Node::Tuplet(t) = &mut slot.sequence(music)[slot.index] else {
                    return Err("请选择连音组".into());
                };
                t.bracket = bracket;
            }
            SetPartInstrument { part, instrument } => {
                music
                    .parts
                    .iter_mut()
                    .find(|p| p.id == part)
                    .ok_or("找不到分部")?
                    .instrument = instrument
            }
            SetVoiceInstrument { voice, instrument } => {
                music
                    .parts
                    .iter_mut()
                    .flat_map(|p| &mut p.voices)
                    .find(|v| v.id == voice)
                    .ok_or("找不到声部")?
                    .instrument = instrument
            }
            RenamePart { part, name } => {
                music
                    .parts
                    .iter_mut()
                    .find(|p| p.id == part)
                    .ok_or("找不到分部")?
                    .name = name
            }
            RenameStaff { staff, name } => {
                music
                    .parts
                    .iter_mut()
                    .flat_map(|p| &mut p.staves)
                    .find(|s| s.id == staff)
                    .ok_or("找不到谱表")?
                    .name = name
            }
            RenameVoice { voice, name } => {
                let staff = music
                    .voices()
                    .find(|v| v.id == voice)
                    .ok_or("找不到声部")?
                    .staff;
                if !name.is_empty()
                    && music
                        .voices()
                        .any(|v| v.id != voice && v.staff == staff && v.name == name)
                {
                    return Err("同一谱表已有同名声部".into());
                }
                music
                    .parts
                    .iter_mut()
                    .flat_map(|p| &mut p.voices)
                    .find(|v| v.id == voice)
                    .unwrap()
                    .name = name;
            }
            SetPickup { measure, pickup } => {
                let i = measure_index(music, measure)?;
                music.measures[i].pickup = pickup;
            }
            SetBoundary {
                boundary,
                line,
                flow,
            } => {
                let b = music
                    .boundaries
                    .iter_mut()
                    .find(|b| b.id == boundary)
                    .ok_or("找不到小节线")?;
                if let Some(l) = line {
                    b.line = l;
                }
                if let Some(f) = flow {
                    b.flow = f;
                }
                self.state.selection.boundary = Some(boundary);
            }
            Insert { at, input } => self.insert(at, input)?,
            Replace { event, input } => self.replace(event, input)?,
            SetDuration { event, duration } => self.retime(event, duration)?,
            SetPitch { note, pitch } => self.note_mut(note)?.pitch = pitch,
            SetAccidental { note, accidental } => self.note_mut(note)?.accidental = accidental,
            SetNotehead { note, head } => self.note_mut(note)?.head = head,
            AddNote { event, pitch } => {
                let e = event_mut(music, event)?;
                let EventKind::Chord(notes) = &mut e.kind else {
                    return Err("请先选择有音高的音组".into());
                };
                let n = crate::events::notes::note(&mut self.ids, pitch);
                self.state.selection = Selection {
                    events: vec![event],
                    note: Some(n.id),
                    ..Default::default()
                };
                notes.push(n);
            }
            SetHidden { event, hidden } => event_mut(music, event)?.hidden = hidden,
            SetStaff { event, staff } => {
                let voice = music.index()?.event(event)?.voice;
                let default = music
                    .voices()
                    .find(|v| v.id == voice)
                    .ok_or("找不到声部")?
                    .staff;
                event_mut(music, event)?.staff = staff.filter(|s| *s != default);
            }
            DeleteNote { note } => self.delete_note(note)?,
            DeleteEvent { event } => self.delete_events(vec![event])?,
            DeleteEvents { events } => self.delete_events(events)?,
            ReplaceWithRests { events } => self.replace_with_rests(events)?,
            Grace {
                event,
                after,
                input,
            } => self.grace(event, after, input)?,
            Tuplet {
                start,
                end,
                actual,
                normal,
                unit,
                bracket,
            } => self.make_group(
                start,
                end,
                Group::Tuplet {
                    actual,
                    normal,
                    unit,
                    bracket,
                },
            )?,
            Tremolo {
                start,
                end,
                strokes,
            } => self.make_group(start, end, Group::Tremolo { strokes })?,
            Ungroup { group } => self.ungroup(group, false)?,
            DeleteGroup { group } => self.ungroup(group, true)?,
            AbsorbNext { group } => self.absorb_next(group)?,
            AddMark { kind } => {
                let id = self.ids.alloc();
                music.marks.push(Mark { id, kind });
                self.state.selection.mark = Some(id);
            }
            SetMark { mark, kind } => {
                music
                    .marks
                    .iter_mut()
                    .find(|m| m.id == mark)
                    .ok_or("找不到记号")?
                    .kind = kind
            }
            ContinueMeasure { voice } => self.continue_measure(voice)?,
            InsertMeasure {
                before,
                voice,
                keep_relative,
            } => self.insert_measure(before, voice, false, keep_relative)?,
            InsertBlankMeasures { after, count } => self.insert_blank_measures(after, count)?,
            ClearMeasure { measure } => self.clear_measure(measure)?,
            DeleteMeasure {
                measure,
                keep_relative,
                cascade,
            } => self.delete_measure(measure, keep_relative, cascade)?,
            SetAbsent {
                measure,
                voice,
                absent,
            } => self.set_absent(measure, voice, absent)?,
            FillBar {
                voice,
                measure,
                kind,
            } => self.fill_bar(voice, measure, kind)?,
            FillBars {
                voice,
                start,
                count,
                kind,
            } => self.fill_bars(voice, start, count, kind)?,
            GroupBars {
                voice,
                start,
                end,
                kind,
            } => self.group_bars(voice, start, end, kind)?,
            ExpandRepeat { group } => self.expand_repeat(group)?,
            ExpandBar { voice, measure } => self.expand_bar(voice, measure)?,
            AddPart {
                name,
                staff,
                voice,
                clef,
            } => {
                let id = self.ids.alloc();
                music.parts.push(Part {
                    instrument: None,
                    id,
                    name,
                    staves: vec![],
                    voices: vec![],
                });
                self.add_staff(id, staff, voice, clef)?;
            }
            AddStaff {
                part,
                name,
                voice,
                clef,
            } => self.add_staff(part, name, voice, clef)?,
            AddVoice { staff, name } => self.add_voice(staff, name)?,
            DeletePart { part } => {
                let staves = music
                    .parts
                    .iter()
                    .find(|p| p.id == part)
                    .ok_or("找不到分部")?
                    .staves
                    .iter()
                    .map(|s| s.id)
                    .collect();
                self.delete_staves(staves)?;
            }
            DeleteStaff { staff } => self.delete_staves([staff].into())?,
            DeleteVoice { voice } => {
                if !music.voices().any(|v| v.id == voice) {
                    return Err("找不到声部".into());
                }
                self.drop_voices([voice].into())?;
            }
        }
        Ok(())
    }
}
