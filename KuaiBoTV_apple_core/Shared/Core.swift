import Foundation
import CryptoKit

// Swift port of the Rust shared core rules (playlist parsing,
// classification, PIN lock). Keep behavior in sync with the core crate.

struct Channel: Identifiable, Hashable {
    var id: String { name + "|" + (lines.first ?? "") }
    var name: String
    var group: String
    var logo: String?
    var tvgId: String?
    var lines: [String] = []
}

enum PlaylistParser {
    private static func attr(_ line: String, _ key: String) -> String? {
        let needle = "\(key)=\""
        guard let start = line.range(of: needle)?.upperBound else { return nil }
        let rest = line[start...]
        guard let end = rest.firstIndex(of: "\"") else { return nil }
        return String(rest[..<end])
    }

    static func parse(_ text: String) -> [Channel] {
        if text.contains("#EXTM3U") || text.contains("#EXTINF") {
            return parseM3u(text)
        }
        return parseTxt(text)
    }

    static func parseM3u(_ text: String) -> [Channel] {
        var channels: [Channel] = []
        var pending: Channel?
        var currentGroup = "未分类"
        for raw in text.split(separator: "\n", omittingEmptySubsequences: false) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            if line.isEmpty { continue }
            if line.hasPrefix("#EXTINF") {
                let name = line.split(separator: ",").last.map {
                    $0.trimmingCharacters(in: .whitespaces)
                } ?? "未知频道"
                let group = attr(line, "group-title").flatMap { $0.isEmpty ? nil : $0 } ?? currentGroup
                pending = Channel(
                    name: name.isEmpty ? "未知频道" : name,
                    group: group,
                    logo: attr(line, "tvg-logo"),
                    tvgId: attr(line, "tvg-id")
                )
            } else if line.hasPrefix("#EXTGRP:") {
                currentGroup = String(line.dropFirst("#EXTGRP:".count))
                    .trimmingCharacters(in: .whitespaces)
            } else if line.hasPrefix("#") {
                continue
            } else {
                var ch = pending ?? Channel(name: "未知频道", group: currentGroup)
                pending = nil
                ch.lines.append(line)
                channels.append(ch)
            }
        }
        return channels
    }

    static func parseTxt(_ text: String) -> [Channel] {
        var channels: [Channel] = []
        var currentGroup = "未分类"
        for raw in text.split(separator: "\n", omittingEmptySubsequences: false) {
            let line = raw.trimmingCharacters(in: .whitespaces)
            guard let comma = line.firstIndex(of: ",") else { continue }
            let name = String(line[..<comma]).trimmingCharacters(in: .whitespaces)
            let rest = String(line[line.index(after: comma)...])
                .trimmingCharacters(in: .whitespaces)
            if rest == "#genre#" {
                currentGroup = name
                continue
            }
            let url = rest.split(separator: "$").first.map(String.init) ?? rest
            if url.hasPrefix("http://") || url.hasPrefix("https://") {
                channels.append(Channel(name: name, group: currentGroup, lines: [url]))
            }
        }
        return channels
    }
}

enum Classifier {
    static let groupOverseas = "海外频道"
    static let groupAdult = "成人频道"

    private static let adultKeywords = ["成人", "情色", "色情", "限制级", "adult", "xxx", "18+"]
    private static let domesticMarkers = ["CCTV", "CGTN", "央视", "中央电视", "卫视", "地方台", "中国教育", "CETV"]
    private static let overseasCn = ["海外", "国际", "国外", "境外"]
    private static let brandsExact = [
        "CNN", "BBC", "HBO", "ESPN", "FOX", "ABC", "CBS", "NBC", "NHK", "KBS",
        "TVB", "DW", "AXN", "MTV", "CNBC", "DAZN"
    ]
    private static let brandsCi = [
        "Discovery", "National Geographic", "Sky", "Astro", "Al Jazeera", "Euronews",
        "France 24", "Bloomberg", "Animal Planet", "Cartoon Network", "Nickelodeon",
        "Eurosport", "beIN", "Cinemax", "Star Movies", "Warner TV"
    ]

    private static func standalone(_ text: String, _ brand: String, ignoreCase: Bool) -> Bool {
        let hay = ignoreCase ? text.lowercased() : text
        let needle = ignoreCase ? brand.lowercased() : brand
        var searchStart = hay.startIndex
        while let range = hay.range(of: needle, range: searchStart..<hay.endIndex) {
            let beforeOk = range.lowerBound == hay.startIndex
                || !hay[hay.index(before: range.lowerBound)].isLetter
            let afterOk = range.upperBound == hay.endIndex
                || !hay[range.upperBound].isLetter
            if beforeOk && afterOk { return true }
            searchStart = hay.index(after: range.lowerBound)
        }
        return false
    }

    static func isAdult(_ text: String) -> Bool {
        let lower = text.lowercased()
        return adultKeywords.contains { lower.contains($0) }
    }

    static func isOverseas(_ text: String) -> Bool {
        if domesticMarkers.contains(where: { text.contains($0) }) { return false }
        if overseasCn.contains(where: { text.contains($0) }) { return true }
        return brandsExact.contains { standalone(text, $0, ignoreCase: false) }
            || brandsCi.contains { standalone(text, $0, ignoreCase: true) }
    }

    static func classifyAll(_ channels: inout [Channel], overseasEnabled: Bool = true) {
        for i in channels.indices {
            let text = channels[i].group + " " + channels[i].name
            if isAdult(text) {
                channels[i].group = groupAdult
            } else if overseasEnabled && isOverseas(text) {
                channels[i].group = groupOverseas
            }
        }
    }
}

enum PinLock {
    static func hash(pin: String, salt: String) -> String {
        let digest = SHA256.hash(data: Data("\(salt):\(pin)".utf8))
        return digest.map { String(format: "%02x", $0) }.joined()
    }

    static func verify(pin: String, salt: String, expectedHash: String) -> Bool {
        hash(pin: pin, salt: salt) == expectedHash
    }
}
