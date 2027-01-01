// The Mac app draws what the service says. The service is truth: it alone writes the
// documents. It runs next to the app, on this Mac, and is asked over 127.0.0.1 with a key.
import Foundation

struct Block: Identifiable, Decodable, Equatable {
    let id: Int
    let kind: String
    let level: Int
    let text: String
}

struct Doc: Decodable, Equatable {
    let name: String
    let blocks: [Block]
    let beside: Bool?
}

struct Listing: Decodable {
    let documents: [String]
    let templates: [String]
    let changed: [String: UInt64]?
}

/// One thing the checker found in a part. Places count characters, as the service does.
struct Found: Decodable, Equatable {
    let start: Int
    let end: Int
    let kind: String
    let why: String
    let offers: [String]
    /// The letters of the first offer that the reason is about.
    var lit: [Int]?
    /// What each offer means, and last what was written means. An older service sends neither.
    var cards: [Card?]?

    func moved(_ by: Int) -> Found {
        Found(start: start + by, end: end + by, kind: kind, why: why, offers: offers, lit: lit, cards: cards)
    }
}

/// What a word means, for a word that is easy to mix up. The drawing is an SVG, or nothing.
struct Card: Decodable, Equatable {
    let meaning: String
    let example: String
    let drawing: String
}

/// A sentence that could say who did it. It is no mistake.
struct Passive: Decodable, Equatable {
    /// Somebody who may have done it, and the sentence as it would read.
    struct Who: Decodable, Equatable {
        let name: String
        let text: String
    }
    let start: Int
    let end: Int
    /// The words that say it was done: from, to.
    let at: [Int]
    let asks: String
    let who: [Who]
}

/// What the checker says of a part.
struct Checked: Decodable {
    var found: [Found] = []
    var passives: [Passive]?
    /// Whether the model that knows which word was meant has read it. An older service does not say.
    var typed: Bool?
}

/// What to change in a part: from where to where, and what it reads then.
struct Turned: Decodable, Equatable {
    let start: Int
    let end: Int
    let text: String
}

/// One thing a word can mean, and what could stand for it then.
struct Sense: Decodable, Equatable {
    let says: String
    let offers: [String]
    /// For each offer what to change: "a big day" becomes "an important day". An older service does not say.
    var puts: [Turned]?

    /// What to change when an offer is taken for the word at this place.
    func put(_ at: Int, for word: Place) -> Turned {
        if let puts, puts.count == offers.count { return puts[at] }
        return Turned(start: word.start, end: word.end, text: offers[at])
    }
}

/// A pattern that several words follow, with the letters it is about.
struct Lesson: Decodable, Equatable {
    struct Word: Decodable, Equatable {
        let word: String
        let lit: [Int]
    }
    let name: String
    let words: [Word]
}

/// One suggestion of the editor's, about one part. Places are counted in the part.
struct Suggestion: Decodable {
    let block: Int
    let sort: String
    let start: Int
    let end: Int
    let why: String
    let offers: [String]
}

/// Words in a part.
struct Place: Codable, Equatable {
    let block: Int
    let start: Int
    let end: Int
}

/// An answer to what the writer asked. It may be about several parts, one after the other.
struct Answer: Decodable, Equatable {
    let sort: String
    let marks: [Place]
    /// Where it begins in the first part, counted with the sign of a heading.
    let from: Int
    let was: String
    let why: String
    let offers: [String]
    /// For what would go to another place, the part it would stand before. None is last.
    let before: Int?

    var moves: Bool { sort == "move" }
}

struct Trouble: Error {
    let why: String
    /// The service answered, and this is what it said. If not, it may be asked again.
    var answered = true
}

struct Service {
    let port: Int
    let key: String

    /// An invitation, `erle://address/key`, as the two things in it.
    static func invited(_ pasted: String) -> (address: String, key: String)? {
        let pasted = pasted.trimmingCharacters(in: .whitespacesAndNewlines)
        // What stands before an @ would be shown as if it were the address.
        guard pasted.hasPrefix("erle://"), !pasted.contains(where: { $0.isWhitespace || "@?#\\".contains($0) }) else { return nil }
        var link = pasted.dropFirst("erle://".count)
        while link.hasSuffix("/") { link = link.dropLast() }
        let parts = link.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        guard parts.count == 2, !parts[0].isEmpty, !parts[1].isEmpty else { return nil }
        return (parts[0], parts[1])
    }

