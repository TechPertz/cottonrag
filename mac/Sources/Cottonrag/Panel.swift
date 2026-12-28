import CottonragCore
import SwiftUI

private let names = ["paper": "Paper", "matte": "Matte", "eink": "E-ink", "sunset": "Sunset", "amber": "Amber", "ember": "Ember", "red": "Red"]

private func swatchColor(_ hex: String) -> Color { let c = rgb(hex); return Color(.sRGB, red: c[0], green: c[1], blue: c[2]) }

struct Panel: View {
    @ObservedObject var engine: Engine
    var quit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 1) {
                    Text("Cottonrag").font(.headline)
                    Text(status).font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                Toggle("Paper", isOn: $engine.settings.enabled).toggleStyle(.switch).labelsHidden()
            }
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 8) {
                ForEach(Mode.order, id: \.self) { swatch($0) }
            }
            Row("Follow the day") { $engine.settings.auto }
            if engine.settings.auto { Schedule(schedule: $engine.settings.schedule) }
            Divider()
            slider("Grain", Binding(get: { engine.settings.texture ?? engine.modes[engine.now]?.texture ?? 0.4 }, set: { engine.settings.texture = $0 }), 0...1)
            slider("Brightness", $engine.settings.brightness, 0.2...1)
            Row("Swap light and dark") { $engine.settings.invert }
            if engine.settings.enabled, !engine.windows.isEmpty {
                Divider()
                Text("Show in color").font(.caption).foregroundStyle(.secondary)
                ForEach(engine.windows) { w in window(w) }
            }
            Divider()
            Row("Start at login") { Binding(get: { engine.startsAtLogin }, set: { engine.startsAtLogin = $0 }) }
            if let p = engine.problem { Text(p).font(.caption).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true) }
            HStack {
                Button("Reset to defaults") { engine.reset() }
                Spacer()
                Button("Quit", action: quit).keyboardShortcut("q")
            }.controlSize(.small)
        }
        .padding(16)
        .frame(width: 320)
    }

    private var status: String {
        guard engine.settings.enabled else { return "Off" }
        let n = names[engine.now] ?? engine.now
        return engine.settings.auto ? "\(n), following the day" : n
    }

    private func swatch(_ name: String) -> some View {
        let m = engine.modes[name]!, on = engine.now == name
        return Button {
            engine.settings.auto = false
            engine.settings.mode = name
            engine.settings.enabled = true
        } label: {
            VStack(spacing: 4) {
                ZStack {
                    RoundedRectangle(cornerRadius: 6).fill(swatchColor(m.paper))
                    Text("Aa").font(.system(size: 15, design: .serif)).foregroundStyle(swatchColor(m.ink))
                }
                .frame(height: 34)
                .padding(3)
                .overlay(RoundedRectangle(cornerRadius: 9).strokeBorder(on ? Color.primary : .clear, lineWidth: 2))
                Text(names[name] ?? name).font(.caption2).fontWeight(on ? .semibold : .regular)
            }
        }
        .buttonStyle(.plain)
        .help(m.about)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func slider(_ label: String, _ value: Binding<Double>, _ range: ClosedRange<Double>) -> some View {
        VStack(spacing: 2) {
            HStack {
                Text(label)
                Spacer()
                Text(value.wrappedValue, format: .percent.precision(.fractionLength(0))).foregroundStyle(.secondary).monospacedDigit()
            }
            Slider(value: value, in: range).controlSize(.small).accessibilityLabel(label)
        }
    }

    private func window(_ w: Win) -> some View {
        let twins = engine.windows.filter { $0.pid == w.pid }
        let label = twins.count > 1 ? "\(w.app), window \(twins.firstIndex(of: w)! + 1)" : w.app
        let always = engine.settings.colorApps.contains(w.bundle)
        return HStack(spacing: 6) {
            if let icon = NSRunningApplication(processIdentifier: w.pid)?.icon { Image(nsImage: icon).resizable().frame(width: 16, height: 16) }
            Text(label).lineLimit(1)
            Spacer()
            if engine.isColored(w) {
                Button(always ? "Always" : "This time") { engine.setAlways(w, !always) }
                    .buttonStyle(.link).font(.caption).help("Whether \(w.app) stays in color from now on")
            }
            Toggle(label, isOn: Binding(get: { engine.isColored(w) }, set: { engine.setColored(w, $0) }))
                .toggleStyle(.switch).controlSize(.mini).labelsHidden()
        }
    }
}

private struct Row: View {
    var label: String
    var value: Binding<Bool>
    init(_ label: String, _ value: () -> Binding<Bool>) { self.label = label; self.value = value() }
    var body: some View {
        HStack {
            Text(label)
            Spacer()
            Toggle(label, isOn: value).toggleStyle(.switch).controlSize(.mini).labelsHidden()
        }
    }
}

private struct Schedule: View {
    @Binding var schedule: [Entry]

    var body: some View {
        VStack(spacing: 4) {
            ForEach(schedule.indices, id: \.self) { i in
                HStack {
                    DatePicker("Time", selection: time(i), displayedComponents: .hourAndMinute).labelsHidden()
                    Picker("Mode", selection: Binding(get: { schedule.indices.contains(i) ? schedule[i].mode : "paper" }, set: { schedule[i].mode = $0 })) {
                        ForEach(Mode.order, id: \.self) { Text(names[$0] ?? $0).tag($0) }
                    }.labelsHidden()
                    Button { schedule.remove(at: i) } label: { Image(systemName: "xmark") }
                        .buttonStyle(.borderless).disabled(schedule.count < 2).accessibilityLabel("Remove")
                }
            }
            if schedule.count < 6 {
                HStack {
                    Spacer()
                    Button("Add a time") { schedule.append(Entry(at: ((schedule.last?.at ?? 0) + 60) % 1440, mode: schedule.last?.mode ?? "paper")) }
                }
            }
        }.controlSize(.small)
    }

    private func time(_ i: Int) -> Binding<Date> {
        let day = Calendar.current.startOfDay(for: Date())
        return Binding(
            get: { Calendar.current.date(bySettingHour: (schedule.indices.contains(i) ? schedule[i].at : 0) / 60, minute: (schedule.indices.contains(i) ? schedule[i].at : 0) % 60, second: 0, of: day) ?? day },
            set: {
                let c = Calendar.current.dateComponents([.hour, .minute], from: $0)
                schedule[i].at = c.hour! * 60 + c.minute!
            })
    }
}
