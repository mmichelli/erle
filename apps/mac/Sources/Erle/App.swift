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
            CommandGroup(replacing: .newItem) {
                Button("Actions") { desk.palette = true }.keyboardShortcut("p", modifiers: [.command, .shift])
            }
            CommandGroup(replacing: .undoRedo) {
                Button("Undo Erle's Last Change") { desk.run(.undo) }.keyboardShortcut("z", modifiers: .command)
            }
            CommandMenu("Document") {
                Button("Speak") { desk.run(.speak) }.keyboardShortcut(.space, modifiers: [.command, .shift])
                Button("Order") { desk.run(.order) }.keyboardShortcut("o", modifiers: [.command, .shift])
                Divider()
                Button("Move Part Up") { desk.run(.moveUp) }.keyboardShortcut(.upArrow, modifiers: .option)
                Button("Move Part Down") { desk.run(.moveDown) }.keyboardShortcut(.downArrow, modifiers: .option)
                Button("Heading") { desk.run(.heading) }.keyboardShortcut("h", modifiers: [.command, .shift])
                Button("Cut Part") { desk.run(.cut) }.keyboardShortcut("k", modifiers: [.command, .shift])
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
                    Bar()
                }
                .padding(.bottom, Sys.group)
            }
        }
        .background(Sys.ground)
        .sheet(isPresented: $desk.palette) { Palette() }
    }
}

struct Welcome: View {
    @EnvironmentObject var desk: Desk
    var body: some View {
        VStack(alignment: .leading, spacing: Sys.part) {
            Text("Where are your notes?").font(Sys.display(29)).foregroundStyle(Sys.ink)
            Button("Choose the folder") { desk.choose() }.buttonStyle(Fill())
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
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text("Documents").font(Sys.aside).foregroundStyle(Sys.soft).padding(.horizontal, Sys.inside).frame(height: Sys.button)
                    ForEach(desk.documents, id: \.self) { name in
                        let here = desk.open?.name == name
                        Text(name).font(Sys.press).lineLimit(1).foregroundStyle(here ? Sys.sheet : Sys.ink)
                            .padding(.horizontal, Sys.inside).frame(maxWidth: .infinity, minHeight: Sys.row, alignment: .leading)
                            .background(RoundedRectangle(cornerRadius: 6).fill(here ? Sys.ink : .clear))
                            .contentShape(Rectangle())
                            .onTapGesture { Task { await desk.show(name) } }
                    }
                    if let doc = desk.open {
                        Text("In this document").font(Sys.aside).foregroundStyle(Sys.soft).padding(.horizontal, Sys.inside).frame(height: Sys.button).padding(.top, Sys.close)
                        ForEach(doc.blocks.filter { $0.level > 0 }) { heading in
                            Text(heading.text).font(Sys.aside).lineLimit(1).foregroundStyle(Sys.soft)
                                .padding(.leading, Sys.inside + CGFloat(heading.level - 1) * Sys.inside).frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                                .contentShape(Rectangle())
                                .onTapGesture { desk.selected = heading.id }
                        }
                    }
                }
                .padding(Sys.close)
            }
            TextField("New document", text: $desk.naming).textFieldStyle(.plain).font(Sys.aside)
                .padding(.horizontal, Sys.close).frame(height: Sys.row)
                .background(RoundedRectangle(cornerRadius: 6).fill(Sys.line.opacity(0.6)))
                .padding(Sys.close)
                .onSubmit { desk.create() }
        }
        .padding(.top, 28)
        .background(Sys.ground)
    }
}

struct Page: View {
    @EnvironmentObject var desk: Desk
    let doc: Doc
    @FocusState private var writing: Bool

    var body: some View {
        ScrollViewReader { reader in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Text(doc.name).font(Sys.display(29)).foregroundStyle(Sys.ink).padding(.bottom, Sys.close)
                    if desk.fresh == -1 { Fresh() }
                    ForEach(doc.blocks) { block in
                        Part(block: block).id(block.id)
                        if desk.fresh == block.id { Fresh() }
                    }
                    // Below the text the page is still the page: a click puts the caret there.
                    Color.clear.frame(maxWidth: .infinity, minHeight: 240).contentShape(Rectangle())
                        .onTapGesture { desk.fresh = doc.blocks.last?.id ?? -1 }
                }
                .frame(maxWidth: Sys.column, alignment: .leading)
                .padding(.horizontal, Sys.side + Sys.margin).padding(.top, Sys.part).padding(.bottom, 140)
                .frame(maxWidth: .infinity)
            }
            .onChange(of: desk.selected) { _, now in
                if let now { withAnimation { reader.scrollTo(now, anchor: .center) } }
            }
        }
    }
}

/// The next paragraph, where the caret is. No box, no hint.
struct Fresh: View {
    @EnvironmentObject var desk: Desk
    @FocusState private var writing: Bool

    var body: some View {
        TextField("", text: $desk.adding, axis: .vertical).textFieldStyle(.plain).font(Sys.text).foregroundStyle(Sys.ink)
            .lineSpacing(6).focused($writing).padding(.top, Sys.close).padding(.vertical, Sys.joined)
            .onAppear { writing = true }
            .onSubmit { desk.add(stay: true) }
            .onChange(of: writing) { _, now in
                if !now { desk.add(stay: false) }
            }
    }
}

/// A part of the page. It is always a field: click and type.
struct Part: View {
    @EnvironmentObject var desk: Desk
    let block: Block
    @State private var text = ""
    @FocusState private var writing: Bool

    var body: some View {
        let (face, above) = Sys.face(block.level)
        let here = desk.selected == block.id
        Group {
            if desk.ordering {
                Text(block.text.split(separator: "\n").first.map(String.init) ?? "").font(block.level > 0 ? Sys.press : Sys.aside).lineLimit(1)
                    .foregroundStyle(block.level > 0 ? Sys.ink : Sys.soft).padding(.leading, CGFloat(max(block.level - 1, 0)) * Sys.inside)
                    .frame(maxWidth: .infinity, minHeight: block.level > 0 ? Sys.row : Sys.button, alignment: .leading)
                    .padding(.horizontal, Sys.close)
                    .background(RoundedRectangle(cornerRadius: 6).fill(here ? Sys.line.opacity(0.7) : .clear))
                    .padding(.horizontal, -Sys.close)
                    .contentShape(Rectangle())
                    .onTapGesture { desk.selected = block.id }
            } else {
                TextField("", text: $text, axis: .vertical).textFieldStyle(.plain).font(face).foregroundStyle(Sys.ink)
                    .lineSpacing(block.level == 0 ? 6 : 2).focused($writing)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.top, above).padding(.vertical, Sys.joined)
                    .onSubmit {
                        writing = false
                        desk.fresh = block.id
                    }
            }
        }
        .onAppear { text = block.text }
        .onChange(of: block.text) { _, now in
            if !writing { text = now }
        }
        .onChange(of: writing) { _, now in
            if now {
                desk.writing = block.id
                desk.selected = block.id
            } else {
                if desk.writing == block.id { desk.writing = nil }
                desk.rewrite(block, text)
            }
        }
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
