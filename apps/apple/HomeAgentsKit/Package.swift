// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "HomeAgentsKit",
    platforms: [.iOS(.v26), .macOS(.v26)],
    products: [.library(name: "HomeAgentsKit", targets: ["HomeAgentsKit"])],
    targets: [
        .target(name: "HomeAgentsKit"),
        .testTarget(name: "HomeAgentsKitTests", dependencies: ["HomeAgentsKit"]),
    ]
)
