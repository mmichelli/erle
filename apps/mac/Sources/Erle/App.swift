import SwiftUI
import AppKit

@main
struct ErleApp: App {
    @NSApplicationDelegateAdaptor(Quit.self) var quit
    @StateObject private var desk = Desk()

    var body: some Scene {
        WindowGroup("Erle") {
            Window().environmentObject(desk).frame(minWidth: 880, minHeight: 560)
                .onAppear {
                    quit.desk = desk
                    desk.start()
                    NSApp.setActivationPolicy(.regular)
                    NSApp.activate(ignoringOtherApps: true)
                }
        }
        .defaultSize(width: 1120, height: 760)
        .commands {
            CommandGroup(after: .appInfo) {
                if desk.stuck { Button("Update Erle") { NSWorkspace.shared.open(URL(string: "https://erle.michelli.no")!) } }
            }
            CommandGroup(replacing: .newItem) {
                Button("New Document") { desk.run(.new) }.keyboardShortcut("n", modifiers: .command)
                Button("Actions") { desk.palette = true }.keyboardShortcut("p", modifiers: [.command, .shift])
            }
            CommandGroup(replacing: .undoRedo) {
                Button("Undo") { desk.run(.undo) }.keyboardShortcut("z", modifiers: .command)
                Button("Redo") { desk.run(.redo) }.keyboardShortcut("z", modifiers: [.command, .shift])
            }
            CommandMenu("Document") {
                Button("Speak") { desk.run(.speak) }.keyboardShortcut(.space, modifiers: [.command, .shift])
                Button("Order") { desk.run(.order) }.keyboardShortcut("o", modifiers: [.command, .shift])
                Button("Suggest Changes") { desk.run(.editor) }.keyboardShortcut("e", modifiers: [.command, .shift])
                Button("Ask") { desk.run(.ask) }.keyboardShortcut("i", modifiers: .command)
                Divider()
                Button("Move Paragraph Up") { desk.run(.moveUp) }.keyboardShortcut(.upArrow, modifiers: .option)
                Button("Move Paragraph Down") { desk.run(.moveDown) }.keyboardShortcut(.downArrow, modifiers: .option)
                Button("Change Heading Level") { desk.run(.heading) }.keyboardShortcut("h", modifiers: [.command, .shift])
                Button("Cut Paragraph") { desk.run(.cut) }.keyboardShortcut("k", modifiers: [.command, .shift])
                Button("Other Words") { desk.run(.others) }.keyboardShortcut("r", modifiers: [.command, .shift])
                Button("Say Who Did It") { desk.run(.who) }
                Button("Worth Remembering") { desk.run(.learnt) }
                Divider()
                Button("Next Document") { desk.run(.next) }.keyboardShortcut("]", modifiers: [.command, .shift])
                Button("Previous Document") { desk.run(.previous) }.keyboardShortcut("[", modifiers: [.command, .shift])
                Button("Choose an AI Editor…") { desk.choosing = true }
                Button("Sync With Another Computer…") { desk.pairing = true }
                Divider()
                Button("Accept Suggestion") { desk.run(.accept) }.keyboardShortcut(".", modifiers: .command)
                Button("Dismiss Suggestion") { desk.run(.dismiss) }.keyboardShortcut(".", modifiers: [.command, .shift])
            }
        }
    }
}

final class Quit: NSObject, NSApplicationDelegate {
    var desk: Desk?
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated { desk?.stop() }
    }
}

struct Window: View {
    @EnvironmentObject var desk: Desk

    var body: some View {
        HStack(spacing: 0) {
            Sidebar().frame(width: Sys.list)
            Rectangle().fill(Sys.line).frame(width: 1)
            ZStack(alignment: .bottom) {
                Sys.sheet
                if desk.folder == nil {
                    Welcome()
                } else if let doc = desk.open {
                    Page(doc: doc)
                }
                VStack(spacing: Sys.close) {
                    if let said = desk.said {
                        Text(said).font(Sys.aside).foregroundStyle(Sys.ink).padding(.horizontal, Sys.apart).frame(height: Sys.button + 2 * Sys.joined)
                            .background(Capsule().fill(Sys.sheet).shadow(color: .black.opacity(0.16), radius: 12, y: 6))
                            .overlay(Capsule().stroke(Sys.line))
                    }
                    switch desk.line {
                    case .wish: Wish()
                    case .pressed(let one): Asks(pressed: one)
                    case .offer(let offer): Offers(offer: offer)
                    case .lesson(let lesson): Worth(lesson: lesson)
                    case nil: EmptyView()
                    }
                    Bar()
                }
                // One at a time. A press outside or Esc closes it.
                .popover(isPresented: Binding(get: { desk.panel != nil }, set: { if !$0 { desk.panel = nil } }), arrowEdge: .top) {
                    if let panel = desk.panel { Opened(panel: panel).environmentObject(desk) }
                }
                .padding(.bottom, Sys.group)
            }
        }
        .background(Sys.ground)
        .onReceive(NotificationCenter.default.publisher(for: NSTextView.didChangeSelectionNotification)) { note in
            if let field = note.object as? NSTextView { desk.moved(field) }
        }
        .sheet(isPresented: $desk.palette) { Palette() }
        .sheet(isPresented: $desk.pairing) { Pairing() }
        .sheet(isPresented: $desk.choosing) { Choosing() }
    }
}

