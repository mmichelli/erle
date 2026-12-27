//! The document: blocks, who put the words in each, and every change as one line that can be
//! taken back.
//!
//! The spine is the truth. The Markdown note in the folder is rendered from it and stays plain,
//! so it opens in anything. Nothing changes a document except an `Op` through `apply`, and
//! `apply` is where the rules are: a machine may not write over what was done by hand, a repair
//! may not bring a word, and undo takes back Erle's own changes one at a time, the last first, and nothing older than a
//! hand edit.

use crate::yours;

pub type BlockId = u32;

/// Who put the words there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Spoken, as heard.
    Said,
    /// Spoken, then tidied: capitals, punctuation, a repeated word taken out. No word added.
    Repaired,
    /// An editor's suggestion that the writer accepted.
    Edited,
    /// Typed or changed by hand, in Erle or in the note itself.
    Hand,
}

impl Kind {
    /// What is known about the same words in two places. By hand is also what is said of words
    /// nobody knows about, so anything else is better known; and the editor's words are not
    /// called the writer's by either.
    fn surer(self, other: Kind) -> Kind {
        let known = |kind| [Kind::Hand, Kind::Said, Kind::Repaired, Kind::Edited].iter().position(|k| *k == kind);
        if known(other) > known(self) { other } else { self }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Said => "said",
            Kind::Repaired => "repaired",
            Kind::Edited => "edited",
            Kind::Hand => "by hand",
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        [Kind::Said, Kind::Repaired, Kind::Edited, Kind::Hand].into_iter().find(|k| k.name() == name)
    }
}

impl Refused {
    /// Why not, in words a screen can show.
    pub fn why(self) -> &'static str {
        match self {
            Refused::NoSuchBlock => "that's no longer there",
            Refused::Empty => "there's nothing to add",
            Refused::NotYourWords => "that would add a word you didn't say",
            Refused::ByHand => "you changed that by hand",
            Refused::NothingToUndo => "there's nothing to undo",
            Refused::NothingToRedo => "there's nothing to redo",
            Refused::Properties => "you can only change properties in the note itself",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub id: BlockId,
    pub kind: Kind,
    /// 0 is a paragraph; 1 to 3 are headings.
    pub level: u8,
    /// A heading's title, or everything else exactly as it stands in the note, line breaks and
    /// all: a paragraph, a list, a table, a block of code, the note's properties.
    pub text: String,
    /// What follows it in the note before the next block: the end of its last line and any
    /// blank lines. Kept so that what is not touched is written back byte for byte.
    pub gap: String,
}

impl Block {
    /// Whether this is running text, which an editor may read: not a heading, the note's
    /// properties, code, a table or a quote.
    pub fn prose(&self) -> bool {
        let t = self.text.trim_start();
        self.level == 0 && !["---", "```", "~~~", "|", ">", "<"].iter().any(|mark| t.starts_with(mark))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A new block after `after`, or first.
    Add { after: Option<BlockId>, level: u8, text: String, kind: Kind },
    /// Other words in one block.
    Rework { id: BlockId, text: String, kind: Kind },
    /// One block to after `after`, or first.
    Move { id: BlockId, after: Option<BlockId> },
    /// A paragraph to a heading, a heading to a paragraph or another level.
    Promote { id: BlockId, level: u8 },
    Cut { id: BlockId },
    /// The note was changed outside Erle. What differs is now by hand.
    Absorb { markdown: String },
    /// The writer took an answer of the editor's that is about more than one part, or that is
    /// where a part stands. The note reads so, and what is new in it is the editor's.
    Answer { markdown: String },
    Undo,
    /// What was last taken back stands again. Only while nothing else has changed since.
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The block named is not there.
    NoSuchBlock,
    /// Nothing to say, or a level that is not one.
    Empty,
    /// A repair brought a word that was not said.
    NotYourWords,
    /// A machine may not write over what was done by hand.
    ByHand,
    /// There is nothing of Erle's to take back.
    NothingToUndo,
    /// Nothing was taken back, or something has changed since.
    NothingToRedo,
    /// The note's properties stay first and are not changed from here.
    Properties,
}

/// The blocks as they were beside how they are now: only those that differ, with how many are
/// the same before and after them. A long document is not kept whole for each change to it.
#[derive(Debug, Clone, PartialEq)]
struct Stood {
    from: usize,
    after: usize,
    blocks: Vec<Block>,
}

impl Stood {
    fn of(was: &[Block], now: &[Block]) -> Stood {
        let from = was.iter().zip(now).take_while(|(a, b)| a == b).count();
        let after = was[from..].iter().rev().zip(now[from..].iter().rev()).take_while(|(a, b)| a == b).count();
        Stood { from, after, blocks: was[from..was.len() - after].to_vec() }
    }

