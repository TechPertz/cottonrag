// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Cottonrag",
    platforms: [.macOS(.v14)],
    targets: [
        .target(name: "CottonragCore"),
        .executableTarget(name: "Cottonrag", dependencies: ["CottonragCore"]),
        .testTarget(name: "CottonragCoreTests", dependencies: ["CottonragCore"]),
    ]
)
