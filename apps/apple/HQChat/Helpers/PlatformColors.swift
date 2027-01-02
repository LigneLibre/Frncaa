import SwiftUI

#if os(macOS) || targetEnvironment(macCatalyst)
import AppKit
#elseif os(iOS)
import UIKit
#endif

extension Color {
    /// Cross-platform control background color
    static var controlBackground: Color {
        #if os(macOS) || targetEnvironment(macCatalyst)
        return Color(NSColor.controlBackgroundColor)
        #elseif os(iOS)
        return Color(UIColor.systemBackground)
        #endif
    }
}