struct Welcome: View {
    @EnvironmentObject var desk: Desk
    var body: some View {
        VStack(alignment: .leading, spacing: Sys.part) {
            Text("Where are your notes?").font(Sys.display(29)).foregroundStyle(Sys.ink)
            Button("Choose a folder") { desk.choose() }.buttonStyle(Fill())
        }
        .frame(maxWidth: Sys.column, maxHeight: .infinity, alignment: .topLeading)
        .padding(.top, Sys.part)
    }
}

struct Fill: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(Sys.press).foregroundStyle(Sys.sheet).padding(.horizontal, Sys.group).frame(height: Sys.row)
            .background(RoundedRectangle(cornerRadius: 6).fill(Sys.ink)).opacity(configuration.isPressed ? 0.8 : 1)
    }
}

struct Sidebar: View {
    @EnvironmentObject var desk: Desk
    @FocusState private var naming: Bool
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    // One tree: the folders, the documents, and under the open one its headings.
                    ForEach(desk.rows) { row in
                        let here = desk.open?.name == row.id
                        HStack(spacing: Sys.close) {
                            Text(row.name).font(row.count == nil ? Sys.press : Sys.aside).lineLimit(1)
                            Spacer(minLength: 0)
                            if let count = row.count { Text(count.formatted()).font(Sys.aside) }
                        }
                        .foregroundStyle(here ? Sys.sheet : row.count == nil ? Sys.ink : Sys.soft)
                        .padding(.leading, Sys.inside * CGFloat(row.depth + 1)).padding(.trailing, Sys.inside)
                        .frame(maxWidth: .infinity, minHeight: Sys.row, alignment: .leading)
                        .background(RoundedRectangle(cornerRadius: 6).fill(here ? Sys.ink : .clear))
                        .contentShape(Rectangle())
                        .onTapGesture { if row.count == nil { Task { await desk.show(row.id) } } else { desk.fold(row) } }
                        if here, let doc = desk.open {
                            ForEach(doc.blocks.filter { $0.level > 0 }) { heading in
                                Text(heading.text).font(Sys.aside).lineLimit(1).foregroundStyle(Sys.soft)
                                    .padding(.leading, Sys.inside * CGFloat(row.depth + 1 + heading.level)).frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                                    .contentShape(Rectangle())
                                    .onTapGesture { desk.selected = heading.id }
                            }
                        }
                    }
                }
                .padding(Sys.close)
            }
            TextField("New document", text: $desk.naming).textFieldStyle(.plain).font(Sys.aside)
                .padding(.horizontal, Sys.close).frame(height: Sys.row)
                .background(RoundedRectangle(cornerRadius: 6).fill(Sys.line.opacity(0.6)))
                .padding(Sys.close)
                .focused($naming)
                .onSubmit { desk.create() }
                .onChange(of: desk.beginning) { _, _ in naming = true }
        }
        .padding(.top, 28)
        .background(Sys.ground)
    }
}

struct Page: View {
    @EnvironmentObject var desk: Desk
    let doc: Doc
    @FocusState private var writing: Bool

    /// The part that what is on offer would go to stand before, or -1 for last.
    private var goes: Int? {
        guard let answer = desk.offer?.answer, answer.moves, desk.asking == nil else { return nil }
        return answer.before ?? -1
    }

