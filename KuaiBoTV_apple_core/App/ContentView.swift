import SwiftUI
import AVKit

struct ContentView: View {
    @State private var channels: [Channel] = []
    @State private var selectedGroup: String?
    @State private var sourceURL: String = UserDefaults.standard.string(forKey: "source_url") ?? ""
    @State private var showSourceSheet = false
    @State private var statusText = "点右上角添加订阅源"
    @State private var adultUnlocked = false
    @State private var showPinSheet = false
    @State private var pinInput = ""
    @State private var pendingGroup: String?

    private var groups: [String] {
        var seen: [String] = []
        for ch in channels where !seen.contains(ch.group) {
            seen.append(ch.group)
        }
        return seen
    }

    private var visibleChannels: [Channel] {
        guard let group = selectedGroup else { return channels }
        return channels.filter { $0.group == group }
    }

    var body: some View {
        NavigationView {
            List(groups, id: \.self) { group in
                Button(group) {
                    if group == Classifier.groupAdult && !adultUnlocked
                        && UserDefaults.standard.string(forKey: "pin_hash") != nil {
                        pendingGroup = group
                        showPinSheet = true
                    } else {
                        selectedGroup = group
                    }
                }
            }
            .navigationTitle("KuaiBoTV")
            .toolbar {
                Button("订阅源") { showSourceSheet = true }
            }

            List(visibleChannels) { channel in
                NavigationLink(channel.name) {
                    PlayerView(channel: channel)
                }
            }
            .navigationTitle(selectedGroup ?? statusText)
        }
        .sheet(isPresented: $showSourceSheet) {
            VStack(spacing: 16) {
                Text("订阅源地址（M3U/TXT）").font(.headline)
                TextField("https://…/playlist.m3u", text: $sourceURL)
                    .textFieldStyle(.roundedBorder)
                    .autocorrectionDisabled()
                Button("加载") {
                    showSourceSheet = false
                    loadSource()
                }
                .buttonStyle(.borderedProminent)
            }
            .padding()
        }
        .sheet(isPresented: $showPinSheet) {
            VStack(spacing: 16) {
                Text("成人分类已锁定").font(.headline)
                SecureField("输入 PIN", text: $pinInput)
                    .textFieldStyle(.roundedBorder)
                Button("解锁") {
                    let salt = UserDefaults.standard.string(forKey: "pin_salt") ?? ""
                    let hash = UserDefaults.standard.string(forKey: "pin_hash") ?? ""
                    if PinLock.verify(pin: pinInput, salt: salt, expectedHash: hash) {
                        adultUnlocked = true
                        selectedGroup = pendingGroup
                    }
                    pinInput = ""
                    showPinSheet = false
                }
                .buttonStyle(.borderedProminent)
            }
            .padding()
        }
        .onAppear {
            if let cached = UserDefaults.standard.string(forKey: "playlist_cache") {
                applyChannels(PlaylistParser.parse(cached))
            }
            if !sourceURL.isEmpty {
                loadSource()
            }
        }
    }

    private func applyChannels(_ list: [Channel]) {
        var classified = list
        Classifier.classifyAll(&classified)
        channels = classified
        if selectedGroup == nil {
            selectedGroup = groups.first { $0 != Classifier.groupAdult } ?? groups.first
        }
        statusText = "已加载 \(classified.count) 个频道"
    }

    private func loadSource() {
        let trimmed = sourceURL.trimmingCharacters(in: .whitespaces)
        guard let url = URL(string: trimmed) else {
            statusText = "地址无效"
            return
        }
        statusText = "正在加载…"
        URLSession.shared.dataTask(with: url) { data, _, error in
            DispatchQueue.main.async {
                if let error = error {
                    statusText = "加载失败：\(error.localizedDescription)"
                    return
                }
                guard let data = data,
                      let text = String(data: data, encoding: .utf8) else {
                    statusText = "订阅源为空"
                    return
                }
                let parsed = PlaylistParser.parse(text)
                if parsed.isEmpty {
                    statusText = "订阅源为空或格式不支持"
                    return
                }
                UserDefaults.standard.set(trimmed, forKey: "source_url")
                UserDefaults.standard.set(text, forKey: "playlist_cache")
                applyChannels(parsed)
            }
        }.resume()
    }
}

struct PlayerView: View {
    let channel: Channel
    @State private var lineIndex = 0
    @State private var player: AVPlayer?

    var body: some View {
        VStack {
            if let player = player {
                VideoPlayer(player: player)
                    .onAppear { player.play() }
                    .onDisappear { player.pause() }
            } else {
                Text("该频道没有可用线路")
            }
            if channel.lines.count > 1 {
                HStack {
                    Button("上一线路") {
                        if lineIndex > 0 { play(lineIndex - 1) }
                    }
                    Text("线路 \(lineIndex + 1)/\(channel.lines.count)")
                    Button("下一线路") {
                        if lineIndex + 1 < channel.lines.count { play(lineIndex + 1) }
                    }
                }
                .padding()
            }
        }
        .navigationTitle(channel.name)
        .onAppear { play(0) }
    }

    private func play(_ index: Int) {
        lineIndex = index
        guard channel.lines.indices.contains(index),
              let url = URL(string: channel.lines[index]) else { return }
        let item = AVPlayerItem(url: url)
        if let player = player {
            player.replaceCurrentItem(with: item)
            player.play()
        } else {
            player = AVPlayer(playerItem: item)
        }
        observeFailure(of: item)
    }

    /// Automatic failover: on playback failure, rotate to the next line.
    private func observeFailure(of item: AVPlayerItem) {
        NotificationCenter.default.addObserver(
            forName: .AVPlayerItemFailedToPlayToEndTime,
            object: item,
            queue: .main
        ) { _ in
            if lineIndex + 1 < channel.lines.count {
                play(lineIndex + 1)
            }
        }
    }
}
