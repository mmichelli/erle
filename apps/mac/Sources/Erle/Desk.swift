// What the window knows, and everything it can do. Each thing is asked of the service.
import SwiftUI
import AppKit
import AVFoundation

enum Act: String, CaseIterable, Identifiable {
    case speak = "Document: Speak into it, or stop"
    case order = "Document: Order it, each part on one line, or read it again"
    case editor = "Document: Suggest changes"
    case moveUp = "Part: Move up"
    case moveDown = "Part: Move down"
    case heading = "Part: Heading, a level deeper, or text again"
    case cut = "Part: Cut"
    case accept = "Offer: Take the first"
    case keepMine = "Offer: Keep mine"
    case undo = "Undo"
    case redo = "Redo"
    case next = "Go: Next document"
    case previous = "Go: Previous document"
    case new = "New document"
    case folder = "Choose the folder your notes are in"
    case follow = "Keep this folder the same as another computer's"
    case model = "Suggestions: Which model"
    var id: String { rawValue }
    var keys: String {
        switch self {
        case .speak: return "⇧⌘Space"
        case .order: return "⇧⌘O"
        case .editor: return "⇧⌘E"
        case .moveUp: return "⌥↑"
        case .moveDown: return "⌥↓"
        case .heading: return "⇧⌘H"
        case .cut: return "⇧⌘K"
        case .accept: return "⌘."
        case .keepMine: return "⇧⌘."
        case .undo: return "⌘Z"
        case .redo: return "⇧⌘Z"
        case .next: return "⇧⌘]"
        case .previous: return "⇧⌘["
        case .new: return "⌘N"
        case .folder, .follow, .model: return ""
        }
    }
}

/// What is offered now: the part, what was found in it, and the words it is about.
struct Offer: Equatable {
    let block: Block
    let found: Found
    let was: String
    /// From the editor, and not from the checker.
    var edited = false
}

/// What the editor suggests about one part, and what the part read when it was read.
struct Edit: Equatable {
    let block: Int
    var text: String
    var found: Found
}

/// One row of the list: a folder and how many documents are in it, or a document.
struct Row: Identifiable, Equatable {
    let id: String
    let name: String
    let depth: Int
    /// How many documents are in it, for a folder.
    var count: Int?
}

@MainActor
final class Desk: ObservableObject {
    @Published var documents: [String] = [] { didSet { rows = Desk.rows(documents, changed, unfolded) } }
    /// When each document last changed.
    private var changed: [String: UInt64] = [:]
    /// The folders that are open in the list.
    @Published var unfolded: Set<String> = [] { didSet { rows = Desk.rows(documents, changed, unfolded) } }
    @Published private(set) var rows: [Row] = []

    /// As on Linux: in each folder its folders by name, then its documents, newest first. With no
    /// word on which folders are open, all of everything.
    nonisolated static func rows(_ documents: [String], _ changed: [String: UInt64], _ open: Set<String>?) -> [Row] {
        var folders: [String: Set<String>] = [:], here: [String: [String]] = [:], count: [String: Int] = [:]
        for document in documents {
            let parts = document.split(separator: "/").map(String.init)
            var at = ""
            for folder in parts.dropLast() {
                let next = at.isEmpty ? folder : at + "/" + folder
                folders[at, default: []].insert(next)
                count[next, default: 0] += 1
                at = next
            }
            here[at, default: []].append(document)
        }
        func last(_ path: String) -> String { path.split(separator: "/").last.map(String.init) ?? path }
        func fill(_ at: String, _ depth: Int) -> [Row] {
            var all: [Row] = []
            for folder in (folders[at] ?? []).sorted(by: { $0.localizedStandardCompare($1) == .orderedAscending }) {
                // A folder and a document may have one name, so a folder's ends in a slash.
                all.append(Row(id: folder + "/", name: last(folder), depth: depth, count: count[folder]))
                if open?.contains(folder) ?? true { all += fill(folder, depth + 1) }
            }
            let newest = (here[at] ?? []).sorted {
                let (a, b) = (changed[$0] ?? 0, changed[$1] ?? 0)
                return a == b ? $0.localizedStandardCompare($1) == .orderedAscending : a > b
            }
            return all + newest.map { Row(id: $0, name: last($0), depth: depth) }
        }
        return fill("", 0)
    }