    /// The blocks as they were, from those that stand `now`.
    fn whole(&self, now: &[Block]) -> Option<Vec<Block>> {
        let end = now.len().checked_sub(self.after).filter(|end| *end >= self.from)?;
        Some([&now[..self.from], &self.blocks, &now[end..]].concat())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// What is written in the journal: what changed and by whom, never the words.
    line: String,
    /// The blocks as they were. `None` is a hand edit: undo does not go past it.
    before: Option<Stood>,
    /// For a change taken back: the blocks as it had made them, until something else changes.
    again: Option<Stood>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spine {
    /// Blank lines before the first block.
    lead: String,
    blocks: Vec<Block>,
    next: BlockId,
    journal: Vec<Entry>,
}

/// How the journal begins a line about a change taken back, and one put back.
const TOOK: &str = "took back: ";
const PUT: &str = "put back: ";

fn count(text: &str) -> usize {
    text.split_whitespace().count()
}

impl Spine {
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The journal, oldest first: one line for each change.
    pub fn journal(&self) -> Vec<&str> {
        self.journal.iter().map(|e| e.line.as_str()).collect()
    }

    /// The last change still standing, by its place in the journal.
    fn standing(&self) -> Option<usize> {
        self.journal.iter().rposition(|e| e.before.is_some() || !(e.line.starts_with(TOOK) || e.line.starts_with(PUT)))
    }

    fn at(&self, id: BlockId) -> Result<usize, Refused> {
        self.blocks.iter().position(|b| b.id == id).ok_or(Refused::NoSuchBlock)
    }

    /// Where a block lands when it goes after `after`.
    /// First is after the note's properties, which only count as properties at the very top.
    fn slot(&self, after: Option<BlockId>) -> Result<usize, Refused> {
        after.map_or(Ok(usize::from(self.properties().is_some())), |id| self.at(id).map(|at| at + 1))
    }

    /// The note's properties, if it has them: a first block that opens with a line of `---`.
    pub fn properties(&self) -> Option<BlockId> {
        let first = self.blocks.first()?;
        let mut lines = first.text.lines();
        (self.lead.is_empty() && first.level == 0 && lines.next() == Some("---") && lines.next().is_some()).then_some(first.id)
    }

    /// The place of a block that may be changed from here.
    fn open(&self, id: BlockId) -> Result<usize, Refused> {
        if self.properties() == Some(id) { Err(Refused::Properties) } else { self.at(id) }
    }

    /// The note. Every block as it stands, with what stood between them.
    pub fn markdown(&self) -> String {
        let mut out = self.lead.clone();
        for block in &self.blocks {
            if block.level > 0 {
                out.push_str(&"#".repeat(block.level as usize));
                out.push(' ');
            }
            out.push_str(&block.text);
            out.push_str(&block.gap);
        }
        out
    }

    /// Take the block at `at` out. What followed the last block still follows the last block.
    fn lift(&mut self, at: usize) -> Block {
        let block = self.blocks.remove(at);
        if at == self.blocks.len() {
            if let Some(last) = self.blocks.last_mut() {
                last.gap = block.gap.clone();
            }
        } else if at > 0 {
            // The two that are now neighbours must not run together into one.
            let before = &mut self.blocks[at - 1];
            if before.level == 0 && before.gap.matches('\n').count() < 2 {
                before.gap = "\n\n".into();
            }
        }
        block
    }

    /// Put a block in at `slot`, with a blank line on each side where one is needed to keep it
    /// a block of its own. Nothing further away is touched.
    fn set(&mut self, slot: usize, mut block: Block) {
        let blank = |gap: &str| gap.matches('\n').count() >= 2;
        if slot > 0 {
            let before = &mut self.blocks[slot - 1];
            // A heading may sit right on top of what it heads. Anything else needs the blank line.
            if !blank(&before.gap) && !(before.level > 0 && before.gap.contains('\n') && block.level == 0) {
                before.gap = "\n\n".into();
            }
        }
        block.gap = if slot < self.blocks.len() { "\n\n".into() } else { "\n".into() };
        self.blocks.insert(slot, block);
    }

    /// How many words stand in the document for each kind: whose words it is.
    pub fn whose(&self) -> [(Kind, usize); 4] {
        [Kind::Said, Kind::Repaired, Kind::Edited, Kind::Hand].map(|k| (k, self.blocks.iter().filter(|b| b.kind == k).map(|b| count(&b.text)).sum()))
    }
}

fn block_out(b: &Block) -> serde_json::Value {
    serde_json::json!({"id": b.id, "kind": b.kind.name(), "level": b.level, "text": b.text, "gap": b.gap})
}

fn block_in(v: &serde_json::Value) -> Option<Block> {
    Some(Block {
        id: u32::try_from(v.get("id")?.as_u64()?).ok()?,
        kind: Kind::named(v.get("kind")?.as_str()?)?,
        level: u8::try_from(v.get("level")?.as_u64()?).ok().filter(|l| *l <= 3)?,
        text: v.get("text")?.as_str()?.to_string(),
        gap: v.get("gap")?.as_str()?.to_string(),
    })
}

fn blocks_in(v: &serde_json::Value) -> Option<Vec<Block>> {
    v.as_array()?.iter().map(block_in).collect()
}

fn stood_out(s: &Stood) -> serde_json::Value {
    serde_json::json!({"from": s.from, "after": s.after, "blocks": s.blocks.iter().map(block_out).collect::<Vec<_>>()})
}

fn stood_in(v: &serde_json::Value) -> Option<Stood> {
    // An older Erle kept every block each time.
    if v.is_array() {
        return Some(Stood { from: 0, after: 0, blocks: blocks_in(v)? });
    }
    let many = |key: &str| usize::try_from(v.get(key)?.as_u64()?).ok();
    Some(Stood { from: many("from")?, after: many("after")?, blocks: blocks_in(v.get("blocks")?)? })
}

impl Spine {
    /// Everything needed to carry on later: the blocks, whose they are, and the journal with
    /// what stood before each change. Kept beside the note, never in it.
    pub fn keep(&self) -> String {
        let journal: Vec<_> = self.journal.iter().map(|e| serde_json::json!({
            "line": e.line,
            "before": e.before.as_ref().map(stood_out),
            "again": e.again.as_ref().map(stood_out),
        })).collect();
        serde_json::json!({"lead": self.lead, "blocks": self.blocks.iter().map(block_out).collect::<Vec<_>>(), "next": self.next, "journal": journal}).to_string()
    }

    /// Whose each part is, for another computer with the same note. Not what stood before: undo
    /// is for the one who made the change.
    pub fn marks(&self) -> String {
        Spine { journal: Vec::new(), ..self.clone() }.keep()
    }

    /// The note as it came from another computer, which knew whose the parts were as in `theirs`.
    /// A part that stands there or here as it was is whose it was; the rest is by hand. Undo does
    /// not go past this, as it does not go past any change made elsewhere. `spec/Whose.tla`.
    pub fn received(&self, markdown: &str, theirs: &Spine) -> Spine {
        // By its words, and not by which part it is: brought together, one may stand twice.
        let whose = |text: &str| self.blocks.iter().chain(&theirs.blocks).filter(|b| b.text == text).fold(Kind::Hand, |kind, b| kind.surer(b.kind));
        if self.markdown() == markdown {
            // The words are the same: only what is known about them may be more.
            let mut next = self.clone();
            next.blocks.iter_mut().for_each(|b| b.kind = whose(&b.text));
            return next;
        }
        let (lead, read) = read(markdown);
        let (mut there, mut here) = (theirs.blocks.clone(), self.blocks.clone());
        let mut next = self.next.max(theirs.next);
        let mut changed = 0;
        let mut fresh = || {
            next += 1;
            next - 1
        };
        let blocks = read
            .into_iter()
            .map(|(level, text, gap)| {
                let was = here.iter().position(|b| b.text == text).map(|at| here.remove(at));
                changed += usize::from(was.is_none());
                let id = match (there.iter().position(|b| b.text == text), was) {
                    (Some(at), _) => there.remove(at).id,
                    // Its number may be another part's there.
                    (None, Some(b)) if theirs.blocks.iter().all(|t| t.id != b.id) => b.id,
                    _ => fresh(),
                };
                Block { id, kind: whose(&text), level, text, gap }
            })
            .collect();
        let mut journal = self.journal.clone();
        journal.iter_mut().for_each(|e| (e.before, e.again) = (None, None));
        journal.push(Entry { line: format!("from another computer: {changed} changed, {} gone", here.len()), before: None, again: None });
        Spine { lead, blocks, next, journal }
    }

    /// Whether this knows more than `theirs` about whose the parts of a note are that reads the
    /// same to both.
    pub fn adds_to(&self, theirs: &Spine) -> bool {
        let kinds = |spine: &Spine| spine.blocks.iter().map(|b| b.kind).collect::<Vec<_>>();
        kinds(&theirs.received(&theirs.markdown(), self)) != kinds(theirs)
    }

    /// What `keep` wrote. Anything that does not read whole is not read at all.
    pub fn kept(text: &str) -> Option<Spine> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let blocks = blocks_in(v.get("blocks")?)?;
        let next = u32::try_from(v.get("next")?.as_u64()?).ok()?;
        if blocks.iter().any(|b| b.id >= next) {
            return None;
        }
        let journal = v.get("journal")?.as_array()?.iter().map(|e| {
            let stood = |v: &serde_json::Value| if v.is_null() { Some(None) } else { stood_in(v).map(Some) };
            // Kept before there was a redo: no `again`, and nothing to put back.
            let again = e.get("again").map_or(Some(None), stood)?;
            Some(Entry { line: e.get("line")?.as_str()?.to_string(), before: stood(e.get("before")?)?, again })
        }).collect::<Option<Vec<_>>>()?;
        Some(Spine { lead: v.get("lead")?.as_str()?.to_string(), blocks, next, journal })
    }
}

/// A note read as blocks, losing nothing: every byte of it is in the lead, a block or a gap.
///
/// Blank lines part blocks. A line of `#` to `###`, a space and a title is a heading. The note's
/// properties (between `---` lines at the top) and a block of code (between ``` or ~~~ lines)
/// are each one block, blank lines inside included. Everything else is kept as it is written.
fn read(markdown: &str) -> (String, Vec<(u8, String, String)>) {
    let mut lead = String::new();
    let mut blocks: Vec<(u8, String, String)> = Vec::new();
    // Inside the properties or a block of code: the line that ends it.
    let mut until: Option<String> = None;
    // Whether the last block is still open for more lines.
    let mut open = false;
    for (n, whole) in markdown.split_inclusive('\n').enumerate() {
        let line = whole.trim_end_matches(['\n', '\r']);
        let end = &whole[line.len()..];
        let fence = ["```", "~~~"].into_iter().find(|f| line.trim_start().starts_with(f));
        if let Some(closing) = &until {
            let last = blocks.last_mut().expect("inside one");
            last.1.push_str(&std::mem::take(&mut last.2));
            last.1.push_str(line);
            last.2 = end.to_string();
            if line.trim() == closing || (closing != "---" && line.trim_start().starts_with(closing.as_str())) {
                until = None;
            }
            continue;
        }
        if line.trim().is_empty() {
            match blocks.last_mut() {
                Some(last) => last.2.push_str(whole),
                None => lead.push_str(whole),
            }
            open = false;
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        let title = line.get(hashes..).and_then(|rest| rest.strip_prefix(' '));
        // Only a heading that is written back exactly as it stands is taken as one.
        let heading = title.filter(|t| (1..=3).contains(&hashes) && !t.is_empty() && t.trim() == *t);
        if let Some(title) = heading {
            blocks.push((hashes as u8, title.to_string(), end.to_string()));
            open = false;
        } else if n == 0 && line == "---" {
            blocks.push((0, line.to_string(), end.to_string()));
            until = Some("---".into());
        } else if let Some(fence) = fence {
            blocks.push((0, line.to_string(), end.to_string()));
            until = Some(fence.to_string());
            open = false;
        } else if open {
            let last = blocks.last_mut().expect("open means there is one");
            last.1.push_str(&std::mem::take(&mut last.2));
            last.1.push_str(line);
            last.2 = end.to_string();
        } else {
            blocks.push((0, line.to_string(), end.to_string()));
            open = true;
        }
    }
    (lead, blocks)
}

impl Spine {
    /// The document after the writer typed in the note, here. What was not touched is still whose
    /// it was; the rest is by hand. A run of typing is one line in the journal, however often it is
    /// written down.
    pub fn typed(&self, markdown: &str) -> Spine {
        self.written(markdown, Kind::Hand)
    }

    /// The same, for words that are of this `kind`: typed, or offered by the editor and accepted.
    pub fn written(&self, markdown: &str, kind: Kind) -> Spine {
        let line = if kind == Kind::Hand { "by hand".to_string() } else { format!("{}, accepted", kind.name()) };
        let mut next = apply(self, &Op::Absorb { markdown: markdown.into() }).unwrap_or_else(|_| self.clone());
        if next.journal.len() > self.journal.len() {
            next.journal.pop();
            if next.journal.last().is_none_or(|e| e.line != line) {
                next.journal.push(Entry { line, before: None, again: None });
            }
            for block in &mut next.blocks {
                if !self.blocks.iter().any(|was| was.id == block.id && was.text == block.text) {
                    block.kind = kind;
                }
            }
        }
        next
    }
}

/// The document after `op`, or why not. The document given is never changed.
pub fn apply(spine: &Spine, op: &Op) -> Result<Spine, Refused> {
    let mut next = spine.clone();
    let line = match op {
        Op::Add { after, level, text, kind } => {
            let text = text.trim();
            if text.is_empty() || *level > 3 {
                return Err(Refused::Empty);
            }
            let slot = spine.slot(*after)?;
            let id = spine.next;
            next.next += 1;
            if *level > 0 && text.contains('\n') {
                return Err(Refused::Empty); // a heading is one line
            }
            next.set(slot, Block { id, kind: *kind, level: *level, text: text.to_string(), gap: String::new() });
            format!("add {id} {}, {} words", kind.name(), count(text))
        }
        Op::Rework { id, text, kind } => {
            let at = spine.open(*id)?;
            let text = text.trim();
            if text.is_empty() {
                return Err(Refused::Empty);
            }
            let was = &spine.blocks[at];
            // Only the writer writes over the writer: by hand, or by accepting a suggestion.
            if was.level > 0 && text.contains('\n') {
                return Err(Refused::Empty); // a heading is one line
            }
            if was.kind == Kind::Hand && matches!(kind, Kind::Said | Kind::Repaired) {
                return Err(Refused::ByHand);
            }
            if *kind == Kind::Repaired && !yours::added(&was.text, text).is_empty() {
                return Err(Refused::NotYourWords);
            }
            next.blocks[at].text = text.to_string();
            next.blocks[at].kind = *kind;
            format!("rework {id} {}, {} words to {}", kind.name(), count(&was.text), count(text))
        }
        Op::Move { id, after } => {
            let from = spine.open(*id)?;
            if *after == Some(*id) {
                return Err(Refused::NoSuchBlock);
            }
            spine.slot(*after)?;
            let block = next.lift(from);
            let slot = next.slot(*after)?;
            next.set(slot, block);
            format!("move {id}")
        }
        Op::Promote { id, level } => {
            let at = spine.open(*id)?;
            if *level > 3 || (*level > 0 && spine.blocks[at].text.contains('\n')) {
                return Err(Refused::Empty); // a heading is one line
            }
            next.blocks[at].level = *level;
            format!("promote {id} to {level}")
        }
        Op::Cut { id } => {
            let at = spine.open(*id)?;
            let cut = next.lift(at);
            format!("cut {id} {}, {} words", cut.kind.name(), count(&cut.text))
        }
        Op::Absorb { markdown } => {
            if spine.markdown() == *markdown {
                return Ok(next); // nothing was changed out there
            }
            let (lead, read) = read(markdown);
            // A block still standing as it was keeps its number and whose it is. The rest is by hand.
            let mut left: Vec<Block> = spine.blocks.clone();
            let mut changed = 0;
            next.lead = lead;
            next.blocks = read
                .into_iter()
                .map(|(level, text, gap)| match left.iter().position(|b| b.text == text) {
                    Some(at) => Block { level, gap, ..left.remove(at) },
                    None => {
                        changed += 1;
                        next.next += 1;
                        Block { id: next.next - 1, kind: Kind::Hand, level, text, gap }
                    }
                })
                .collect();
            // Undo does not go past this, so what stood before the earlier changes is never asked for.
            next.journal.iter_mut().for_each(|e| (e.before, e.again) = (None, None));
            next.journal.push(Entry { line: format!("by hand, outside: {changed} changed, {} gone", left.len()), before: None, again: None });
            return Ok(next);
        }
        Op::Answer { markdown } => {
            let read = apply(spine, &Op::Absorb { markdown: markdown.clone() })?;
            if read.blocks == spine.blocks {
                return Err(Refused::Empty);
            }
            let stood = |b: &Block| spine.blocks.iter().any(|was| was.id == b.id && was.text == b.text);
            next.blocks = read.blocks;
            next.next = read.next;
            next.blocks.iter_mut().filter(|b| !stood(b)).for_each(|b| b.kind = Kind::Edited);
            format!("answer, {} parts to {}", spine.blocks.len(), next.blocks.len())
        }
        Op::Undo => {
            // The last change of Erle's still standing. A note of an earlier taking or putting
            // back is passed over: it is no change itself.
            let Some(at) = spine.standing() else { return Err(Refused::NothingToUndo) };
            let Entry { before: Some(before), line, .. } = spine.journal[at].clone() else { return Err(Refused::NothingToUndo) };
            next.blocks = before.whole(&spine.blocks).ok_or(Refused::NothingToUndo)?;
            next.journal.remove(at);
            // What was taken back stays written down.
            next.journal.push(Entry { line: format!("{TOOK}{line}"), before: None, again: Some(Stood::of(&spine.blocks, &next.blocks)) });
            return Ok(next);
        }
        Op::Redo => {
            let Some(at) = spine.journal.iter().rposition(|e| e.again.is_some()) else { return Err(Refused::NothingToRedo) };
            let Entry { line, again: Some(again), .. } = next.journal.remove(at) else { return Err(Refused::NothingToRedo) };
            let line = line.strip_prefix(TOOK).unwrap_or(&line).to_string();
            next.blocks = again.whole(&spine.blocks).ok_or(Refused::NothingToRedo)?;
            // The change is back where it was: after the last one standing, to be taken back again.
            let after = next.standing().map_or(0, |at| at + 1);
            next.journal.insert(after, Entry { line: line.clone(), before: Some(Stood::of(&spine.blocks, &next.blocks)), again: None });
            next.journal.push(Entry { line: format!("{PUT}{line}"), before: None, again: None });
            return Ok(next);
        }
    };
    // Something new: what was taken back before it can no longer be put back over it.
    next.journal.iter_mut().for_each(|e| e.again = None);
    next.journal.push(Entry { line, before: Some(Stood::of(&spine.blocks, &next.blocks)), again: None });
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(spine: &Spine, text: &str) -> Spine {
        let after = spine.blocks().last().map(|b| b.id);
        apply(spine, &Op::Add { after, level: 0, text: text.into(), kind: Kind::Said }).unwrap()
    }

    fn three() -> Spine {
        let s = said(&Spine::default(), "the list goes out friday");
        let s = said(&s, "its a big list");
        said(&s, "i need you to check the numbers")
    }

    fn texts(s: &Spine) -> Vec<&str> {
        s.blocks().iter().map(|b| b.text.as_str()).collect()
    }

    #[test]
    fn what_is_said_is_added_in_order_and_written_down() {
        let s = three();
        assert_eq!(texts(&s), ["the list goes out friday", "its a big list", "i need you to check the numbers"]);
        assert_eq!(s.journal()[1], "add 1 said, 4 words");
        assert!(!s.journal().join(" ").contains("friday"), "the journal has no words in it");
    }

    #[test]
    fn a_repair_may_tidy_but_not_bring_a_word() {
        let s = three();
        let tidy = apply(&s, &Op::Rework { id: 1, text: "It's a big list.".into(), kind: Kind::Repaired });
        assert_eq!(tidy, Err(Refused::NotYourWords), "it's is not its");
        let tidy = apply(&s, &Op::Rework { id: 0, text: "The list goes out Friday.".into(), kind: Kind::Repaired }).unwrap();
        assert_eq!(tidy.blocks()[0].kind, Kind::Repaired);
        assert_eq!(apply(&s, &Op::Rework { id: 0, text: "The full list goes out Friday.".into(), kind: Kind::Repaired }), Err(Refused::NotYourWords));
    }

    #[test]
    fn a_machine_does_not_write_over_what_was_done_by_hand() {
        let s = apply(&three(), &Op::Rework { id: 1, text: "It is a long list".into(), kind: Kind::Hand }).unwrap();
        assert_eq!(apply(&s, &Op::Rework { id: 1, text: "it is a long list".into(), kind: Kind::Repaired }), Err(Refused::ByHand));
        assert_eq!(apply(&s, &Op::Rework { id: 1, text: "it is long".into(), kind: Kind::Said }), Err(Refused::ByHand));
        let accepted = apply(&s, &Op::Rework { id: 1, text: "It is a heavy list".into(), kind: Kind::Edited }).unwrap();
        assert_eq!(accepted.blocks()[1].kind, Kind::Edited, "the writer accepting a suggestion is the writer");
    }

    #[test]
    fn moving_and_promoting_change_no_words() {
        let s = apply(&three(), &Op::Move { id: 2, after: None }).unwrap();
        assert_eq!(texts(&s)[0], "i need you to check the numbers");
        let s = apply(&s, &Op::Move { id: 2, after: Some(1) }).unwrap();
        assert_eq!(texts(&s), ["the list goes out friday", "its a big list", "i need you to check the numbers"]);
        let s = apply(&s, &Op::Promote { id: 0, level: 2 }).unwrap();
        assert_eq!(s.markdown(), "## the list goes out friday\n\nits a big list\n\ni need you to check the numbers\n");
        assert_eq!(apply(&s, &Op::Move { id: 1, after: Some(1) }), Err(Refused::NoSuchBlock));
        assert_eq!(apply(&s, &Op::Move { id: 9, after: None }), Err(Refused::NoSuchBlock));
    }

    #[test]
    fn undo_takes_back_exactly_the_last_change() {
        let s = three();
        let cut = apply(&s, &Op::Cut { id: 1 }).unwrap();
        assert_eq!(cut.blocks().len(), 2);
        let back = apply(&cut, &Op::Undo).unwrap();
        assert_eq!(back.blocks(), s.blocks());
        assert_eq!(back.journal().last().unwrap(), &"took back: cut 1 said, 4 words");
        // The next undo takes back the change before that one, and so on to the start.
        let mut s = back;
        for left in [2, 1, 0] {
            s = apply(&s, &Op::Undo).unwrap();
            assert_eq!(s.blocks().len(), left);
        }
        assert_eq!(apply(&s, &Op::Undo), Err(Refused::NothingToUndo), "nothing is left to take back");
    }

    /// spec/Document.tla on this code: steps at random, on notes as people write them, and what
    /// the spec promises looked at after each.
    #[test]
    fn whatever_is_done_to_a_document_the_code_keeps_what_the_spec_promises() {
        const WORDS: [&str; 9] = ["the lira", "fell um in march", "- one\n- two", "blåbær 20 %", "a  b", "```\ncode\n\nmore\n```", "said so", "1. first", "> quoted"];
        let (mut undone, mut redone, mut refused) = (0, 0, 0);
        for seed in 0..1500u64 {
            let mut at = seed;
            let mut dice = |n: usize| {
                at = at.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let z = (at ^ (at >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                ((z ^ (z >> 31)) % n as u64) as usize
            };
            let mut s = if seed % 3 == 0 { absorbed(REAL) } else { Spine::default() };
            // What stood before each change that can be taken back, and what was taken back.
            let (mut before, mut again): (Vec<Spine>, Vec<Spine>) = (Vec::new(), Vec::new());
            let mut trace = Vec::new();
            for _ in 0..25 {
                let id = |n: usize| s.blocks.get(n).map_or(99, |b| b.id);
                let (one, other) = (id(dice(s.blocks.len() + 1)), id(dice(s.blocks.len() + 1)));
                let after = (dice(4) > 0).then_some(other);
                let kind = [Kind::Said, Kind::Repaired, Kind::Edited, Kind::Hand][dice(4)];
                let words = format!("{}{}", WORDS[dice(9)], ["", " again", "\n\nand on"][dice(3)]);
                let markdown = s.markdown();
                let outside = match dice(4) {
                    0 => format!("{markdown}\n{words}\n"),
                    1 => format!("{words}\n\n{markdown}"),
                    2 => markdown.lines().skip(dice(4)).collect::<Vec<_>>().join("\n"),
                    _ => markdown.replacen("the", "a", 1),
                };
                let op = match dice(17) {
                    0..=2 => Op::Add { after, level: 0, text: words, kind },
                    3 => Op::Add { after, level: 1 + dice(3) as u8, text: words, kind },
                    4 | 5 => Op::Rework { id: one, text: words, kind },
                    // A tidying that brings no word.
                    6 => Op::Rework { id: one, text: s.blocks.iter().find(|b| b.id == one).map_or(String::new(), |b| b.text.replace("um ", "")), kind: Kind::Repaired },
                    7 => Op::Move { id: one, after },
                    8 => Op::Promote { id: one, level: dice(4) as u8 },
                    9 => Op::Cut { id: one },
                    10 => Op::Absorb { markdown: outside },
                    11..=13 => Op::Undo,
                    16 if !s.blocks.is_empty() => {
                        let places = crate::answer::places(&s);
                        let (a, b) = (dice(places.len()), dice(places.len()));
                        let to = (dice(2) == 0).then(|| places[dice(places.len())].from);
                        crate::answer::change(&s, places[a.min(b)].from, places[a.max(b)].end, to.filter(|to| *to < places[a.min(b)].from), ["", "Other words."][dice(2)])
                    }
                    _ => Op::Redo,
                };
                trace.push(format!("{op:?}"));
                let told = || format!("seed {seed}\n{}\nfrom {:#?}", trace.join("\n"), s.blocks);
                // Typing in Erle is taken in as a change outside is.
                let done = match &op {
                    Op::Absorb { markdown } if dice(2) == 0 => Ok(s.typed(markdown)),
                    op => apply(&s, op),
                };
                let next = match done {
                    Ok(next) => next,
                    Err(why) => {
                        refused += 1;
                        assert!(why != Refused::NothingToUndo || before.is_empty(), "{}", told());
                        assert!(why != Refused::NothingToRedo || again.is_empty(), "{}", told());
                        continue;
                    }
                };
                match &op {
                    // UndoIsExact, NotPastAHandEdit
                    Op::Undo => {
                        let was = before.pop().unwrap_or_else(|| panic!("past a hand edit: {}", told()));
                        assert_eq!((&next.blocks, next.markdown()), (&was.blocks, was.markdown()), "{}", told());
                        again.push(s.clone());
                        undone += 1;
                    }
                    // RedoIsExact, NotOverANewChange
                    Op::Redo => {
                        let was = again.pop().unwrap_or_else(|| panic!("over a new change: {}", told()));
                        assert_eq!((&next.blocks, next.markdown()), (&was.blocks, was.markdown()), "{}", told());
                        before.push(s.clone());
                        redone += 1;
                    }
                    Op::Absorb { markdown } => {
                        assert_eq!(next.markdown(), *markdown, "{}", told());
                        if next.blocks != s.blocks || next.journal != s.journal {
                            (before, again) = (Vec::new(), Vec::new());
                        }
                        // What still stands as it was is still whose it was.
                        for b in &next.blocks {
                            assert!(b.kind == Kind::Hand || s.blocks.iter().any(|was| (was.id, was.kind, &was.text) == (b.id, b.kind, &b.text)), "{}", told());
                        }
                    }
                    op => {
                        before.push(s.clone());
                        again.clear();
                        // HandIsNotWrittenOver, YoursStaysYours
                        if let Op::Rework { id, text, kind: kind @ (Kind::Said | Kind::Repaired) } = op {
                            let was = s.blocks.iter().find(|b| b.id == *id).unwrap();
                            assert!(was.kind != Kind::Hand, "{}", told());
                            assert!(*kind != Kind::Repaired || yours::added(&was.text, text).is_empty(), "{}", told());
                        }
                        if let Op::Answer { markdown } = op {
                            let lead = |text: &str| text.trim_start_matches(['\n', '\r']).to_string();
                            assert_eq!(lead(&next.markdown()), lead(markdown), "{}", told());
                            for b in &next.blocks {
                                assert!(b.kind == Kind::Edited || s.blocks.iter().any(|was| (was.id, was.kind, &was.text) == (b.id, b.kind, &b.text)), "{}", told());
                            }
                        }
                        // And no other part is touched.
                        let aimed = match op {
                            Op::Rework { id, .. } | Op::Move { id, .. } | Op::Promote { id, .. } | Op::Cut { id } => *id,
                            _ => s.next,
                        };
                        let rest = |s: &Spine| s.blocks.iter().filter(|b| b.id != aimed).map(|b| (b.id, b.kind, b.level, b.text.clone())).collect::<Vec<_>>();
                        assert!(matches!(op, Op::Answer { .. }) || rest(&next) == rest(&s), "{}", told());
                    }
                }
                let mut ids: Vec<_> = next.blocks.iter().map(|b| b.id).collect();
                ids.sort_unstable();
                ids.dedup();
                assert!(ids.len() == next.blocks.len() && ids.iter().all(|id| *id < next.next), "{}", told());
                // It is kept and read back between any two changes, as the service does.
                s = if dice(2) == 0 { Spine::kept(&next.keep()).unwrap() } else { next };
            }
        }
        assert!(undone > 1500 && redone > 500 && refused > 1000, "it hardly did anything: {undone} {redone} {refused}");
    }

    #[test]
    fn redo_puts_back_exactly_what_undo_took_and_never_over_something_new() {
        let s = three();
        let cut = apply(&s, &Op::Cut { id: 1 }).unwrap();
        assert_eq!(apply(&cut, &Op::Redo), Err(Refused::NothingToRedo), "nothing was taken back");
        // All the way back and all the way forward, through what is kept on disk each time.
        let kept = |s: Spine| Spine::kept(&s.keep()).unwrap();
        let (mut now, mut seen) = (cut.clone(), vec![cut.blocks().to_vec()]);
        while let Ok(back) = apply(&now, &Op::Undo) {
            now = kept(back);
            seen.push(now.blocks().to_vec());
        }
        assert_eq!(seen.len(), 5);
        seen.pop();
        while let Some(was) = seen.pop() {
            now = kept(apply(&now, &Op::Redo).unwrap());
            assert_eq!(now.blocks(), was);
        }
        assert_eq!(apply(&now, &Op::Redo), Err(Refused::NothingToRedo));
        assert_eq!(now.journal().last().unwrap(), &"put back: cut 1 said, 4 words");
        // And back once more: the change put back can be taken back like any other.
        let back = apply(&now, &Op::Undo).unwrap();
        assert_eq!(back.blocks(), s.blocks());
        // Something new, by Erle or outside it, and there is nothing to put back.
        assert_eq!(apply(&said(&back, "and the totals"), &Op::Redo), Err(Refused::NothingToRedo));
        let outside = apply(&back, &Op::Absorb { markdown: back.markdown().replace("friday", "Friday") }).unwrap();
        assert_eq!(apply(&outside, &Op::Redo), Err(Refused::NothingToRedo));
        // Kept by an Erle that knew no redo.
        assert!(Spine::kept(&s.keep().replace(",\"again\":null", "").replace("\"again\":null,", "")).is_some());
    }

    #[test]
    fn what_undo_needs_does_not_grow_with_the_document() {
        let words = "a paragraph as somebody says it, which is not a short one";
        let mut stood = vec![Spine::default()];
        for _ in 0..200 {
            stood.push(said(stood.last().unwrap(), words));
        }
        let long = stood.pop().unwrap().keep();
        assert!(long.len() < 200 * 1000, "{}", long.len());
        let mut s = Spine::kept(&long).unwrap();
        while let Some(was) = stood.pop() {
            s = apply(&s, &Op::Undo).unwrap();
            assert_eq!(s.blocks(), was.blocks());
        }
        // An older Erle kept every block each time, and a place that is not there is not gone to.
        let two = apply(&three(), &Op::Cut { id: 1 }).unwrap();
        let mut kept: serde_json::Value = serde_json::from_str(&two.keep()).unwrap();
        kept["journal"][3]["before"] = three().blocks().iter().map(block_out).collect();
        assert_eq!(apply(&Spine::kept(&kept.to_string()).unwrap(), &Op::Undo).unwrap().blocks(), three().blocks());
        kept["journal"][3]["before"] = serde_json::json!({"from": 2, "after": 9, "blocks": []});
        assert_eq!(apply(&Spine::kept(&kept.to_string()).unwrap(), &Op::Undo), Err(Refused::NothingToUndo));
    }

    #[test]
    fn undo_does_not_reach_past_a_hand_edit_in_the_note() {
        let s = three();
        let note = s.markdown().replace("its a big list", "It's a long list.");
        let s = apply(&s, &Op::Absorb { markdown: note }).unwrap();
        assert_eq!(s.blocks()[1].kind, Kind::Hand);
        assert_eq!(s.blocks()[0].id, 0, "what was not touched keeps its number");
        assert_eq!(s.blocks()[2].kind, Kind::Said);
        assert_eq!(apply(&s, &Op::Undo), Err(Refused::NothingToUndo));
        let s2 = said(&s, "and the totals");
        assert_eq!(apply(&s2, &Op::Undo).unwrap().blocks(), s.blocks());
    }

    #[test]
    fn a_run_of_typing_is_one_line_in_the_journal_and_takes_nothing_from_what_was_said() {
        let s = three();
        let typed = ["its a big", "its a bigger", "its a bigger list"].iter().fold(s.clone(), |s, now| {
            let was = s.blocks()[1].text.clone();
            s.typed(&s.markdown().replace(&was, now))
        });
        assert_eq!(texts(&typed), ["the list goes out friday", "its a bigger list", "i need you to check the numbers"]);
        assert_eq!(typed.journal().len(), s.journal().len() + 1);
        assert_eq!(typed.blocks().iter().map(|b| b.kind).collect::<Vec<_>>(), [Kind::Said, Kind::Hand, Kind::Said]);
        assert_eq!(typed.typed(&typed.markdown()), typed, "nothing typed is no change");
        assert_eq!(apply(&typed, &Op::Undo), Err(Refused::NothingToUndo), "Erle takes back nothing past what was typed");
        let later = said(&typed, "one more").typed("all new");
        assert!(!later.keep().contains("one more"), "and what can never be taken back is not kept");
        assert_eq!(later.journal().len(), typed.journal().len() + 2, "a new run after something else is a line of its own");
    }

    #[test]
    fn a_note_nobody_touched_is_not_a_change() {
        let s = three();
        let same = apply(&s, &Op::Absorb { markdown: s.markdown() }).unwrap();
        assert_eq!(same, s);
    }

    #[test]
    fn the_note_reads_back_as_it_was_written() {
        let s = apply(&three(), &Op::Promote { id: 0, level: 1 }).unwrap();
        let fresh = apply(&Spine::default(), &Op::Absorb { markdown: s.markdown() }).unwrap();
        assert_eq!(fresh.markdown(), s.markdown());
        let wrapped = apply(&Spine::default(), &Op::Absorb { markdown: "# Title\nfirst line\nsecond line\n\n#hashtag stays a paragraph\n".into() }).unwrap();
        assert_eq!(texts(&wrapped), ["Title", "first line\nsecond line", "#hashtag stays a paragraph"]);
    }

    #[test]
    fn a_document_kept_and_read_back_is_the_same_and_can_still_undo() {
        let s = apply(&three(), &Op::Cut { id: 1 }).unwrap();
        let s = apply(&s, &Op::Absorb { markdown: s.markdown().replace("friday", "Friday") }).unwrap();
        let s = said(&s, "and the totals");
        let back = Spine::kept(&s.keep()).unwrap();
        assert_eq!(back, s);
        assert_eq!(apply(&back, &Op::Undo).unwrap().blocks().len(), 2);
        assert_eq!(Spine::kept("{\"blocks\":[{\"id\":5,\"kind\":\"said\",\"level\":0,\"text\":\"x\"}],\"next\":1,\"journal\":[]}"), None, "a number that could be given out twice");
        assert_eq!(Spine::kept("not it"), None);
    }

    /// What a real note has in it: properties, a list, a table, code with a blank line inside,
    /// a heading sitting on its text, odd spacing, and no line break at the very end.
    const REAL: &str = "---\ntags: [x]\naliases:\n  - Pricing\n---\n\n\n# Pricing\nSits right under its heading.\n\n- a\n- b\n  - c\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```sh\necho one\n\necho two\n```\n\n> a quote\n> over two lines\n\n#tag not a heading\n####  four hashes\n\r\nLast line, no break after it";

    fn absorbed(markdown: &str) -> Spine {
        apply(&Spine::default(), &Op::Absorb { markdown: markdown.into() }).unwrap()
    }

    #[test]
    fn a_note_is_written_back_byte_for_byte() {
        for note in [REAL, "", "\n\n", "one line", "\n\n  \nstarts with blank lines\n\n\n\n", "# Only a heading", "```\nnever closed\n\nstill code", "---\nnot closed\n\ntext", "a\r\n\r\nb\r\n"] {
            assert_eq!(absorbed(note).markdown(), note, "{note:?}");
        }
        let s = absorbed(REAL);
        let kinds: Vec<&str> = s.blocks().iter().map(|b| b.text.lines().next().unwrap()).collect();
        assert_eq!(kinds, ["---", "Pricing", "Sits right under its heading.", "- a", "| a | b |", "```sh", "> a quote", "#tag not a heading", "Last line, no break after it"]);
        assert!(s.blocks()[5].text.contains("echo one\n\necho two"), "the blank line inside the code is inside the block");
    }

    #[test]
    fn adding_to_a_real_note_touches_nothing_else_and_undo_puts_back_every_byte() {
        let s = absorbed(REAL);
        let first = apply(&s, &Op::Add { after: None, level: 0, text: "New first line".into(), kind: Kind::Hand }).unwrap();
        assert_eq!(apply(&first, &Op::Undo).unwrap().markdown(), REAL);

        let last = s.blocks().last().unwrap().id;
        let end = apply(&s, &Op::Add { after: Some(last), level: 0, text: "said at the end".into(), kind: Kind::Said }).unwrap();
        assert_eq!(end.markdown(), format!("{REAL}\n\nsaid at the end\n"));
        assert_eq!(apply(&end, &Op::Undo).unwrap().markdown(), REAL);

        let heading = s.blocks()[1].id;
        let under = apply(&s, &Op::Add { after: Some(heading), level: 0, text: "said under the heading".into(), kind: Kind::Said }).unwrap();
        assert_eq!(under.markdown(), REAL.replace("# Pricing\n", "# Pricing\nsaid under the heading\n\n"));
        assert_eq!(absorbed(&under.markdown()).blocks().len(), s.blocks().len() + 1, "and it reads back as a block of its own");
    }

    #[test]
    fn every_change_to_a_real_note_reads_back_as_the_same_blocks_and_undoes_exactly() {
        let s = absorbed(REAL);
        let ids: Vec<BlockId> = s.blocks().iter().map(|b| b.id).collect();
        let mut ops = vec![Op::Add { after: None, level: 2, text: "A heading".into(), kind: Kind::Hand }];
        for id in &ids {
            ops.push(Op::Cut { id: *id });
            ops.push(Op::Add { after: Some(*id), level: 0, text: "two\nlines".into(), kind: Kind::Hand });
            ops.push(Op::Rework { id: *id, text: "other words".into(), kind: Kind::Hand });
            for after in std::iter::once(None).chain(ids.iter().map(|a| Some(*a))) {
                ops.push(Op::Move { id: *id, after });
            }
        }
        for op in ops {
            let Ok(next) = apply(&s, &op) else { continue };
            let texts = |sp: &Spine| sp.blocks().iter().map(|b| (b.level, b.text.clone())).collect::<Vec<_>>();
            assert_eq!(texts(&absorbed(&next.markdown())), texts(&next), "what is written reads back as the same blocks: {op:?}");
            assert_eq!(apply(&next, &Op::Undo).unwrap().markdown(), REAL, "{op:?}");
            // Nothing but the block changed, and blank lines beside it, is different.
            let touched = match &op { Op::Add { .. } => None, Op::Cut { id } | Op::Rework { id, .. } | Op::Move { id, .. } => Some(*id), _ => None };
            for was in s.blocks().iter().filter(|b| Some(b.id) != touched) {
                assert!(next.blocks().iter().any(|b| b.id == was.id && b.text == was.text && b.level == was.level), "{op:?} changed block {}", was.id);
            }
        }
    }

    #[test]
    fn the_properties_stay_first_and_are_not_changed_from_here() {
        let s = absorbed(REAL);
        let props = s.properties().unwrap();
        let first = apply(&s, &Op::Add { after: None, level: 0, text: "New first line".into(), kind: Kind::Hand }).unwrap();
        assert!(first.markdown().starts_with("---\ntags: [x]\naliases:\n  - Pricing\n---\n\n\nNew first line\n\n# Pricing\n"), "{:?}", first.markdown());
        assert_eq!(apply(&first, &Op::Undo).unwrap().markdown(), REAL);
        let moved = apply(&s, &Op::Move { id: s.blocks()[3].id, after: None }).unwrap();
        assert_eq!((moved.blocks()[0].id, moved.blocks()[1].id), (props, s.blocks()[3].id));
        assert_eq!(apply(&moved, &Op::Undo).unwrap().markdown(), REAL);
        for op in [
            Op::Move { id: props, after: Some(s.blocks()[2].id) },
            Op::Cut { id: props },
            Op::Promote { id: props, level: 1 },
            Op::Rework { id: props, text: "words".into(), kind: Kind::Hand },
        ] {
            assert_eq!(apply(&s, &op), Err(Refused::Properties), "{op:?}");
        }
        // The same lines lower down are a rule and some text, not properties.
        let lower = absorbed("text\n\n---\ntags: [x]\n---\n");
        assert_eq!(lower.properties(), None);
        assert_eq!(absorbed("\n---\na: b\n---\n").properties(), None, "nor after a blank line");
    }

    #[test]
    fn a_heading_is_one_line() {
        let s = absorbed(REAL);
        assert_eq!(apply(&s, &Op::Promote { id: s.blocks()[3].id, level: 1 }), Err(Refused::Empty), "a list is not made a heading");
        assert_eq!(apply(&s, &Op::Add { after: None, level: 1, text: "two\nlines".into(), kind: Kind::Hand }), Err(Refused::Empty));
        assert_eq!(apply(&s, &Op::Rework { id: s.blocks()[1].id, text: "two\nlines".into(), kind: Kind::Hand }), Err(Refused::Empty));
    }

    #[test]
    fn an_editor_reads_running_text_only() {
        let s = absorbed(REAL);
        let prose: Vec<&str> = s.blocks().iter().filter(|b| b.prose()).map(|b| b.text.lines().next().unwrap()).collect();
        assert_eq!(prose, ["Sits right under its heading.", "- a", "#tag not a heading", "Last line, no break after it"]);
    }

    #[test]
    fn whose_words_are_counted() {
        let s = three();
        let s = apply(&s, &Op::Rework { id: 1, text: "It is a heavy list".into(), kind: Kind::Edited }).unwrap();
        let s = apply(&s, &Op::Add { after: None, level: 1, text: "Friday".into(), kind: Kind::Hand }).unwrap();
        assert_eq!(s.whose(), [(Kind::Said, 12), (Kind::Repaired, 0), (Kind::Edited, 5), (Kind::Hand, 1)]);
    }

    #[test]
    fn nothing_and_nowhere_are_refused_and_change_nothing() {
        let s = three();
        assert_eq!(apply(&s, &Op::Add { after: None, level: 0, text: "  ".into(), kind: Kind::Said }), Err(Refused::Empty));
        assert_eq!(apply(&s, &Op::Add { after: Some(7), level: 0, text: "x".into(), kind: Kind::Said }), Err(Refused::NoSuchBlock));
        assert_eq!(apply(&s, &Op::Promote { id: 0, level: 4 }), Err(Refused::Empty));
        assert_eq!(apply(&s, &Op::Cut { id: 7 }), Err(Refused::NoSuchBlock));
        assert_eq!(apply(&Spine::default(), &Op::Undo), Err(Refused::NothingToUndo));
    }
}