    var body: some View {
        let blocks = desk.unsent.shown(doc)
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text(doc.name).font(Sys.display(29)).foregroundStyle(Sys.ink).padding(.bottom, Sys.close)
                    if desk.fresh == -1 { Fresh(at: -1) }
                    ForEach(blocks) { block in
                        if block.id < -1 {
                            // A new paragraph that waits to be written. It can be read until then.
                            Text(block.text).font(Sys.text).foregroundStyle(Sys.ink).lineSpacing(6)
                                .frame(maxWidth: .infinity, alignment: .leading).padding(.top, Sys.close).padding(.vertical, Sys.joined)
                        } else {
                            Part(name: doc.name, block: block).id(block.id)
                                .overlay(alignment: goes == block.id ? .top : .bottom) {
                                    // Where a part on offer would go to.
                                    if goes == block.id || goes == -1 && block.id == doc.blocks.last?.id { Rectangle().fill(Sys.ink).frame(height: 1) }
                                }
                        }
                        if desk.fresh == block.id { Fresh(at: block.id) }
                    }
                    // Below the text the page is still the page: a click puts the caret there.
                    Color.clear.frame(maxWidth: .infinity, minHeight: 240).contentShape(Rectangle())
                        .onTapGesture { desk.fresh = blocks.last?.id ?? -1 }
                }
                .frame(maxWidth: Sys.column, alignment: .leading)
                .padding(.horizontal, Sys.side + Sys.margin).padding(.top, Sys.part).padding(.bottom, 140)
                .frame(maxWidth: .infinity)
            }
            .onChange(of: desk.selected) { _, now in
                if let now { withAnimation { reader.scrollTo(now, anchor: .center) } }
            }
            .onChange(of: desk.showing) { _, now in
                if let now { withAnimation { reader.scrollTo(now, anchor: .center) } }
            }
        }
    }
}

/// The next paragraph, where the caret is. No box, no hint.
struct Fresh: View {
    @EnvironmentObject var desk: Desk
    let at: Int
    @FocusState private var writing: Bool

    var body: some View {
        TextField("", text: $desk.adding, axis: .vertical).textFieldStyle(.plain).font(Sys.text).foregroundStyle(Sys.ink)
            .lineSpacing(6).focused($writing).padding(.top, Sys.close).padding(.vertical, Sys.joined)
            // Return in the part above gives the caret up, and the Mac hands it to the next field
            // it knows, in the sidebar. Take it here, now and once the Mac has had its turn.
            .onAppear {
                writing = true
                DispatchQueue.main.async { writing = true }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { if desk.fresh == at { writing = true } }
            }
            .onSubmit { desk.add(from: at, stay: true) }
            .onChange(of: writing) { _, now in
                if !now { desk.add(from: at, stay: false) }
            }
    }
}

/// A part of the page. It is always a field: click and type.
struct Part: View {
    @EnvironmentObject var desk: Desk
    /// The document it is in.
    let name: String
    let block: Block
    @State private var text = ""
    @FocusState private var writing: Bool

    /// The field reads as the part does, give or take a space typed after it.
    private var settled: Bool {
        text.hasPrefix(block.text) && text.dropFirst(block.text.count).allSatisfy(\.isWhitespace)
    }

