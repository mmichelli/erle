// What the window knows, and everything it can do. Each thing is asked of the service.
import SwiftUI
import AppKit
import AVFoundation

enum Act: String, CaseIterable, Identifiable {
    case speak = "Document: Speak into it, or stop"
    case order = "Document: Order it, each part on one line, or read it again"
    case moveUp = "Part: Move up"
    case moveDown = "Part: Move down"
    case heading = "Part: Heading, a level deeper, or text again"
    case cut = "Part: Cut"
    case accept = "Finding: Take the first offer"
    case keepMine = "Finding: Keep mine"
    case undo = "Undo Erle's last change"
    case new = "New document"
    case folder = "Choose the folder your notes are in"
    case follow = "Keep this folder the same as another computer's"
    var id: String { rawValue }
    var keys: String {
        switch self {
        case .speak: return "⇧⌘Space"
        case .order: return "⇧⌘O"
        case .moveUp: return "⌥↑"
        case .moveDown: return "⌥↓"
        case .heading: return "⇧⌘H"
        case .cut: return "⇧⌘K"
        case .accept: return "⌘."
        case .keepMine: return "⇧⌘."
        case .undo: return "⌘Z"
        case .new: return "⌘N"
        case .folder, .follow: return ""
        }
    }
}

/// What is offered now: the part, what was found in it, and the words it is about.
struct Offer: Equatable {
    let block: Block
    let found: Found
    let was: String
}

@MainActor
final class Desk: ObservableObject {
    @Published var documents: [String] = []
    @Published var open: Doc? {
        didSet {
            if oldValue?.name != open?.name { found = [:]; checked = [:] }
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
        UserDefaults.standard.set(chosen.path, forKey: "folder")
        folder = chosen
        child?.terminate()
        child = nil
        open = nil
        Task { await serve() }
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
            around["ERLE_KEY"] = key
            around["ERLE_PORT"] = String(port)
            around["ERLE_FOLDER"] = folder.path
            around["ERLE_SERVER"] = Settings.read()["ERLE_SERVER"]
            around["ERLE_SERVER_KEY"] = Settings.read()["ERLE_SERVER_KEY"]
            run.environment = around
            run.standardOutput = FileHandle.nullDevice
            run.standardError = FileHandle.nullDevice
            guard (try? run.run()) != nil else { return tell("Erle's service could not be started") }
            child = run
            for _ in 0..<40 {
                try? await Task.sleep(nanoseconds: 250_000_000)
                if (try? await service.ask("/docs")) != nil { break }
            }
        }
        await list()
        if open == nil, let first = documents.first {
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
        if let listing = await listing() {
            documents = listing.documents
        }
    }

    /// Show a change made elsewhere: on the phone, in Obsidian, by an assistant. Not while a
    /// part is being written here.
    private func look() async {
        guard writing == nil, fresh == nil, let listing = await listing() else { return }
        if listing.documents != documents { documents = listing.documents }
        guard let name = open?.name else { return }
        guard let now = listing.changed?[name] else {
            open = nil
            return
        }
        if now != seen { await show(name, keep: true) }
    }

    func show(_ name: String, keep: Bool = false) async {
        guard let service else { return }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc", ["name": name]))
            if doc != open { open = doc }
            if !keep { selected = nil; fresh = doc.blocks.isEmpty ? -1 : nil }
            seen = await listing()?.changed?[name]
        } catch {
            tell((error as? Trouble)?.why ?? "It could not be read")
        }
    }

    /// One change, asked of the service. `was` is what the part read when it was seen here,
    /// so that nothing changed elsewhere is written over.
    func change(_ change: [String: Any], was: String? = nil, then: Int? = nil) async {
        guard let service, let name = open?.name else { return }
        var body: [String: Any] = ["name": name, "change": change]
        if let was { body["was"] = was }
        do {
            let doc = try JSONDecoder().decode(Doc.self, from: try await service.ask("/doc/change", body))
            open = doc
            if doc.beside == true { tell("That part had changed. Yours is beside it") }
            if let then { selected = then }
            seen = await listing()?.changed?[name]
        } catch {
            tell((error as? Trouble)?.why ?? "It could not be changed")
            await show(name, keep: true)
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

    /// The first thing found in the part the caret is in. One at a time.
    var offer: Offer? {
        guard let id = writing, let block = open?.blocks.first(where: { $0.id == id }), checked[id] == block.text, let first = found[id]?.first else { return nil }
        return Offer(block: block, found: first, was: Desk.words(block.text, first.start, first.end))
    }

    func take(_ fix: String) {
        guard let offer else { return }
        let text = Desk.words(offer.block.text, 0, offer.found.start) + fix + Desk.words(offer.block.text, offer.found.end, offer.block.text.unicodeScalars.count)
        Task { await change(["rework": ["id": offer.block.id, "text": text, "kind": "by hand"]], was: offer.block.text) }
    }

    func keep() {
        guard let offer else { return }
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

    func run(_ act: Act) {
        Task { await perform(act) }
    }

    private func perform(_ act: Act) async {
        switch act {
        case .speak: await speak()
        case .order: ordering.toggle()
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
        case .undo: await change(["undo": [String: Any]()])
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

    /// The page is the field: what was typed in a part is kept when the caret leaves it.
    func rewrite(_ block: Block, _ typed: String) {
        let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard text != block.text else { return }
        let change: [String: Any] = text.isEmpty ? ["cut": ["id": block.id]] : ["rework": ["id": block.id, "text": text, "kind": "by hand"]]
        Task { await self.change(change, was: block.text) }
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
