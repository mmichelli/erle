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
    case rewrite = "Part: Write it again"
    case cut = "Part: Cut"
    case undo = "Undo Erle's last change"
    case new = "New document"
    case folder = "Choose the folder your notes are in"
    var id: String { rawValue }
    var keys: String {
        switch self {
        case .speak: return "⇧⌘Space"
        case .order: return "⇧⌘O"
        case .moveUp: return "⌥↑"
        case .moveDown: return "⌥↓"
        case .heading: return "⇧⌘H"
        case .rewrite: return "⌘R"
        case .cut: return "⇧⌘K"
        case .undo: return "⌘Z"
        case .new: return "⌘N"
        case .folder: return ""
        }
    }
}

@MainActor
final class Desk: ObservableObject {
    @Published var documents: [String] = []
    @Published var open: Doc?
    @Published var selected: Int?
    @Published var ordering = false
    @Published var rewriting: Int?
    @Published var draft = ""
    @Published var adding = ""
    @Published var naming = ""
    @Published var palette = false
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
        UserDefaults.standard.set(chosen.path, forKey: "folder")
        folder = chosen
        child?.terminate()
        child = nil
        open = nil
        Task { await serve() }
    }

    /// Start the service beside the app, with its own key and this folder, and wait for it.
    private func serve() async {
        guard let folder, let program = Bundle.main.executableURL?.deletingLastPathComponent().appendingPathComponent("erle") else { return }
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
        guard rewriting == nil, let listing = await listing() else { return }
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
            if !keep { selected = nil; rewriting = nil }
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
        case .rewrite:
            guard let part else { return tell("Select a part first") }
            draft = part.text
            rewriting = part.id
        }
    }

    func keep() {
        guard let id = rewriting, let was = open?.blocks.first(where: { $0.id == id })?.text else { return }
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        rewriting = nil
        Task { await change(["rework": ["id": id, "text": text, "kind": "by hand"]], was: was, then: id) }
    }

    func add() {
        let text = adding.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        adding = ""
        let after: Any = open?.blocks.last?.id ?? NSNull()
        Task { await change(["add": ["after": after, "level": 0, "text": text, "kind": "by hand"]]) }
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
