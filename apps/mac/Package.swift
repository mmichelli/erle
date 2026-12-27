// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Erle",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(name: "Erle", path: "Sources/Erle"),
        .testTarget(name: "ErleTests", dependencies: ["Erle"], path: "Tests/ErleTests"),
    ]
)
