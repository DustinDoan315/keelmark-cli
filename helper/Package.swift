// swift-tools-version: 6.0
import PackageDescription

// keelmark-helper: the small signed binary for the Apple-only work
// (Vision OCR, Foundation Models, Keychain, codesign reads).
// The TypeScript engine calls it with one JSON request per line on stdin.
let package = Package(
    name: "keelmark-helper",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(name: "keelmark-helper", path: "Sources/keelmark-helper")
    ]
)