    var body: some View {
        let (face, above) = Sys.face(block.level)
        // Order is the same page with each part cut to one line. The caret is the only mark.
        TextField("", text: $text, axis: .vertical).textFieldStyle(.plain).font(face).foregroundStyle(Sys.ink)
            .lineLimit(desk.ordering ? 1 : 1000)
            .lineSpacing(block.level == 0 ? 6 : 2).focused($writing)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(alignment: .topLeading) {
                // What was found stands under the words as they were checked: not while they
                // are being typed over.
                if #available(macOS 15, *) {
                    let marks = desk.marks(block)
                    if settled, !marks.isEmpty {
                        Marks(text: block.text, found: marks, offered: desk.offered(block))
                            .font(face).lineLimit(desk.ordering ? 1 : 1000).lineSpacing(block.level == 0 ? 6 : 2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(.top, above).padding(.vertical, Sys.joined)
            .onSubmit { desk.fresh = block.id }
        .onAppear { text = block.text }
        .onChange(of: block.text) { old, now in
            // A fix taken while the caret is here shows here; what is being typed is left alone.
            if !writing || text.trimmingCharacters(in: .whitespacesAndNewlines) == old {
                text = now
                if writing { desk.enter(block, now, in: name) }
            }
        }
        .onChange(of: text) { _, now in
            guard writing else { return }
            if settled { desk.typed = nil } else { desk.typed = (name: name, block: block, text: now) }
        }
        // What is typed is kept when the typing pauses, so that it is checked while the caret
        // is still in it. An emptied part is cut only when the caret leaves.
        .task(id: text) {
            try? await Task.sleep(nanoseconds: 900_000_000)
            if !Task.isCancelled, writing, !settled, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { desk.rewrite(block, text, in: name) }
        }
        .onChange(of: writing) { _, now in
            if now {
                desk.writing = block.id
                desk.selected = block.id
                desk.enter(block, block.text, in: name)
            } else {
                if desk.writing == block.id { desk.writing = nil }
                desk.rewrite(block, text, in: name)
                if let now = desk.leave(block, in: name), now != text { text = now }
            }
        }
    }
}

/// Under a word something was found in: a thin wave, whose colour says what kind of slip it is. Thicker for the one on offer.
/// What may be right has grey dashes, and a sentence that could say who did it has dots.
@available(macOS 15, *)
struct Wave: TextAttribute {
    let kind: String
    let offered: Bool
}

@available(macOS 15, *)
struct Waves: TextRenderer {
    var displayPadding: EdgeInsets { EdgeInsets(top: 0, leading: 0, bottom: 6, trailing: 0) }

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            for run in line {
                guard let wave = run[Wave.self] else { continue }
                let box = run.typographicBounds
                let (from, to, y) = (box.rect.minX, box.rect.maxX, box.origin.y + 3.5)
                var path = Path()
                path.move(to: CGPoint(x: from, y: y))
                if wave.kind == "doubt" || wave.kind == "passive" {
                    path.addLine(to: CGPoint(x: to, y: y))
                    let (wide, dots) = (wave.offered ? 2.0 : 1.5, wave.kind == "passive")
                    context.stroke(path, with: .color(Sys.soft), style: StrokeStyle(lineWidth: wide, lineCap: dots ? .round : .butt, dash: dots ? [0, 4] : [4, 3]))
                    continue
                }
                var (x, up) = (from, true)
                while x < to {
                    let next = min(x + 3, to)
                    path.addQuadCurve(to: CGPoint(x: next, y: y), control: CGPoint(x: (x + next) / 2, y: y + (up ? -2.5 : 2.5)))
                    (x, up) = (next, !up)
                }
                context.stroke(path, with: .color(Sys.slip(wave.kind)), lineWidth: wave.offered ? 2 : 1.25)
            }
        }
    }
}

/// The part's words set as the field sets them, drawn as waves only.
@available(macOS 15, *)
struct Marks: View {
    let text: String
    let found: [Found]
    let offered: Found?

    var body: some View {
        marked.textRenderer(Waves()).allowsHitTesting(false).accessibilityHidden(true)
    }

    private var marked: Text {
        var (whole, at) = (Text(verbatim: ""), 0)
        for one in found where one.start >= at {
            whole = whole + Text(verbatim: Offering.words(text, at, one.start))
                + Text(verbatim: Offering.words(text, one.start, one.end)).customAttribute(Wave(kind: one.kind, offered: one == offered))
            at = one.end
        }
        return whole + Text(verbatim: Offering.words(text, at, text.unicodeScalars.count))
    }
}

/// What is offered now, on a line above the bar: why, what could stand there, and a cross to leave the words as they are.
struct Offers: View {
    @EnvironmentObject var desk: Desk
    let offer: Offer

    var body: some View {
        let choices = offer.choices
        HStack(spacing: Sys.apart) {
            Text(offer.found.why.isEmpty ? offer.was : offer.found.why).font(Sys.aside).foregroundStyle(Sys.soft).lineLimit(1).layoutPriority(-1)
                .help(offer.was)
                .onTapGesture { desk.reveal() }
            if offer.answer?.moves == true {
                Button("Move it") { desk.take("") }.buttonStyle(Plain()).fixedSize()
            }
            ForEach(choices, id: \.fix) { choice in
                Button { desk.take(choice.fix) } label: { Lit(word: choice.fix, lit: choice.lit) }.buttonStyle(Plain())
            }
            if offer.which {
                Button("Which one?") { desk.panel = .which(offer) }.buttonStyle(Plain()).fixedSize()
            }
            if offer.found.kind == "doubt" {
                Button("Keep") { desk.keep() }.buttonStyle(Plain()).fixedSize()
            } else {
                Cross { desk.keep() }
            }
        }
        .modifier(Floating())
        .frame(maxWidth: Sys.column + 2 * Sys.margin)
    }
}

/// What the writer wants, written or said, on the line above the bar.
struct Wish: View {
    @EnvironmentObject var desk: Desk
    @FocusState private var typing: Bool

