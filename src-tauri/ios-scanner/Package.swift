// swift-tools-version:5.7
import Foundation
import PackageDescription

guard let tauriPath = ProcessInfo.processInfo.environment["DEP_TAURI_IOS_LIBRARY_PATH"]
    ?? ProcessInfo.processInfo.environment["DEP_TAURI_IOS_LIBRARY_PATH_OVERRIDE"] else {
    fatalError("Build SyncScanner through Cargo to locate the Tauri iOS API")
}

let package = Package(
    name: "SyncScanner",
    platforms: [.iOS(.v13)],
    products: [.library(name: "SyncScanner", type: .static, targets: ["SyncScanner"])],
    dependencies: [.package(name: "Tauri", path: tauriPath)],
    targets: [.target(name: "SyncScanner", dependencies: ["Tauri"], path: "Sources")]
)