    /// Ask with a JSON body, or with a recording and a query.
    func ask(_ path: String, _ body: [String: Any] = [:], recording: Data? = nil) async throws -> Data {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:\(port)\(path)")!)
        request.httpMethod = "POST"
        request.timeoutInterval = 120
        request.setValue(key, forHTTPHeaderField: "X-Erle-Key")
        if let recording {
            request.setValue("audio/wav", forHTTPHeaderField: "Content-Type")
            request.httpBody = recording
        } else {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONSerialization.data(withJSONObject: body)
        }
        let answered: (Data, URLResponse)
        do {
            answered = try await URLSession.shared.data(for: request)
        } catch {
            throw Trouble(why: "Erle isn't running on this computer", answered: false)
        }
        let status = (answered.1 as? HTTPURLResponse)?.statusCode ?? 0
        if status == 200 {
            return answered.0
        }
        let said = (try? JSONSerialization.jsonObject(with: answered.0) as? [String: Any]) ?? [:]
        throw Trouble(why: Service.words(said, status))
    }

    /// Spelling and grammar in these words, by rules, on this Mac. None if it could not be asked, and then it
    /// is to be asked again. What the service refuses has nothing found in it.
    func check(_ text: String) async -> Checked? {
        do {
            return try JSONDecoder().decode(Checked.self, from: try await ask("/check", recording: Data(text.utf8)))
        } catch {
            return (error as? Trouble)?.answered == false ? nil : Checked()
        }
    }

    /// The sentence at this place with `who` as the one who did it. Nothing if it can't be turned round.
    func turn(_ text: String, at: Int, who: String) async throws -> Turned? {
        let answer = try await ask("/turn", ["text": text, "at": at, "who": who])
        return try? JSONDecoder().decode(Turned.self, from: answer)
    }

    /// Other words for one that is right, by what it can mean.
    func others(_ text: String, _ word: Place) async -> [Sense] {
        struct Others: Decodable { let senses: [Sense] }
        guard let answer = try? await ask("/others", ["text": text, "start": word.start, "end": word.end]) else { return [] }
        return (try? JSONDecoder().decode(Others.self, from: answer))?.senses ?? []
    }

    /// The patterns that more than one of these follows: pairs of what was written and what it is now.
    func learnt(_ pairs: [[String]]) async -> [Lesson] {
        struct Learnt: Decodable { let lessons: [Lesson] }
        guard let answer = try? await ask("/learnt", ["pairs": pairs]) else { return [] }
        return (try? JSONDecoder().decode(Learnt.self, from: answer))?.lessons ?? []
    }

    /// What went wrong, in words for the writer. A service of before 0.1.2 sends only the code.
    static func words(_ said: [String: Any], _ status: Int) -> String {
        if let say = said["say"] as? String { return say }
        switch said["error"] as? String ?? "" {
        case "key", "the key is not the server's": return "That key isn't right"
        case "no editor": return "The AI editor is off"
        case "not heard": return "Couldn't turn that recording into text"
        case "nothing said": return "Didn't catch that. Try again"
        case "no folder": return "Erle doesn't know where your notes are yet"
        default: return "Something went wrong (\(status))"
        }
    }

    /// A name made safe to put after the `?`.
    static func percent(_ text: String) -> String {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        return text.addingPercentEncoding(withAllowedCharacters: allowed) ?? text
    }
}

/// The service's settings file, the same lines as on Linux: `ERLE_KEY=…`.
enum Settings {
    static var folder: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Erle")
    }
    static var file: URL { folder.appendingPathComponent("env") }

    static func read() -> [String: String] {
        guard let text = try? String(contentsOf: file, encoding: .utf8) else { return [:] }
        var all: [String: String] = [:]
        for line in text.split(separator: "\n") {
            let parts = line.split(separator: "=", maxSplits: 1).map(String.init)
            if parts.count == 2, !parts[0].hasPrefix("#") {
                all[parts[0].trimmingCharacters(in: .whitespaces)] = parts[1].trimmingCharacters(in: CharacterSet(charactersIn: "\" "))
            }
        }
        return all
    }

    /// Keep a setting, or with nothing, forget it. The file is the owner's alone.
    static func set(_ name: String, _ value: String?) {
        let text = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
        var lines = text.split(separator: "\n").map(String.init).filter { !$0.hasPrefix("\(name)=") }
        if let value { lines.append("\(name)=\(value)") }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: file.path, contents: Data((lines.joined(separator: "\n") + "\n").utf8), attributes: [.posixPermissions: 0o600])
    }

    /// The key, made the first time by the service itself. Nobody types one.
    static func key(service: URL) -> String? {
        if let key = read()["ERLE_KEY"], !key.isEmpty {
            return key
        }
        let make = Process()
        make.executableURL = service
        make.arguments = ["key"]
        let out = Pipe()
        make.standardOutput = out
        guard (try? make.run()) != nil else { return nil }
        make.waitUntilExit()
        let key = String(data: out.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard key.count >= 20 else { return nil }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        guard FileManager.default.createFile(atPath: file.path, contents: Data("ERLE_KEY=\(key)\n".utf8), attributes: [.posixPermissions: 0o600]) else { return nil }
        return key
    }
}