    var body: some View {
        HStack(spacing: Sys.apart) {
            TextField("", text: $desk.wish).textFieldStyle(.plain).font(Sys.aside).foregroundStyle(Sys.ink).focused($typing)
                .accessibilityLabel("What would you like changed?")
                .onSubmit { Task { await desk.send() } }
                .onExitCommand { desk.asking = nil }
            Button("Ask") { Task { await desk.send() } }.buttonStyle(.plain).font(Sys.press).foregroundStyle(Sys.ink).fixedSize()
        }
        .modifier(Floating())
        .frame(maxWidth: Sys.column - 2 * Sys.margin)
        .onAppear { DispatchQueue.main.async { typing = true } }
    }
}

/// Speak, Order and Actions, floating at the bottom of the page, each with its keys.
struct Bar: View {
    @EnvironmentObject var desk: Desk
    var body: some View {
        HStack(spacing: Sys.joined) {
            tool(desk.listening ? "Stop" : "Speak", Act.speak.keys, on: desk.listening) { desk.run(.speak) }
            tool("Order", Act.order.keys, on: desk.ordering) { desk.run(.order) }
            tool("Actions", "⇧⌘P", on: false) { desk.palette = true }
        }
        .padding(Sys.joined)
        .background(Capsule().fill(Sys.sheet).shadow(color: .black.opacity(0.16), radius: 12, y: 6))
        .overlay(Capsule().stroke(Sys.line))
        .disabled(desk.open == nil)
    }

    private func tool(_ name: String, _ keys: String, on: Bool, _ run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack(spacing: Sys.close) {
                Text(name).font(Sys.press).foregroundStyle(on ? Sys.sheet : Sys.ink)
                Text(keys).font(Sys.aside).foregroundStyle(on ? Sys.sheet : Sys.soft)
            }
            .padding(.horizontal, Sys.apart).frame(height: Sys.button)
            .background(Capsule().fill(on ? Sys.ink : .clear))
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}

/// Which other computer this folder is kept the same as: its address and its key. A folder with
/// loads of notes is asked about once, before they all go there.
struct Pairing: View {
    @EnvironmentObject var desk: Desk
    @State private var address = ""
    @State private var key = ""
    @State private var said = ""
    @State private var asking: (here: Int, there: Int)?
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Sys.apart) {
            if let asking {
                Text(question(asking.here, asking.there)).font(Sys.display(21)).foregroundStyle(Sys.ink)
                HStack(spacing: Sys.apart) {
                    Button("Sync") { Task { await connect(sure: true) } }.buttonStyle(Fill()).keyboardShortcut(.defaultAction)
                    Button("Cancel") { desk.pairing = false }.buttonStyle(.plain).font(Sys.press).foregroundStyle(Sys.ink)
                }
            } else {
                TextField("Address", text: $address).textFieldStyle(.plain).font(Sys.text).focused($typing).onSubmit { Task { await connect(sure: false) } }
                Rectangle().fill(Sys.line).frame(height: 1)
                // An invitation says both.
                if !address.hasPrefix("erle:") {
                    SecureField("Key", text: $key).textFieldStyle(.plain).font(Sys.text).onSubmit { Task { await connect(sure: false) } }
                    Rectangle().fill(Sys.line).frame(height: 1)
                }
                if !said.isEmpty { Text(said).font(Sys.aside).foregroundStyle(Sys.soft) }
                HStack(spacing: Sys.apart) {
                    Button("Connect") { Task { await connect(sure: false) } }.buttonStyle(Fill()).disabled(invitation == nil && (address.isEmpty || key.isEmpty))
                    if desk.server != nil {
                        Button("Disconnect") { Task { await desk.follow(nil, nil); desk.pairing = false } }.buttonStyle(.plain).font(Sys.press).foregroundStyle(Sys.ink)
                    }
                }
            }
        }
        .padding(Sys.group).frame(width: 420, alignment: .leading)
        .background(Sys.sheet)
        .onAppear {
            address = desk.server ?? ""
            typing = true
        }
        .onExitCommand { desk.pairing = false }
    }

    private func question(_ here: Int, _ there: Int) -> String {
        if here == 0 { return "Copy \(there.formatted()) notes to this computer?" }
        if there == 0 { return "Copy \(here.formatted()) notes to the other computer?" }
        return "Sync \(here.formatted()) notes here with \(there.formatted()) there?"
    }

    private var invitation: (address: String, key: String)? { Service.invited(address) }

