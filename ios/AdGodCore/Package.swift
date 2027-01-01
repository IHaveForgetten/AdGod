// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "AdGodCore",
    platforms: [
        .iOS(.v16),
        .macOS(.v13),
    ],
    products: [
        .library(
            name: "AdGodCore",
            targets: ["AdGodCore"]
        ),
    ],
    targets: [
        .target(
            name: "AdGodCore",
            resources: [
                .process("Resources"),
            ]
        ),
        .testTarget(
            name: "AdGodCoreTests",
            dependencies: ["AdGodCore"]
        ),
    ]
)
