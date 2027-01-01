// What the window knows, and everything it can do. Each thing is asked of the service.
import SwiftUI
import AppKit
import AVFoundation

enum Act: String, CaseIterable, Identifiable {
    case speak = "Document: Start or stop speaking"
    case order = "Document: Start or stop reordering"
    case editor = "Document: Suggest changes"
    case ask = "Document: Ask for a change"
    case moveUp = "Paragraph: Move up"
    case moveDown = "Paragraph: Move down"
    case heading = "Paragraph: Change heading level"
    case cut = "Paragraph: Cut"
    case others = "Word: Other words"
    case who = "Sentence: Say who did it"
    case learnt = "Document: Worth remembering"
    case accept = "Suggestion: Accept"
    case dismiss = "Suggestion: Dismiss"
    case undo = "Undo"
    case redo = "Redo"
    case next = "Go: Next document"
    case previous = "Go: Previous document"
    case new = "New document"
    case folder = "Erle: Choose your notes folder"
    case follow = "Erle: Sync with another computer"
    case model = "Erle: Choose an AI editor"
    var id: String { rawValue }
    var keys: String {
        switch self {
        case .speak: return "⇧⌘Space"
        case .order: return "⇧⌘O"
        case .editor: return "⇧⌘E"
        case .ask: return "⌘I"
        case .moveUp: return "⌥↑"
        case .moveDown: return "⌥↓"
        case .heading: return "⇧⌘H"
        case .cut: return "⇧⌘K"
        case .others: return "⇧⌘R"
        case .accept: return "⌘."
        case .dismiss: return "⇧⌘."
        case .undo: return "⌘Z"
        case .redo: return "⇧⌘Z"
        case .next: return "⇧⌘]"
        case .previous: return "⇧⌘["
        case .new: return "⌘N"
        case .who, .learnt, .folder, .follow, .model: return ""
        }
    }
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
            if let block = panel?.block, !stands(block) { panel = nil }
            if oldValue?.name != open?.name {
                panel = nil
                think { $0.open(open?.blocks ?? []) }
                asking = nil
                // What was there when it was opened is not read by itself: only what is written now.
                read = Set(open?.blocks.map(\.text) ?? [])
            } else {
                think { $0.stand(open?.blocks ?? []) }
                if unread { readSoon() }
            }
            Task { await check() }
            Task { await remember() }
        }
    }
    @Published var selected: Int?
    @Published var ordering = false
    /// The part the caret is in, if any.
    var writing: Int? {
        get { offering.writing }
        set { think { $0.go(newValue) } }
    }
    /// Everything that could be offered, and what of it the window shows.
    private var offering = Offering()
    @Published private(set) var offer: Offer?
    @Published private(set) var found: [Int: [Found]] = [:]
    @Published private(set) var passives: [Int: [Passive]] = [:]
    /// What the writer pressed or selected that is no mistake.
    @Published private(set) var pressed: Pressed?
    /// What is open over the line, if anything.
    @Published var panel: Panel?
    @Published private(set) var learnt = Learnt()
    /// What the line above the bar is about.
    var line: Line? { Line.now(asking: asking != nil, pressed: pressed, offer: offer, lesson: learnt.shown) }
    /// Counts up when the caret moves.
    private var moves = 0
    private var checking = false, again = false
    /// Whether what is left is going to be checked again, and how often that was in vain.
    private var waiting = false, tries = 0
    @Published var reading = false
    /// Which model suggests, and where it is. None, and nothing is suggested or sent.
    @Published var model: String? {
        didSet {
            guard model != oldValue else { return }
            if model == nil { think { $0.forget() } } else if unread { readSoon() }
        }
    }
    @Published var choosing = false { didSet { if choosing { panel = nil } } }
    /// What the writer is about to ask: the words that were selected, or none for all of it.
    @Published var asking: [Place]? { didSet { if asking != nil { panel = nil } } }
    @Published var wish = ""
    /// The parts the editor has read, as they read then.
    private var read: Set<String> = []
    private var readAt = Date.distantPast
    private var pauses = 0
    private var looks = 0
    /// The part to bring into view.
    @Published var showing: Int?
    /// What is being typed in a part and is not yet kept: the document, the part, the words.
    var typed: (name: String, block: Block, text: String)?
    /// What was typed and is not yet written. One is sent at a time.
    @Published private(set) var unsent = Unsent()
    private var sending: Task<Void, Never>?
    /// The service did not answer the last time, and the writer has been told.
    private var away = false
    @Published var adding = ""
    /// Where a new paragraph is being typed: after this part, or -1 for the top of an empty page.
    @Published var fresh: Int?
    private var landing = false
    @Published var naming = ""
    /// Counts up when the name of a new document is to be typed.
    @Published var beginning = 0
    @Published var palette = false { didSet { if palette { panel = nil } } }
    /// Whether the writer has to get the new Erle themselves.
    @Published var stuck = false
    /// Asking which other computer to keep this folder the same as, and the one it is.
    @Published var pairing = false { didSet { if pairing { panel = nil } } }
    @Published var server: String?
    /// More notes than this in a folder, and Erle asks before they go to another computer.
    static let loads = 500
    @Published var said: String?
    @Published var listening = false
    @Published var folder: URL?

    private var service: Service?
    private var child: Process?
    /// When the open document had last changed as it was read. Nothing after a change made here: it is
    /// read once more then, in case somebody else changed it too.
    private var seen: UInt64?
    private var recorder: AVAudioRecorder?
    /// What was said into a document and nobody has answered for yet, and whether it is being sent.
    private var spoken = Spoken()
    private var saying = false
    private var follow: Timer?
    private var updating: Timer?
    /// What the service reads until this app is gone.
    private var held: Pipe?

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
            ask.messageText = "Sync \(notes.formatted()) notes from \(chosen.lastPathComponent)?"
            ask.informativeText = "They'll be copied to \(server) too."
            ask.addButton(withTitle: "Sync")
            ask.addButton(withTitle: "Cancel")
            guard ask.runModal() == .alertFirstButtonReturn else { return }
        }
        Task {
            await flush(leaving: true)
            // What waits belongs in the folder it was typed in.
            guard unsent.next == nil && spoken.all.isEmpty || chosen.path == folder?.path else {
                tell("Erle isn't running on this computer")
                return
            }
            if chosen.path != folder?.path { unsent = Unsent() }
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
        guard let service else { throw Trouble(why: "Erle isn't running on this computer") }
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
        guard let key = Settings.key(service: program) else { return tell("Couldn't set up Erle's service") }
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
            around["ERLE_ATTENDED"] = "1"
            run.environment = around
            let held = Pipe()
            run.standardInput = held
            self.held = held
            run.standardOutput = FileHandle.nullDevice
            run.standardError = FileHandle.nullDevice
            guard (try? run.run()) != nil else { return tell("Couldn't start Erle's service") }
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
        updating?.invalidate()
        updating = Timer.scheduledTimer(withTimeInterval: 60, repeats: true) { [weak self] _ in
            Task { @MainActor in await self?.mayNeedUpdating() }
        }
        follow?.invalidate()
        follow = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            Task { @MainActor in await self?.look() }
        }
    }

    /// The service ends when nobody holds the other end, and puts in a new Erle if there is one.
    func stop() {
        try? held?.fileHandleForWriting.close()
        held = nil
    }

    /// Erle puts in its own new versions. Only where that has not worked for days is there
    /// something to press.
    private func mayNeedUpdating() async {
        struct Now: Decodable { let stuck: Bool }
        guard let said = try? await service?.ask("/update") else { return }
        let now = (try? JSONDecoder().decode(Now.self, from: said))?.stuck ?? false
        if stuck != now { stuck = now }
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
        await deliver()
        guard writing == nil, fresh == nil, unsent.next == nil, let listing = await listing() else { return }
        took(listing)
        guard let name = open?.name else { return }
        guard let now = listing.changed?[name] else {
            // Words that are only here stay on the page.
            if !unsent.holds(name) { open = nil }
            return
        }
        if now != seen { await show(name, keep: true) }
    }

    func show(_ name: String, keep: Bool = false) async {
        guard let service else { return }
        if !keep { await flush(leaving: true) }
        do {
            // The time is taken before the document is read, so what is written in between is seen next time.
            let at = await listing()?.changed?[name]
            let doc = try await fetch(name, service)
            if doc.name != open?.name || doc.blocks != open?.blocks { open = doc }
            if !keep { selected = nil; fresh = doc.blocks.isEmpty ? -1 : nil; unfold(name) }
            seen = at
        } catch {
            tell((error as? Trouble)?.why ?? "Couldn't open that document")
        }
    }

    /// Send what was typed, the oldest first, until all of it is written or the service is away.
    private func deliver() async {
        if sending == nil { sending = Task { await sendAll() } }
        await sending?.value
    }

    private func sendAll() async {
        while !between, let service, let one = unsent.next {
            guard await send(one, to: service) else { break }
        }
        sending = nil
    }

    /// The caret is after a paragraph that waits, with something typed. The field would be another
    /// one once that is written, so it waits until the caret leaves.
    private var between: Bool { (fresh ?? 0) < -1 && !adding.isEmpty }

    /// Send one. False if it did not arrive, or nobody knows whether it did.
    private func send(_ one: Unsent.Change, to service: Service) async -> Bool {
        do {
            let said = try await service.ask("/doc/change?once=\(one.once)", unsent.body(one))
            // With no document in it, it was written before, and only the answer was lost.
            let answer = try? JSONDecoder().decode(Doc.self, from: said)
            let doc: Doc
            if let answer { doc = answer } else { doc = try await fetch(one.name, service) }
            away = false
            let here = open?.name == one.name
            unsent.landed(one, doc.blocks)
            if let at = fresh, let now = unsent.stands[at] { fresh = now }
            // Another document may have been opened meanwhile. This one is written all the same.
            guard here else { return true }
            open = doc
            if doc.beside == true, doc.blocks.count > 1 { tell("That part had changed, so both versions are there") }
            seen = nil
        } catch {
            if let trouble = error as? Trouble, !trouble.answered {
                if !away { tell(trouble.why) }
                away = true
                return false
            }
            away = false
            let now = try? await fetch(one.name, service)
            // Deleted since, or called something else. What was typed is not lost with it: the
            // document is made anew, as it is for what is said.
            if now == nil, !one.text.isEmpty, (try? await service.ask("/doc/new", ["name": one.name])) != nil { return true }
            if unsent.refused(one, now?.blocks) { return true }
            if let now, open?.name == one.name { open = now }
            tell((error as? Trouble)?.why ?? "Couldn't save that change")
        }
        return true
    }

    private func fetch(_ name: String, _ service: Service) async throws -> Doc {
        try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc", ["name": name]))
    }

    /// One change, asked of the service, after all that was typed. `was` is what the part read when
    /// it was seen here, so that nothing changed elsewhere is written over.
    func change(_ change: [String: Any], was: String? = nil, then: Int? = nil) async {
        guard let name = open?.name else { return }
        await deliver()
        guard let service, open?.name == name else { return }
        guard unsent.next == nil else { return tell("Erle isn't running on this computer") }
        var body: [String: Any] = ["name": name, "change": change]
        if let was { body["was"] = was }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/change", body))
            // Another document may have been opened meanwhile. This one is written all the same.
            guard open?.name == name else { return }
            open = doc
            if doc.beside == true { tell("That part had changed, so both versions are there") }
            if let then { selected = then }
            seen = nil
        } catch {
            tell((error as? Trouble)?.why ?? "Couldn't save that change")
            if open?.name == name { await show(name, keep: true) }
        }
    }

    var part: Block? { open?.blocks.first { $0.id == selected } }

    /// Check every part that reads otherwise than when it was last checked, and those the model had
    /// not read then. What could not be checked is tried again at the next pause, or a little later.
    private func check() async {
        guard !checking else { again = true; return }
        checking = true
        defer { checking = false }
        repeat {
            again = false
            guard let service, let doc = open else { return }
            for block in offering.unchecked {
                let before = offering.unread(block)
                guard let all = await service.check(block.text) else { break }
                guard open?.name == doc.name else { break }
                let typed = all.typed ?? true
                think { $0.checked(block, all.found, all.passives ?? [], typed: typed) }
                // The model is still not there, so the others need not be asked about.
                if before, !typed { break }
            }
        } while again
        checkLater()
    }

    /// Check what is left after some seconds, and longer each time it is in vain.
    private func checkLater() {
        guard !offering.unchecked.isEmpty else { return tries = 0 }
        guard !waiting else { return }
        waiting = true
        let wait = Offering.pause(tries)
        tries += 1
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: UInt64(wait * 1_000_000_000))
            self?.waiting = false
            await self?.check()
        }
    }

    /// Whether a part still reads as it did.
    private func stands(_ block: Block) -> Bool { open?.blocks.contains { $0.id == block.id && $0.text == block.text } ?? false }

    /// Something happened that what is offered may depend on.
    private func think(_ happened: (inout Offering) -> Void) {
        happened(&offering)
        if offer != offering.shown { offer = offering.shown }
        if found != offering.found { found = offering.found }
        if passives != offering.passives { passives = offering.passives }
        if pressed != offering.pressed { pressed = offering.pressed }
    }

    /// The field that is typed in: what it reads, and what is selected in it, in characters.
    private var caret: (text: String, start: Int, end: Int)? {
        guard let field = NSApp.keyWindow?.firstResponder as? NSTextView, field.isFieldEditor, let picked = Range(field.selectedRange(), in: field.string) else { return nil }
        let start = field.string[..<picked.lowerBound].unicodeScalars.count
        return (field.string, start, start + field.string[picked].unicodeScalars.count)
    }

    /// The part the caret is in and what is selected there, if the field reads as the part does.
    private var place: (block: Block, start: Int, end: Int)? {
        guard let caret, let block = open?.blocks.first(where: { $0.id == writing }), caret.text == block.text else { return nil }
        return (block, caret.start, caret.end)
    }

    /// The caret moved, or words were selected. A press on a mark asks about it, and a word that is
    /// selected may have others. Typing only puts away what was there.
    func moved(_ field: NSTextView) {
        guard field.isFieldEditor, let window = field.window, window === NSApp.mainWindow else { return }
        moves += 1
        let mine = moves
        var hit = false
        if let event = NSApp.currentEvent, [.leftMouseDown, .leftMouseDragged, .leftMouseUp].contains(event.type), event.window === window {
            hit = field.bounds.contains(field.convert(event.locationInWindow, from: nil))
        }
        guard hit || field.selectedRange().length > 0 else {
            if pressed != nil { think { $0.letGo() } }
            return
        }
        Task {
            // A double click is two presses, and the part learns a little later that the caret is in it.
            try? await Task.sleep(nanoseconds: 200_000_000)
            guard mine == moves else { return }
            guard let (block, start, end) = place else { return think { $0.letGo() } }
            if start == end {
                // Where no marks are drawn there is nothing to press.
                if #available(macOS 15, *) { think { $0.press(block, start) } }
            } else {
                await pick(block, start, end, asked: false)
            }
        }
    }

    /// Look for other words for the one that is selected, or that the caret is in.
    private func pick(_ block: Block, _ start: Int, _ end: Int, asked: Bool) async {
        let mine = moves
        guard let service, let word = Offering.word(block.text, start, end),
              asked || !(found[block.id] ?? []).contains(where: { $0.start < word.end && word.start < $0.end }) else {
            think { $0.letGo() }
            if asked { tell("Click in a word first") }
            return
        }
        let at = Place(block: block.id, start: word.start, end: word.end)
        let senses = await service.others(block.text, at)
        guard mine == moves else { return }
        think { $0.pick(block, at, senses) }
        guard asked else { return }
        if let pressed { panel = .pressed(pressed) } else { tell("No other words for that one") }
    }

    func letGo() { think { $0.letGo() } }

    /// Put other words in a part, if it still reads as it did, and the caret after them.
    private func put(_ new: String, _ start: Int, _ end: Int, in block: Block) async {
        panel = nil
        let name = open?.name
        await flush(leaving: false)
        guard open?.name == name, stands(block), let text = Offering.put(new, start, end, in: block.text) else { return }
        await change(["rework": ["id": block.id, "text": text, "kind": "by hand"]], was: block.text)
        // Once the field shows it. What is typed meanwhile is left alone.
        try? await Task.sleep(nanoseconds: 100_000_000)
        guard writing == block.id, let field = NSApp.mainWindow?.firstResponder as? NSTextView, field.isFieldEditor, field.string == text else { return }
        field.setSelectedRange(NSRange(location: (Offering.words(text, 0, start) + new).utf16.count, length: 0))
    }

    /// The writer chose another word, or a sentence that says who did it.
    func put(_ new: Turned, in block: Block) { Task { await put(new.text, new.start, new.end, in: block) } }
    func put(_ who: Passive.Who, for passive: Passive, in block: Block) { Task { await put(who.text, passive.start, passive.end, in: block) } }

    /// The sentence with the name that was typed as the one who did it.
    func turn(_ passive: Passive, in block: Block, by name: String) async {
        let name = name.trimmingCharacters(in: .whitespaces)
        guard let service, !name.isEmpty, let at = passive.at.first else { return }
        do {
            guard let now = try await service.turn(block.text, at: at, who: name) else { return tell("Couldn't change that sentence") }
            await put(now.text, now.start, now.end, in: block)
        } catch {
            tell((error as? Trouble)?.why ?? "Couldn't change that sentence")
        }
    }

    /// Ask what is worth remembering of the words that were put right and still stand.
    private func remember() async {
        guard let service, let doc = open else { return }
        guard let pairs = learnt.ask(doc.name, doc.blocks) else { return }
        let lessons = await service.learnt(pairs)
        learnt.told(lessons, about: pairs)
    }

    func leaveLesson() { learnt.leave() }

    /// Bring what is offered into view.
    func reveal() {
        guard let id = offer?.block.id else { return }
        showing = nil
        DispatchQueue.main.async { self.showing = id }
    }

    /// What to mark in a part: what was found, and the editor's suggestion while it is offered.
    func marks(_ block: Block) -> [Found] {
        // What waits has not been checked.
        guard unsent.all.isEmpty || open?.blocks.contains(block) == true else { return [] }
        let slips = found[block.id] ?? []
        let all = (slips + Offering.dots(passives[block.id] ?? [], beside: slips)).sorted { $0.start < $1.start }
        guard let offer, offer.edited, let one = offered(block) else { return all }
        let apart = all.filter { $0.end <= one.start || $0.start >= one.end }
        return (apart + [one]).sorted { $0.start < $1.start }
    }

    /// The words of this part that something is offered for.
    func offered(_ block: Block) -> Found? {
        guard let offer else { return nil }
        guard let answer = offer.answer else { return offer.block.id == block.id ? offer.found : nil }
        return answer.marks.first { $0.block == block.id }.map { Found(start: $0.start, end: $0.end, kind: answer.sort, why: answer.why, offers: answer.offers) }
    }

    func take(_ fix: String, of opened: Offer? = nil) {
        guard let offer = opened ?? offer else { return }
        if offer.edited {
            Task { await accept(offer, fix) }
            return
        }
        if offer.found.kind == "spelling", let name = open?.name { learnt.right(offer.was, fix, in: name) }
        Task { await put(fix, offer.found.start, offer.found.end, in: offer.block) }
    }

    /// The editor's words go in, and are marked as the editor's. Its other suggestions about the
    /// same part are about the part as it reads now.
    private func accept(_ offer: Offer, _ fix: String) async {
        guard let service, let name = open?.name else { return }
        var body: [String: Any] = ["name": name, "block": offer.block.id, "start": offer.found.start, "end": offer.found.end, "was": offer.was, "offer": fix]
        if let answer = offer.answer {
            body["from"] = answer.from
            if answer.moves { body["before"] = answer.before ?? NSNull() }
        }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/accept", body))
            guard open?.name == name else { return }
            think { $0.accepted(offer, doc.blocks) }
            // What is new is the editor's own.
            let stood = Set(open?.blocks.map(\.text) ?? [])
            read.formUnion(doc.blocks.map(\.text).filter { !stood.contains($0) })
            open = doc
            if self.offer?.edited == true { reveal() }
            seen = nil
        } catch {
            tell((error as? Trouble)?.why ?? "Couldn't save that change")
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
            // Another document may be open by now, or no model chosen any more.
            if open?.name == name, model != nil { think { $0.suggested(all, about: doc.blocks) } }
            if asked { offering.editing.isEmpty ? tell("No suggestions") : reveal() }
        } catch {
            if asked { tell((error as? Trouble)?.why ?? "The editor didn't answer") }
        }
        reading = false
        if unread { readSoon() }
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
        guard let service else { throw Trouble(why: "Erle isn't running on this computer") }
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
        if chosen == nil { model = nil }
        if child == nil { tell("Restart Erle's service to use it") } else { await restart() }
        await whoReads()
    }

    func keep(_ opened: Offer? = nil) {
        panel = nil
        let edited = offer?.edited == true
        think { $0.keep(opened) }
        if edited, offer?.edited == true { reveal() }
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
        case .ask: await ask()
        case .model:
            try? await Task.sleep(nanoseconds: 400_000_000)
            choosing = true
        case .next: await step(1)
        case .previous: await step(-1)
        case .new:
            // After the actions have gone away, or they keep the keyboard.
            try? await Task.sleep(nanoseconds: 400_000_000)
            beginning += 1
        case .folder: choose()
        case .follow:
            // After the actions have gone away: two sheets cannot stand at once.
            try? await Task.sleep(nanoseconds: 400_000_000)
            pairing = true
        case .others, .who:
            // From the actions the caret comes back a little later.
            if place == nil { try? await Task.sleep(nanoseconds: 400_000_000) }
            guard let (block, start, end) = place else { return tell("Click in a word first") }
            if act == .others { return await pick(block, start, end, asked: true) }
            think { $0.letGo(); $0.who(block, start) }
            if let pressed { panel = .pressed(pressed) } else { tell("Nothing to change in that sentence") }
        case .learnt:
            try? await Task.sleep(nanoseconds: 400_000_000)
            guard !learnt.lessons.isEmpty else { return tell("Nothing yet") }
            panel = .lessons(learnt.lessons)
        case .accept:
            // What is on the line is what is taken.
            switch line {
            case .pressed(.who(let block, let passive)):
                if let first = passive.who.first { put(first, for: passive, in: block) }
                return
            case .pressed(let word):
                panel = .pressed(word)
                return
            default: break
            }
            guard let offer, let first = offer.answer?.moves == true ? "" : offer.found.offers.first else { return tell("There's no suggestion here") }
            take(first)
        case .dismiss:
            if pressed != nil, asking == nil { return letGo() }
            if offer == nil, learnt.shown != nil { return leaveLesson() }
            guard offer != nil else { return tell("There's no suggestion here") }
            keep()
        case .undo, .redo:
            await flush(leaving: false)
            let what = act == .undo ? "undo" : "redo"
            await change([what: [String: Any]()])
        case .moveUp, .moveDown:
            guard let blocks = open?.blocks, let part, let at = blocks.firstIndex(of: part) else { return tell("Click in a paragraph first") }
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
            guard let part else { return tell("Click in a paragraph first") }
            await change(["promote": ["id": part.id, "level": (part.level + 1) % 4]], was: part.text, then: part.id)
        case .cut:
            guard let part else { return tell("Click in a paragraph first") }
            await change(["cut": ["id": part.id]], was: part.text)
        }
    }

    /// The page is the field: what was typed in a part is kept when the typing pauses or the
    /// caret leaves it, in the document it was typed in.
    func rewrite(_ block: Block, _ words: String, in name: String) {
        typed = nil
        let text = words.trimmingCharacters(in: .whitespacesAndNewlines)
        if unsent.rewrite(block.id, block.text, text, in: name) { Task { await deliver() } }
    }

    /// The caret is in a part, and its field reads so.
    func enter(_ block: Block, _ text: String, in name: String) { unsent.enter(block.id, text, in: name) }

    /// The caret has left a part. Gives back how it reads: what was typed in it may stand beside it.
    func leave(_ block: Block, in name: String) -> String? {
        unsent.leave(block.id, in: name)
        guard let open, open.name == name else { return nil }
        return unsent.shown(open).first { $0.id == block.id }?.text
    }

    /// Keep what is being typed before something else is done. An emptied part is cut only when
    /// the caret leaves it.
    private func flush(leaving: Bool) async {
        if let typed, leaving || !typed.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            rewrite(typed.block, typed.text, in: typed.name)
        }
        let new = adding.trimmingCharacters(in: .whitespacesAndNewlines)
        if leaving, !landing, let at = fresh, let name = open?.name, !new.isEmpty {
            adding = ""
            fresh = nil
            _ = unsent.add(new, after: at, in: name)
        }
        await deliver()
    }

    /// Keep the new paragraph. `stay`: Return was pressed, so the caret goes on to the next one.
    func add(from: Int, stay: Bool) {
        // A field that has been left behind by the caret has no say any more.
        guard !landing, let at = fresh, at == from, let name = open?.name else { return }
        let text = adding.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            if open?.blocks.isEmpty != true { fresh = nil }
            return
        }
        adding = ""
        landing = true
        let new = unsent.add(text, after: at, in: name)
        Task {
            await deliver()
            landing = false
            guard open?.name == name else { return }
            fresh = stay ? unsent.stands[new] ?? new : nil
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
                tell((error as? Trouble)?.why ?? "Couldn't create that document")
            }
        }
    }

    /// The writer asks the editor about the words that are selected, or with none, about the page.
    /// What they want is written on the line above the bar, or said.
    private func ask() async {
        if asking != nil { return asking = nil }
        guard open != nil else { return }
        guard model != nil else { return choosing = true }
        var marks: [Place] = []
        if let caret, let writing, caret.start < caret.end {
            let (start, end) = (caret.start, caret.end)
            await flush(leaving: false)
            let long = open?.blocks.first { $0.id == writing }?.text.unicodeScalars.count ?? 0
            if start < min(end, long) { marks = [Place(block: writing, start: start, end: min(end, long))] }
        } else {
            await flush(leaving: false)
        }
        wish = ""
        asking = marks
    }

    /// What the writer wants is sent, and the answers are offered one at a time.
    func send() async {
        if listening { return await speak() } // what is being said is part of it, and is sent when it is heard
        let note = wish.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let service, let doc = open, let marks = asking, !marks.isEmpty || !note.isEmpty else { return }
        asking = nil
        reading = true
        defer { reading = false }
        do {
            struct Answers: Decodable { let suggestions: [Answer] }
            let places = marks.map { ["block": $0.block, "start": $0.start, "end": $0.end] }
            let all = try JSONDecoder().decode(Answers.self, from: try await service.ask("/doc/ask", ["name": doc.name, "marks": places, "note": note])).suggestions
            guard open?.name == doc.name else { return }
            think { $0.answered(all, about: doc.blocks) }
            offer?.answer == nil ? tell("No suggestions") : reveal()
        } catch {
            tell((error as? Trouble)?.why ?? "The editor didn't answer")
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
            let sound = try? Data(contentsOf: wav)
            // At once: the next recording is made in the same file.
            try? FileManager.default.removeItem(at: wav)
            guard let heard = sound else { return tell("Didn't catch that. Try again") }
            if asking != nil {
                // It is about the page, and not in it.
                struct Said: Decodable { let text: String }
                do {
                    let said = try JSONDecoder().decode(Said.self, from: try await service.ask("/transcribe", recording: heard)).text
                    guard asking != nil else { return }
                    guard !said.isEmpty else { return tell("Didn't catch that. Try again") }
                    wish = (wish + " " + said).trimmingCharacters(in: .whitespaces)
                    await send()
                } catch {
                    tell((error as? Trouble)?.why ?? "Didn't catch that. Try again")
                }
                return
            }
            spoken.add(heard, after: selected, in: name)
            await sendSpoken()
            return
        }
        guard await AVCaptureDevice.requestAccess(for: .audio) else { return tell("Erle isn't allowed to use the microphone") }
        let how: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 16000, AVNumberOfChannelsKey: 1, AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false]
        guard let started = try? AVAudioRecorder(url: wav, settings: how), started.record() else { return tell("Couldn't open the microphone") }
        recorder = started
        listening = true
        // One that ends by itself is not shown as listening. What it heard is kept.
        Task { [weak self] in
            while self?.recorder === started, started.isRecording { try? await Task.sleep(for: .seconds(1)) }
            if self?.recorder === started { await self?.speak() }
        }
    }

    /// Send what was said, the oldest first, again and again until the service answers.
    private func sendSpoken() async {
        guard !saying else { return }
        saying = true
        defer { saying = false }
        struct Later: Decodable { let later: Bool }
        let kept = "Recording saved. Erle will write it up as soon as it can"
        var told = false
        while let service, let one = spoken.all.first {
            do {
                let said = try await service.ask(one.path, recording: one.wav)
                told = false
                let answer = try? JSONDecoder().decode(Doc.self, from: said)
                let new = answer?.blocks.map(\.id).max()
                spoken.answered(new)
                if (try? JSONDecoder().decode(Later.self, from: said)) != nil { tell(kept) }
                guard let doc = answer, open?.name == one.name else { continue }
                // The place moves on, so that what is said next goes after this.
                if selected != nil, new != open?.blocks.map(\.id).max() { selected = new }
                open = doc
            } catch {
                if let trouble = error as? Trouble, !trouble.answered {
                    if !told { tell(kept) }
                    told = true
                    try? await Task.sleep(nanoseconds: 5_000_000_000)
                    continue
                }
                told = false
                spoken.answered(nil)
                tell((error as? Trouble)?.why ?? "Didn't catch that. Try again")
            }
        }
    }
}