    private func connect(sure: Bool) async {
        let (address, key) = invitation ?? (address.trimmingCharacters(in: .whitespaces), key.trimmingCharacters(in: .whitespaces))
        guard !address.isEmpty, !key.isEmpty else { return }
        do {
            let counts = try await desk.counts(address, key)
            if !sure, counts.here > Desk.loads {
                asking = counts
                return
            }
            await desk.follow(address, key)
            desk.pairing = false
        } catch {
            said = (error as? Trouble)?.why ?? "Couldn't connect"
        }
    }
}

/// Which model suggests: any that answers as ollama, Mistral and the rest do. On a computer that
/// follows a server it is the server's.
struct Choosing: View {
    @EnvironmentObject var desk: Desk
    @State private var address = ""
    @State private var model = ""
    @State private var key = ""
    @State private var said = ""
    @State private var busy = false
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Sys.apart) {
            Text("AI editor").font(Sys.display(21)).foregroundStyle(Sys.ink)
            if desk.model != nil || desk.server != nil {
                Text(desk.model ?? "Off").font(Sys.text).foregroundStyle(Sys.ink)
                if let server = desk.server {
                    Text("Set on \(server)").font(Sys.aside).foregroundStyle(Sys.soft)
                } else {
                    Button("Turn off") { Task { await desk.readBy(nil) } }.buttonStyle(.plain).font(Sys.press).foregroundStyle(Sys.ink)
                }
            } else {
                TextField("Web address", text: $address).textFieldStyle(.plain).font(Sys.text).focused($typing).onSubmit(connect)
                Rectangle().fill(Sys.line).frame(height: 1)
                TextField("Model name", text: $model).textFieldStyle(.plain).font(Sys.text).onSubmit(connect)
                Rectangle().fill(Sys.line).frame(height: 1)
                SecureField("Key, if it needs one", text: $key).textFieldStyle(.plain).font(Sys.text).onSubmit(connect)
                Rectangle().fill(Sys.line).frame(height: 1)
                if !said.isEmpty { Text(said).font(Sys.aside).foregroundStyle(Sys.soft) }
                Button(busy ? "Connecting" : "Connect", action: connect).buttonStyle(Fill()).disabled(line(address).isEmpty || line(model).isEmpty)
            }
        }
        .padding(Sys.group).frame(width: 420, alignment: .leading)
        .background(Sys.sheet)
        .onAppear { typing = true }
        .onExitCommand { desk.choosing = false }
    }

    /// What was typed or pasted, on one line: it becomes a line of the settings.
    private func line(_ typed: String) -> String {
        typed.components(separatedBy: .controlCharacters).joined().trimmingCharacters(in: .whitespaces)
    }

    private func connect() {
        guard !busy, !line(address).isEmpty, !line(model).isEmpty else { return }
        busy = true
        said = ""
        Task {
            do { try await desk.use(line(address), line(model), line(key)) } catch { said = (error as? Trouble)?.why ?? "It didn't answer" }
            busy = false
        }
    }
}

/// Everything Erle can do, by name, with its keys.
struct Palette: View {
    @EnvironmentObject var desk: Desk
    @State private var asked = ""
    @FocusState private var typing: Bool

    private var found: [Act] {
        let words = asked.lowercased().split(separator: " ")
        return Act.allCases.filter { act in words.allSatisfy { act.rawValue.lowercased().contains($0) } }
    }

    var body: some View {
        VStack(spacing: 0) {
            TextField("What do you want to do?", text: $asked).textFieldStyle(.plain).font(Sys.text).padding(Sys.inside).focused($typing)
                .onSubmit { if let first = found.first { pick(first) } }
            Rectangle().fill(Sys.line).frame(height: 1)
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(found) { act in
                        HStack {
                            Text(act.rawValue).font(Sys.press).foregroundStyle(Sys.ink)
                            Spacer()
                            Text(act.keys).font(Sys.aside).foregroundStyle(Sys.soft)
                        }
                        .padding(.horizontal, Sys.inside).frame(height: Sys.row).contentShape(Rectangle())
                        .onTapGesture { pick(act) }
                    }
                }
            }
            .frame(height: Sys.row * 8)
        }
        .frame(width: Sys.column - 2 * Sys.part)
        .background(Sys.sheet)
        .onAppear { typing = true }
        .onExitCommand { desk.palette = false }
    }

    private func pick(_ act: Act) {
        desk.palette = false
        desk.run(act)
    }
}