    /// Open a folder in the list, or close it.
    func fold(_ row: Row) {
        let folder = String(row.id.dropLast())
        if unfolded.contains(folder) { unfolded.remove(folder) } else { unfolded.insert(folder) }
    }

    /// Open the folders a document is in.
    private func unfold(_ name: String) {
        var at = "", around: Set<String> = []
        for folder in name.split(separator: "/").dropLast() {
            at = at.isEmpty ? String(folder) : at + "/" + folder
            around.insert(at)
        }
        if !around.isSubset(of: unfolded) { unfolded.formUnion(around) }
    }
    @Published var open: Doc? {
        didSet {
            if oldValue?.name != open?.name {
                found = [:]; checked = [:]; editing = []
                // What was there when it was opened is not read by itself: only what is written now.
                read = Set(open?.blocks.map(\.text) ?? [])
            } else if unread {
                readSoon()
            }
            Task { await check() }
        }
    }
    @Published var selected: Int?
    @Published var ordering = false
    /// The part the caret is in, if any.
    @Published var writing: Int?
    /// What the checker found in each part, and the words of the part it was found in.
    @Published var found: [Int: [Found]] = [:]
    private var checked: [Int: String] = [:]
    private var checking = false, again = false
    /// Words the writer said to keep as they are, for as long as the window is open.
    private var mine: Set<String> = []
    /// What the editor suggested and the writer has not yet answered.
    @Published private var editing: [Edit] = []
    @Published var reading = false
    /// Which model suggests, and where it is. None, and nothing is suggested or sent.
    @Published var model: String?
    @Published var choosing = false
    /// The parts the editor has read, as they read then.
    private var read: Set<String> = []
    private var readAt = Date.distantPast
    private var pauses = 0
    /// Suggestions the writer turned down.
    private var refused: Set<String> = []
    private var looks = 0
    /// The part to bring into view.
    @Published var showing: Int?
    /// What is being typed in a part and is not yet kept: the document, the part, the words.
    var typed: (name: String, block: Block, text: String)?
    /// What was last sent for a part and is not yet answered. One is sent at a time.
    private var sent: [Int: String] = [:]
    private var sending: Task<Void, Never>?
    @Published var adding = ""
    /// Where a new paragraph is being typed: after this part, or -1 for the top of an empty page.
    @Published var fresh: Int?
    private var landing = false
    @Published var naming = ""
    @Published var palette = false
    /// Asking which other computer to keep this folder the same as, and the one it is.
    @Published var pairing = false
    @Published var server: String?
    /// More notes than this in a folder, and Erle asks before they go to another computer.
    static let loads = 500
    @Published var said: String?
    @Published var listening = false
    @Published var folder: URL?

    private var service: Service?
    private var child: Process?
    private var seen: UInt64?
    private var recorder: AVAudioRecorder?
    private var follow: Timer?

    func start() {
        if let kept = UserDefaults.standard.string(forKey: "folder"), FileManager.default.fileExists(atPath: kept) {
            folder = URL(fileURLWithPath: kept)
        }
        server = Settings.read()["ERLE_SERVER"]
        guard folder != nil else { return }
        Task { await serve() }
    }

    func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.prompt = "Choose"
        guard panel.runModal() == .OK, let chosen = panel.url else { return }
        // A folder with loads of notes, and another computer they would all go to: ask first.
        if let server, let notes = Desk.notes(in: chosen), notes > Desk.loads {
            let ask = NSAlert()
            ask.messageText = "\(notes.formatted()) notes in \(chosen.lastPathComponent)"
            ask.informativeText = "They all go to \(server) as well."
            ask.addButton(withTitle: "Use it")
            ask.addButton(withTitle: "Cancel")
            guard ask.runModal() == .alertFirstButtonReturn else { return }
        }
        Task {
            await flush(leaving: true)
            UserDefaults.standard.set(chosen.path, forKey: "folder")
            folder = chosen
            open = nil
            await restart()
        }
    }

    /// Start the service again, when the one before has let go of its port.
    private func restart() async {
        if let old = child {
            child = nil
            old.terminate()
            while old.isRunning { try? await Task.sleep(nanoseconds: 50_000_000) }
        }
        await serve()
    }

    /// How many notes are in a folder and the folders in it. Hidden ones are not counted.
    static func notes(in folder: URL) -> Int? {
        guard let all = FileManager.default.enumerator(at: folder, includingPropertiesForKeys: nil, options: [.skipsHiddenFiles, .skipsPackageDescendants]) else { return nil }
        var count = 0
        for case let file as URL in all where file.pathExtension == "md" { count += 1 }
        return count
    }

    /// How many notes are here and on the other computer, before the two folders become one.
    func counts(_ address: String, _ key: String) async throws -> (here: Int, there: Int) {
        guard let service else { throw Trouble(why: "Erle's service is not running") }
        let said = try JSONSerialization.jsonObject(with: try await service.ask("/follow/ask", ["server": address, "key": key])) as? [String: Any]
        return ((said?["here"] as? Int) ?? 0, (said?["there"] as? Int) ?? 0)
    }

    /// Keep this folder the same as that computer's from now on, or with nothing, as no other.
    func follow(_ address: String?, _ key: String?) async {
        Settings.set("ERLE_SERVER", address)
        Settings.set("ERLE_SERVER_KEY", address == nil ? nil : key)
        var body: [String: Any] = [:]
        if let address, let key { body = ["server": address, "key": key] }
        _ = try? await service?.ask("/follow/set", body)
        server = address
        await whoReads()
    }

    /// Start the service beside the app, with its own key and this folder, and wait for it.
    private func serve() async {
        guard let folder, let program = Bundle.main.executableURL?.deletingLastPathComponent().appendingPathComponent("erle-service") else { return }
        guard let key = Settings.key(service: program) else { return tell("Erle's service could not be set up") }
        let port = Int(Settings.read()["ERLE_PORT"] ?? "") ?? 8439
        let service = Service(port: port, key: key)
        self.service = service
        if (try? await service.ask("/docs")) == nil {
            let run = Process()
            run.executableURL = program
            var around = ProcessInfo.processInfo.environment
            // Everything in the settings file, as the service has it on Linux.
            for (name, value) in Settings.read() { around[name] = value }
            around["ERLE_KEY"] = key
            around["ERLE_PORT"] = String(port)
            around["ERLE_FOLDER"] = folder.path
            run.environment = around
            run.standardOutput = FileHandle.nullDevice
            run.standardError = FileHandle.nullDevice
            guard (try? run.run()) != nil else { return tell("Erle's service could not be started") }
            child = run
            for _ in 0..<40 {
                try? await Task.sleep(nanoseconds: 250_000_000)
                if (try? await service.ask("/docs")) != nil { break }
                if !run.isRunning { return }
            }
        }
        await list()
        await whoReads()
        // What was changed last is what is being worked on.
        if open == nil, let first = documents.max(by: { (changed[$0] ?? 0) < (changed[$1] ?? 0) }) {
            await show(first)
        }
        follow?.invalidate()
        follow = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            Task { @MainActor in await self?.look() }
        }
    }

    func stop() {
        child?.terminate()
    }

    func tell(_ words: String) {
        said = words
        Task {
            try? await Task.sleep(nanoseconds: 4_000_000_000)
            if said == words { said = nil }
        }
    }

    private func listing() async -> Listing? {
        guard let service, let data = try? await service.ask("/docs") else { return nil }
        return try? JSONDecoder().decode(Listing.self, from: data)
    }

    func list() async {
        if let listing = await listing() { took(listing) }
    }

    private func took(_ listing: Listing) {
        let now = listing.changed ?? [:]
        guard listing.documents != documents || now != changed else { return }
        changed = now
        documents = listing.documents
    }

    /// Show a change made elsewhere: on the phone, in Obsidian, by an assistant. Not while a
    /// part is being written here.
    private func look() async {
        // The server may have been given a model, or another one, since.
        looks += 1
        if looks % 15 == 0 { Task { await whoReads() } }
        guard writing == nil, fresh == nil, let listing = await listing() else { return }
        took(listing)
        guard let name = open?.name else { return }
        guard let now = listing.changed?[name] else {
            open = nil
            return
        }
        if now != seen { await show(name, keep: true) }
    }

    func show(_ name: String, keep: Bool = false) async {
        guard let service else { return }
        if !keep { await flush(leaving: true) }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc", ["name": name]))
            if doc != open { open = doc }
            if !keep { selected = nil; fresh = doc.blocks.isEmpty ? -1 : nil; unfold(name) }
            seen = await listing()?.changed?[name]
        } catch {
            tell((error as? Trouble)?.why ?? "It could not be read")
        }
    }

    /// One change, asked of the service. `was` is what the part read when it was seen here,
    /// so that nothing changed elsewhere is written over.
    func change(_ change: [String: Any], in document: String? = nil, was: String? = nil, then: Int? = nil) async {
        guard let service, let name = document ?? open?.name else { return }
        var body: [String: Any] = ["name": name, "change": change]
        if let was { body["was"] = was }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/change", body))
            // Another document may have been opened meanwhile. This one is written all the same.
            guard open?.name == name else { return }
            open = doc
            if doc.beside == true { tell("That part had changed. Yours is beside it") }
            if let then { selected = then }
            seen = await listing()?.changed?[name]
        } catch {
            tell((error as? Trouble)?.why ?? "It could not be changed")
            if open?.name == name { await show(name, keep: true) }
        }
    }

    var part: Block? { open?.blocks.first { $0.id == selected } }

    static func words(_ text: String, _ from: Int, _ to: Int) -> String {
        let all = Array(text.unicodeScalars)
        guard from >= 0, from <= to, to <= all.count else { return "" }
        var out = String.UnicodeScalarView()
        out.append(contentsOf: all[from..<to])
        return String(out)
    }

    /// Check every part that reads otherwise than when it was last checked.
    private func check() async {
        guard !checking else { again = true; return }
        checking = true
        defer { checking = false }
        repeat {
            again = false
            guard let service, let doc = open else { return }
            for block in doc.blocks where checked[block.id] != block.text {
                let all = await service.check(block.text)
                guard open?.name == doc.name else { break }
                checked[block.id] = block.text
                let shown = all.filter { !mine.contains(Desk.words(block.text, $0.start, $0.end)) && !Desk.words(block.text, $0.start, $0.end).isEmpty }
                if found[block.id] != shown { found[block.id] = shown.isEmpty ? nil : shown }
            }
            let here = Set(open?.blocks.map(\.id) ?? [])
            for id in found.keys where !here.contains(id) { found[id] = nil }
        } while again
    }

    /// The first of the editor's suggestions still about words that stand, or the first thing
    /// found in the part the caret is in. One at a time.
    var offer: Offer? {
        // The part being written in comes first, so that the line is about what is looked at.
        let standing = editing.compactMap { edit -> Offer? in
            guard let block = self.open?.blocks.first(where: { $0.id == edit.block }), block.text == edit.text else { return nil }
            return Offer(block: block, found: edit.found, was: Desk.words(edit.text, edit.found.start, edit.found.end), edited: true)
        }
        if let here = standing.first(where: { $0.block.id == self.writing }) { return here }
        if let id = writing, let block = open?.blocks.first(where: { $0.id == id }), checked[id] == block.text, let first = found[id]?.first {
            return Offer(block: block, found: first, was: Desk.words(block.text, first.start, first.end))
        }
        return standing.first
    }

    /// Bring what is offered into view.
    func reveal() {
        guard let id = offer?.block.id else { return }
        showing = nil
        DispatchQueue.main.async { self.showing = id }
    }

    /// What to mark in a part: what was found, and the editor's suggestion while it is offered.
    func marks(_ block: Block) -> [Found] {
        let all = found[block.id] ?? []
        guard let offer, offer.edited, offer.block.id == block.id else { return all }
        let apart = all.filter { $0.end <= offer.found.start || $0.start >= offer.found.end }
        return (apart + [offer.found]).sorted { $0.start < $1.start }
    }

    func take(_ fix: String) {
        guard let offer else { return }
        if offer.edited {
            Task { await accept(offer, fix) }
            return
        }
        let text = Desk.words(offer.block.text, 0, offer.found.start) + fix + Desk.words(offer.block.text, offer.found.end, offer.block.text.unicodeScalars.count)
        Task { await change(["rework": ["id": offer.block.id, "text": text, "kind": "by hand"]], was: offer.block.text) }
    }

    /// The editor's words go in, and are marked as the editor's. Its other suggestions about the
    /// same part are about the part as it reads now.
    private func accept(_ offer: Offer, _ fix: String) async {
        guard let service, let name = open?.name else { return }
        let body: [String: Any] = ["name": name, "block": offer.block.id, "start": offer.found.start, "end": offer.found.end, "was": offer.was, "offer": fix]
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/accept", body))
            guard open?.name == name else { return }
            let now = doc.blocks.first { $0.id == offer.block.id }?.text ?? ""
            let by = now.unicodeScalars.count - offer.block.text.unicodeScalars.count
            editing = editing.compactMap { edit in
                guard edit.block == offer.block.id, edit.text == offer.block.text else { return edit }
                if edit.found.start < offer.found.end && edit.found.end > offer.found.start || edit.found == offer.found { return nil }
                let on = edit.found.start >= offer.found.end ? by : 0
                return Edit(block: edit.block, text: now, found: edit.found.moved(on))
            }
            read.insert(now)
            open = doc
            if self.offer?.edited == true { reveal() }
            seen = await listing()?.changed?[name]
        } catch {
            tell((error as? Trouble)?.why ?? "It could not be changed")
            await show(name, keep: true)
        }
    }

    /// Whether something has been written that the editor has not read.
    private var unread: Bool {
        open?.blocks.contains { $0.level == 0 && !read.contains($0.text) } ?? false
    }

    /// Read what was written once the writing has paused, and not more than three times a minute.
    private func readSoon() {
        pauses += 1
        let mine = pauses
        Task {
            let wait = max(4, 20 - Date().timeIntervalSince(readAt))
            try? await Task.sleep(nanoseconds: UInt64(wait * 1_000_000_000))
            if mine == pauses, unread { await suggest(asked: false) }
        }
    }

    /// Have the editor read the document. What it suggests is offered one at a time, on the same
    /// line as what the checker finds. By itself it says nothing when it has nothing to say.
    func suggest(asked: Bool) async {
        guard let name = open?.name, !reading else { return }
        if asked { await flush(leaving: false) }
        guard model != nil else {
            if asked { choosing = true }
            return
        }
        guard let service, let doc = open, doc.name == name else { return }
        reading = true
        readAt = Date()
        // Also when it fails: it is tried again when something more is written.
        read.formUnion(doc.blocks.map(\.text))
        do {
            struct Read: Decodable { let suggestions: [Suggestion] }
            let all = try JSONDecoder().decode(Read.self, from: try await service.ask("/doc/edit", ["name": name])).suggestions
            if open?.name == name { offered(all, about: doc) }
            if asked { editing.isEmpty ? tell("Nothing to suggest") : reveal() }
        } catch {
            if asked { tell((error as? Trouble)?.why ?? "The editor did not answer") }
        }
        reading = false
        if unread { readSoon() }
    }

    /// Put these after the ones that are not yet answered, so that what is on offer stays.
    private func offered(_ all: [Suggestion], about doc: Doc) {
        let now = open?.blocks ?? []
        editing.removeAll { edit in !now.contains { $0.id == edit.block && $0.text == edit.text } }
        for one in all {
            guard let text = doc.blocks.first(where: { $0.id == one.block })?.text else { continue }
            let edit = Edit(block: one.block, text: text, found: Found(start: one.start, end: one.end, kind: one.sort, why: one.why, offers: one.offers))
            let over = editing.contains { $0.block == edit.block && $0.text == text && $0.found.start < one.end && one.start < $0.found.end }
            if !over, !refused.contains(Desk.words(text, one.start, one.end) + "\n" + one.offers.joined(separator: "\n")) { editing.append(edit) }
        }
    }

    /// Ask which model reads: this computer's, or the server's.
    func whoReads() async {
        struct About: Decodable { let model: String; let at: String }
        struct Who: Decodable { let editor: About? }
        guard let service, let said = try? await service.ask("/editor") else { return }
        let who = (try? JSONDecoder().decode(Who.self, from: said))?.editor
        let now = who.map { "\($0.model) on \($0.at)" }
        if now != model { model = now }
    }

    /// Have this model read from now on. It is asked to read a line first, so that what is
    /// written down is known to work.
    func use(_ address: String, _ name: String, _ key: String) async throws {
        guard let service else { throw Trouble(why: "Erle's service is not running") }
        _ = try await service.ask("/editor/ask", ["address": address, "model": name, "key": key])
        await readBy([address, name, key])
        choosing = false
        await suggest(asked: true)
    }

    /// Write down which model reads, or that none does, and start the service with it.
    func readBy(_ chosen: [String]?) async {
        Settings.set("ERLE_EDITOR", nil)
        for (at, name) in ["ERLE_EDITOR_URL", "ERLE_EDITOR_MODEL", "ERLE_EDITOR_KEY"].enumerated() {
            Settings.set(name, chosen.flatMap { $0[at].isEmpty ? nil : $0[at] })
        }
        if chosen == nil { editing = [] }
        if child == nil { tell("Start Erle's service again") } else { await restart() }
        await whoReads()
    }

    func keep() {
        guard let offer else { return }
        if offer.edited {
            refused.insert(offer.was + "\n" + offer.found.offers.joined(separator: "\n"))
            editing.removeAll { $0.block == offer.block.id && $0.found == offer.found }
            if self.offer?.edited == true { reveal() }
            return
        }
        mine.insert(offer.was)
        for (id, all) in found {
            guard let text = checked[id] else { continue }
            let left = all.filter { Desk.words(text, $0.start, $0.end) != offer.was }
            found[id] = left.isEmpty ? nil : left
        }
    }

    func go(_ by: Int) {
        guard let blocks = open?.blocks, !blocks.isEmpty else { return }
        let at = blocks.firstIndex { $0.id == selected }.map { min(max($0 + by, 0), blocks.count - 1) } ?? (by > 0 ? 0 : blocks.count - 1)
        selected = blocks[at].id
    }

    /// The document `by` places on in the list.
    private func step(_ by: Int) async {
        let all = Desk.rows(documents, changed, nil).filter { $0.count == nil }
        guard let name = open?.name, let at = all.firstIndex(where: { $0.id == name }), all.indices.contains(at + by) else { return }
        await show(all[at + by].id)
    }

    func run(_ act: Act) {
        Task { await perform(act) }
    }

    private func perform(_ act: Act) async {
        switch act {
        case .speak: await speak()
        case .order: ordering.toggle()
        case .editor: await suggest(asked: true)
        case .model:
            try? await Task.sleep(nanoseconds: 400_000_000)
            choosing = true
        case .next: await step(1)
        case .previous: await step(-1)
        case .new: break
        case .folder: choose()
        case .follow:
            // After the actions have gone away: two sheets cannot stand at once.
            try? await Task.sleep(nanoseconds: 400_000_000)
            pairing = true
        case .accept:
            guard let first = offer?.found.offers.first else { return tell("Nothing is offered") }
            take(first)
        case .keepMine:
            guard offer != nil else { return tell("Nothing is offered") }
            keep()
        case .undo, .redo:
            await flush(leaving: false)
            let what = act == .undo ? "undo" : "redo"
            await change([what: [String: Any]()])
        case .moveUp, .moveDown:
            guard let blocks = open?.blocks, let part, let at = blocks.firstIndex(of: part) else { return tell("Select a part first") }
            // After the one before the one before it, or after the next.
            let after: Any
            if act == .moveUp {
                guard at > 0 else { return }
                after = at >= 2 ? blocks[at - 2].id : NSNull()
            } else {
                guard at + 1 < blocks.count else { return }
                after = blocks[at + 1].id
            }
            await change(["move": ["id": part.id, "after": after]], was: part.text, then: part.id)
        case .heading:
            guard let part else { return tell("Select a part first") }
            await change(["promote": ["id": part.id, "level": (part.level + 1) % 4]], was: part.text, then: part.id)
        case .cut:
            guard let part else { return tell("Select a part first") }
            await change(["cut": ["id": part.id]], was: part.text)
        }
    }

    /// The page is the field: what was typed in a part is kept when the typing pauses or the
    /// caret leaves it, in the document it was typed in. One at a time, in order: words typed
    /// before the last ones are answered are about those, and not about what stood before them.
    func rewrite(_ block: Block, _ words: String, in name: String) {
        typed = nil
        let text = words.trimmingCharacters(in: .whitespacesAndNewlines)
        let was = sent[block.id] ?? block.text
        guard text != was else { return }
        sent[block.id] = text
        let change: [String: Any] = text.isEmpty ? ["cut": ["id": block.id]] : ["rework": ["id": block.id, "text": text, "kind": "by hand"]]
        let before = sending
        sending = Task {
            await before?.value
            await self.change(change, in: name, was: was)
            if self.sent[block.id] == text { self.sent[block.id] = nil }
        }
    }

    /// Keep what is being typed before something else is done. An emptied part is cut only when
    /// the caret leaves it.
    private func flush(leaving: Bool) async {
        if let typed, leaving || !typed.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            rewrite(typed.block, typed.text, in: typed.name)
        }
        await sending?.value
        let new = adding.trimmingCharacters(in: .whitespacesAndNewlines)
        if leaving, !landing, let at = fresh, !new.isEmpty {
            adding = ""
            fresh = nil
            let after: Any = at >= 0 ? at : NSNull()
            await change(["add": ["after": after, "level": 0, "text": new, "kind": "by hand"]])
        }
    }

    /// Keep the new paragraph. `stay`: Return was pressed, so the caret goes on to the next one.
    func add(from: Int, stay: Bool) {
        // A field that has been left behind by the caret has no say any more.
        guard !landing, let at = fresh, at == from else { return }
        let text = adding.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            if open?.blocks.isEmpty != true { fresh = nil }
            return
        }
        adding = ""
        landing = true
        let after: Any = at >= 0 ? at : NSNull()
        Task {
            await change(["add": ["after": after, "level": 0, "text": text, "kind": "by hand"]])
            let blocks = open?.blocks ?? []
            let made = blocks.firstIndex { $0.id == at }.map { $0 + 1 } ?? 0
            fresh = stay && made < blocks.count ? blocks[made].id : nil
            landing = false
        }
    }

    func create() {
        let name = naming.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty, let service else { return }
        naming = ""
        Task {
            do {
                _ = try await service.ask("/doc/new", ["name": name])
                await list()
                await show(name)
            } catch {
                tell((error as? Trouble)?.why ?? "It could not be made")
            }
        }
    }

    /// Press once and talk; press again and it is written into the document, after the
    /// selected part.
    private func speak() async {
        guard let service, let name = open?.name else { return }
        let wav = FileManager.default.temporaryDirectory.appendingPathComponent("erle-say.wav")
        if let recorder {
            recorder.stop()
            self.recorder = nil
            listening = false
            defer { try? FileManager.default.removeItem(at: wav) }
            guard let heard = try? Data(contentsOf: wav) else { return tell("Nothing was heard") }
            let after = selected.map { "&after=\($0)" } ?? ""
            do {
                open = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/say?name=\(Service.percent(name))\(after)", recording: heard))
            } catch {
                tell((error as? Trouble)?.why ?? "Nothing was heard")
            }
            return
        }
        guard await AVCaptureDevice.requestAccess(for: .audio) else { return tell("The microphone is not allowed") }
        let how: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 16000, AVNumberOfChannelsKey: 1, AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false]
        guard let started = try? AVAudioRecorder(url: wav, settings: how), started.record() else { return tell("The microphone could not be opened") }
        recorder = started
        listening = true
    }
}
