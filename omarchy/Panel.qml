import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Bar button and panel for the cottonrag command. The daemon owns every
// setting; this shows its status file and sends commands.
Panel {
  id: root
  moduleName: "calebsmith.cottonrag"
  ipcTarget: "calebsmith.cottonrag"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  readonly property color foreground: bar ? bar.foreground : Commons.Color.foreground
  readonly property color background: bar ? bar.background : Commons.Color.background
  readonly property color accent: Commons.Color.accent
  readonly property color dim: Qt.darker(foreground, 1.4)
  readonly property string fontFamily: bar ? bar.fontFamily : Style.font.family

  // ---- Status ----------------------------------------------------------------

  property var st: ({})
  property string problem: ""
  readonly property bool on: st.enabled === true
  readonly property var modes: st.modes || []
  readonly property var schedule: st.schedule || []
  property bool more: false

  // Labels can come from the user's own mode names, and some of the kit's
  // buttons would read markup in them.
  function plain(s) { return String(s === undefined ? "" : s).replace(/[<>&]/g, "").slice(0, 40) }
  function label(s) { var p = plain(s); return p === "eink" ? "E-ink" : p.charAt(0).toUpperCase() + p.slice(1) }

  function accept(text) {
    if (!text) return false
    try { st = JSON.parse(text) } catch (e) { return false }
    return true
  }
  // The daemon removes its file when it stops; then ask the command instead.
  function sync() {
    if (!accept(statusFile.text)) idleStatus.running = true
  }

  WatchedFile {
    id: statusFile
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/cottonrag/status.json"
    onTextChanged: root.sync()
  }

  // ~/.local/bin is not always on the shell's own PATH.
  function commandLine(args) {
    return ["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec cottonrag \"$@\"", "sh"].concat(args)
  }

  Process {
    id: idleStatus
    command: root.commandLine(["status", "--json"])
    stdout: StdioCollector { onStreamFinished: root.accept(this.text) }
    onExited: function(code) { if (code === 127) root.problem = strings.t("missing") }
  }

  // One command at a time. A newer value for the same setting replaces one
  // still waiting, so dragging a slider never builds up a backlog.
  property var queue: []
  function send(args) {
    // Switches for different things must not replace each other.
    var key = args[0] === "set" || args[0] === "color" ? args[0] + args[1] : args[0]
    queue = queue.filter(function(q) { return q.key !== key }).concat([{ key: key, args: args.map(String) }])
    pump()
  }
  function pump() {
    if (ctl.running || queue.length === 0) return
    ctl.command = commandLine(queue[0].args)
    queue = queue.slice(1)
    ctl.running = true
  }
  Process {
    id: ctl
    stderr: StdioCollector { id: ctlErr }
    onExited: function(code) {
      root.problem = code === 0 ? "" : code === 127 ? strings.t("missing") : root.plain2(ctlErr.text)
      statusFile.reread()
      root.sync()
      root.listWindows()
      root.pump()
    }
  }
  function plain2(s) { return String(s).trim().replace(/^cottonrag: /, "").slice(0, 200) }

  // Windows on screen, each with a switch to leave it out of the filter.
  property var windows: []
  Process {
    id: windowList
    command: root.commandLine(["windows"])
    stdout: StdioCollector {
      onStreamFinished: { try { root.windows = JSON.parse(this.text).slice(0, 8) } catch (e) { root.windows = [] } }
    }
  }
  function listWindows() { if (opened && on) windowList.running = true }
  onOnChanged: listWindows()

  function onOff(v) { return v ? "on" : "off" }
  function setOption(name, v) { send(["set", name, onOff(v)]) }
  function pickMode(name) { send(["mode", name]) }

  // ---- Schedule --------------------------------------------------------------

  function minutes(t) { var p = String(t).split(":"); return Number(p[0]) * 60 + Number(p[1]) }
  function clock(m) {
    m = (m + 1440) % 1440
    return String(Math.floor(m / 60)).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0")
  }
  function saveSchedule(list) {
    send(["schedule"].concat(list.map(function(e) { return e.at + "=" + e.mode })))
  }
  function taken(list, at) { return list.some(function(e) { return e.at === at }) }
  function shiftEntry(i, delta) {
    var list = schedule.map(function(e) { return { at: e.at, mode: e.mode } })
    var m = minutes(list[i].at)
    // Step past times another entry already has.
    do { m += delta } while (taken(list, clock(m)) && clock(m) !== list[i].at)
    list[i].at = clock(m)
    saveSchedule(list)
  }
  function setEntryMode(i, mode) {
    saveSchedule(schedule.map(function(e, n) { return { at: e.at, mode: n === i ? mode : e.mode } }))
  }
  function removeEntry(i) {
    if (schedule.length > 1) saveSchedule(schedule.filter(function(e, n) { return n !== i }))
  }
  function addEntry() {
    var list = schedule.slice()
    var m = list.length ? minutes(list[list.length - 1].at) + 60 : 420
    while (taken(list, clock(m))) m += 30
    saveSchedule(list.concat([{ at: clock(m), mode: list.length ? list[list.length - 1].mode : "paper" }]))
  }

  // ---- Keyboard cursor: j/k between rows, h/l to change, Enter to toggle ------

  property bool cursorActive: false
  property string cursorRow: "modes"
  readonly property var cursorRows: {
    var r = ["power", "modes", "auto"]
    if (st.auto) for (var i = 0; i < schedule.length; i++) r.push("sched" + i)
    r.push("texture", "brightness", "levels")
    if (on) for (var w = 0; w < windows.length; w++) r.push("win" + windows[w].address)
    r.push("invert", "instant-workspaces", "true-color-video", "more")
    if (more) r.push("filter-cursor", "calm", "hold-backlight", "autostart")
    return r
  }
  onCursorRowsChanged: if (cursorRows.indexOf(cursorRow) < 0) cursorRow = "modes"

  function setCursor(key) { cursorActive = true; cursorRow = key }
  function moveCursor(dy) {
    var i = cursorRows.indexOf(cursorRow)
    cursorRow = cursorRows[Math.max(0, Math.min(cursorRows.length - 1, i + dy))]
  }
  function toggleRow(key) {
    switch (key) {
    case "power": send([on ? "off" : "on"]); break
    case "auto": send(["mode", st.auto ? st.mode : "auto"]); break
    case "invert": send(["invert", onOff(!st.invert)]); break
    case "autostart": send(["autostart", onOff(!st.autostart)]); break
    case "more": more = !more; break
    default:
      if (key.indexOf("win") === 0) send(["color", key.slice(3)])
      else if (key.indexOf("-") > 0) setOption(key, !st[key.replace(/-/g, "_")])
      else if (key === "calm") setOption(key, !st.calm)
    }
  }
  function adjust(dx) {
    var clamp = function(v, lo) { return Math.max(lo, Math.min(100, v)) }
    if (cursorRow === "modes") {
      var i = modes.findIndex(function(m) { return m.name === st.mode })
      pickMode(modes[Math.max(0, Math.min(modes.length - 1, i + dx))].name)
    } else if (cursorRow === "texture") send(["texture", clamp(st.texture + dx * 5, 0)])
    else if (cursorRow === "brightness") send(["brightness", clamp(st.brightness + dx * 5, 10)])
    else if (cursorRow === "levels") {
      var l = levelOptions.findIndex(function(o) { return o.value === String(st.levels) })
      send(["levels", levelOptions[Math.max(0, Math.min(levelOptions.length - 1, l + dx))].value])
    } else if (cursorRow.indexOf("sched") === 0) shiftEntry(Number(cursorRow.slice(5)), dx * 30)
    else toggleRow(cursorRow)
  }
  function activate() {
    if (cursorRow === "modes") send(["next"])
    else if (cursorRow.indexOf("sched") === 0) {
      var i = Number(cursorRow.slice(5))
      var at = modes.findIndex(function(m) { return m.name === schedule[i].mode })
      setEntryMode(i, modes[(at + 1) % modes.length].name)
    } else toggleRow(cursorRow)
  }

  readonly property var levelOptions: [
    { value: "0", label: strings.t("levels.smooth") },
    { value: "16", label: Commons.I18n.formatNumber(16) },
    { value: "8", label: Commons.I18n.formatNumber(8) },
    { value: "4", label: Commons.I18n.formatNumber(4) }
  ]

  onOpenedChanged: if (opened) { cursorActive = false; cursorRow = "modes"; problem = ""; statusFile.reread(); sync(); listWindows() }
  Component.onCompleted: sync()

  Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    iconComponent: Component { PageIcon { on: root.on; color: button.foreground; size: button.visualIconSize } }
    tooltipText: root.on ? strings.t("tooltip.on").arg(root.label(root.st.mode)) : strings.t("tooltip.off")
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.RightButton) root.toggleRow("power")
      else root.toggle()
    }
  }

  // ---- Pieces ------------------------------------------------------------------

  readonly property int inset: Style.space(6)

  component Txt: Text {
    textFormat: Text.PlainText
    color: root.foreground
    font.family: root.fontFamily
    font.pixelSize: Style.font.body
    elide: Text.ElideRight
  }

  component Row_: CursorSurface {
    id: row
    property string key: ""
    property string title: ""
    property string hint: ""
    property bool clickable: false
    default property alias control: slot.data
    width: parent ? parent.width : 0
    implicitHeight: Style.space(30)
    foreground: root.foreground
    accent: root.accent
    hasCursor: root.cursorActive && root.cursorRow === key
    onHasCursorChanged: if (hasCursor && panel.loadedContent) panel.loadedContent.reveal(row)

    MouseArea {
      anchors.fill: parent
      enabled: row.clickable
      cursorShape: Qt.PointingHandCursor
      onClicked: root.toggleRow(row.key)
    }
    Txt {
      anchors { left: parent.left; leftMargin: root.inset; right: slot.left; rightMargin: Style.space(8); verticalCenter: parent.verticalCenter }
      text: row.title
    }
    Item {
      id: slot
      anchors { right: parent.right; rightMargin: root.inset; top: parent.top; bottom: parent.bottom }
      width: childrenRect.width
    }
    HoverHandler { id: hover; onHoveredChanged: if (hovered) root.setCursor(row.key) }
    PanelToolTip { visible: row.hint !== "" && hover.hovered; text: row.hint; fontFamily: root.fontFamily }
  }

  component SwitchRow: Row_ {
    id: sw
    property bool checked: false
    clickable: true
    ToggleSwitch {
      anchors.verticalCenter: parent.verticalCenter
      checked: sw.checked
      interactive: false
      trackHeight: Style.space(20)
      foreground: root.foreground
      accent: root.accent
    }
  }

  component SliderBlock: CursorSurface {
    id: block
    property string key: ""
    property string title: ""
    property alias value: slider.value
    property alias minimum: slider.minimum
    width: parent ? parent.width : 0
    implicitHeight: col.implicitHeight + Style.space(8)
    foreground: root.foreground
    accent: root.accent
    hasCursor: root.cursorActive && root.cursorRow === key
    onHasCursorChanged: if (hasCursor && panel.loadedContent) panel.loadedContent.reveal(block)
    Column {
      id: col
      anchors { left: parent.left; right: parent.right; leftMargin: root.inset; rightMargin: root.inset; verticalCenter: parent.verticalCenter }
      Item {
        width: parent.width
        implicitHeight: name.implicitHeight
        Txt { id: name; text: block.title }
        Txt {
          anchors.right: parent.right
          text: strings.t("percent").arg(Commons.I18n.formatNumber(Math.round(slider.liveValue)))
          color: root.dim
          font.pixelSize: Style.font.bodySmall
          font.bold: true
        }
      }
      PanelSlider {
        id: slider
        width: parent.width
        bar: root.bar
        maximum: 100
        step: 1
        integer: true
        // Live while dragging: send() keeps only the newest value waiting.
        onMoved: function(v) { root.send([block.key, Math.round(v)]) }
        onReleased: function(v) { root.send([block.key, Math.round(v)]) }
      }
    }
    HoverHandler { onHoveredChanged: if (hovered) root.setCursor(block.key) }
  }

  // A scrap of the page itself: its paper, its ink.
  component Swatch: Item {
    id: sample
    required property var modelData
    readonly property bool current: modelData.name === root.st.mode
    width: Math.floor((parent.width - parent.spacing * 3) / 4)
    height: page.height + caption.implicitHeight + Style.space(6)
    opacity: root.on ? 1 : 0.55
    Behavior on opacity { NumberAnimation { duration: Style.duration(150); easing.type: Easing.OutCubic } }

    // A ring in the text color with a gap: the accent turns gray under the filter.
    Rectangle {
      anchors { fill: page; margins: -Style.space(4) }
      visible: sample.current
      radius: page.radius > 0 ? page.radius + Style.space(4) : 0
      color: "transparent"
      border.width: Math.max(2, Style.space(2))
      border.color: root.foreground
    }
    Rectangle {
      id: page
      width: parent.width
      height: Style.space(44)
      radius: Math.min(Style.cornerRadius, Style.space(6))
      color: sample.modelData.paper
      border.width: 1
      border.color: Qt.rgba(root.foreground.r, root.foreground.g, root.foreground.b, hit.containsMouse ? 0.6 : 0.2)

      Text {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: sample.modelData.saturation > 0 ? -Style.space(4) : 0
        textFormat: Text.PlainText
        text: "Aa"
        color: sample.modelData.ink
        font.family: "serif"
        font.pixelSize: Style.space(19)
      }
      // Modes that keep color say so.
      Row {
        visible: sample.modelData.saturation > 0
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: Style.space(6) }
        spacing: Style.space(3)
        Repeater {
          model: ["#a8483a", "#5b7f4a", "#40658c"]
          delegate: Rectangle { required property string modelData; width: Style.space(5); height: width; radius: width / 2; color: modelData }
        }
      }
    }
    Txt {
      id: caption
      anchors { top: page.bottom; topMargin: Style.space(6) }
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      text: root.label(sample.modelData.name)
      color: sample.current ? root.foreground : root.dim
      font.pixelSize: Style.font.caption
      font.bold: sample.current
    }
    MouseArea {
      id: hit
      anchors.fill: parent
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onEntered: root.setCursor("modes")
      onClicked: root.pickMode(sample.modelData.name)
    }
    PanelToolTip { visible: hit.containsMouse; text: root.plain(sample.modelData.about); fontFamily: root.fontFamily }
  }

  component SmallButton: Button {
    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
    foreground: root.foreground
    background: root.background
    accent: root.accent
    fontFamily: root.fontFamily
    fontSize: Style.font.bodySmall
    horizontalPadding: Style.space(6)
    verticalPadding: Style.space(3)
  }

  // ---- Panel -------------------------------------------------------------------

  KeyboardPanel {
    id: panel
    anchorItem: button
    owner: root
    bar: root.bar
    open: root.opened
    focusTarget: panel.loadedContent
    contentWidth: panel.fittedContentWidth(Style.space(340))
    contentHeight: panel.fittedContentHeight(panel.loadedContentHeight, Style.space(900))

    content: PanelKeyCatcher {
      implicitHeight: column.implicitHeight
      anchors.fill: parent
      function reveal(item) {
        var max = Math.max(0, flick.contentHeight - flick.height)
        var top = item.mapToItem(column, 0, 0).y
        if (top < flick.contentY) flick.contentY = Math.max(0, top - Style.space(6))
        else if (top + item.height > flick.contentY + flick.height) flick.contentY = Math.min(max, top + item.height + Style.space(6) - flick.height)
      }
      onMoveRequested: function(dx, dy) {
        if (!root.cursorActive) { root.cursorActive = true; return }
        if (dy !== 0) root.moveCursor(dy)
        else if (dx !== 0) root.adjust(dx)
      }
      onActivateRequested: if (root.cursorActive) root.activate()
      onDeleteRequested: if (root.cursorActive && root.cursorRow.indexOf("sched") === 0) root.removeEntry(Number(root.cursorRow.slice(5)))
      onCloseRequested: root.close()
      onTabRequested: function(direction) { root.switchPanel(direction) }

      Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: width
        contentHeight: column.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        ScrollBar.vertical: ScrollBar { policy: flick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }

        Column {
          id: column
          width: flick.width
          spacing: Style.space(10)

          PanelHero {
            width: parent.width
            title: strings.t("title")
            meta: !root.on ? strings.t("meta.off")
              : root.st.auto ? strings.t("meta.auto").arg(root.label(root.st.mode)) : root.label(root.st.mode)
            foreground: root.foreground
            fontFamily: root.fontFamily
            iconComponent: Component {
              PageIcon { on: root.on; color: root.foreground; size: Style.font.display }
            }
            trailingControl: Component {
              ToggleSwitch {
                checked: root.on
                hasCursor: root.cursorActive && root.cursorRow === "power"
                foreground: root.foreground
                accent: root.accent
                onHovered: function(h) { if (h) root.setCursor("power") }
                onToggled: root.toggleRow("power")
              }
            }
          }

          Txt {
            width: parent.width
            visible: text !== ""
            text: root.problem || (root.st.error ? root.plain2(root.st.error) : "")
            color: root.bar ? root.bar.urgent : Commons.Color.urgent
            font.pixelSize: Style.font.bodySmall
            wrapMode: Text.Wrap
          }

          CursorSurface {
            width: parent.width
            implicitHeight: swatches.implicitHeight + Style.space(16)
            foreground: root.foreground
            accent: root.accent
            hasCursor: root.cursorActive && root.cursorRow === "modes"
            Flow {
              id: swatches
              anchors { left: parent.left; right: parent.right; margins: root.inset; verticalCenter: parent.verticalCenter }
              spacing: Style.space(10)
              Repeater { model: root.modes; delegate: Swatch {} }
            }
          }

          Column {
            width: parent.width
            SwitchRow { key: "auto"; title: strings.t("auto"); checked: root.st.auto === true }

            Repeater {
              model: root.st.auto ? root.schedule : []
              delegate: Row_ {
                id: entry
                required property var modelData
                required property int index
                key: "sched" + index
                Row {
                  anchors.verticalCenter: parent.verticalCenter
                  spacing: Style.space(4)
                  SmallButton { iconText: "󰅁"; tooltipText: strings.t("schedule.earlier"); onClicked: root.shiftEntry(entry.index, -30) }
                  Txt { anchors.verticalCenter: parent.verticalCenter; width: Style.space(44); horizontalAlignment: Text.AlignHCenter; text: root.plain(entry.modelData.at) }
                  SmallButton { iconText: "󰅂"; tooltipText: strings.t("schedule.later"); onClicked: root.shiftEntry(entry.index, 30) }
                  Item { width: Style.space(4); height: 1 }
                  // Click steps through the modes, right click steps back.
                  SmallButton {
                    width: Style.space(84)
                    bordered: true
                    text: root.label(entry.modelData.mode)
                    readonly property int at: root.modes.findIndex(function(m) { return m.name === entry.modelData.mode })
                    onClicked: root.setEntryMode(entry.index, root.modes[(at + 1) % root.modes.length].name)
                    onRightClicked: root.setEntryMode(entry.index, root.modes[(at + root.modes.length - 1) % root.modes.length].name)
                  }
                  SmallButton { iconText: "󰅖"; enabled: root.schedule.length > 1; opacity: enabled ? 1 : 0.3; tooltipText: strings.t("schedule.remove"); onClicked: root.removeEntry(entry.index) }
                }
              }
            }
            Item {
              width: parent.width
              visible: root.st.auto === true && root.schedule.length < 8
              implicitHeight: Style.space(30)
              SmallButton { anchors { right: parent.right; rightMargin: root.inset } text: strings.t("schedule.add"); iconText: "󰐕"; iconSize: Style.font.bodySmall; onClicked: root.addEntry() }
            }
          }

          PanelSeparator { foreground: root.foreground }

          Column {
            width: parent.width
            spacing: Style.space(4)
            SliderBlock { key: "texture"; title: strings.t("texture"); value: root.st.texture === undefined ? 40 : root.st.texture }
            SliderBlock { key: "brightness"; title: strings.t("brightness"); minimum: 10; value: root.st.brightness === undefined ? 100 : root.st.brightness }
            Row_ {
              key: "levels"
              title: strings.t("levels")
              ButtonGroup {
                anchors.verticalCenter: parent.verticalCenter
                spacing: Style.space(4)
                focusable: false
                options: root.levelOptions
                value: String(root.st.levels)
                foreground: root.foreground
                background: root.background
                accent: root.accent
                fontFamily: root.fontFamily
                fontSize: Style.font.bodySmall
                onChanged: function(v) { root.send(["levels", v]) }
              }
            }
          }

          PanelSeparator { foreground: root.foreground }

          Column {
            width: parent.width
            visible: root.on && root.windows.length > 0
            PanelSectionHeader { leftPadding: root.inset; bottomPadding: Style.space(4); text: strings.t("windows"); foreground: root.foreground; fontFamily: root.fontFamily }
            Repeater {
              model: root.windows
              delegate: SwitchRow {
                required property var modelData
                key: "win" + modelData.address
                title: root.plain(modelData.title || modelData.class)
                hint: root.plain(modelData.class)
                checked: modelData.color === true
              }
            }
          }

          PanelSeparator { visible: root.on && root.windows.length > 0; foreground: root.foreground }

          Column {
            width: parent.width
            SwitchRow { key: "invert"; title: strings.t("invert"); hint: strings.t("invert.hint"); checked: root.st.invert === true }
            SwitchRow { key: "instant-workspaces"; title: strings.t("instant"); hint: strings.t("instant.hint"); checked: root.st.instant_workspaces === true }
            SwitchRow { key: "true-color-video"; title: strings.t("video"); hint: strings.t("video.hint"); checked: root.st.true_color_video === true }
            Column {
              width: parent.width
              visible: root.more
              SwitchRow { key: "filter-cursor"; title: strings.t("cursor"); hint: strings.t("cursor.hint"); checked: root.st.filter_cursor === true }
              SwitchRow { key: "calm"; title: strings.t("calm"); hint: strings.t("calm.hint"); checked: root.st.calm === true }
              SwitchRow { key: "hold-backlight"; title: strings.t("backlight"); hint: strings.t("backlight.hint"); checked: root.st.hold_backlight === true }
              SwitchRow { key: "autostart"; title: strings.t("autostart"); checked: root.st.autostart === true }
            }
            Row_ {
              key: "more"
              clickable: true
              title: root.more ? strings.t("less") : strings.t("more")
              Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: Style.space(6)
                SmallButton { visible: root.st.customized === true; text: strings.t("reset"); onClicked: root.send(["reset"]) }
                Txt { anchors.verticalCenter: parent.verticalCenter; text: root.more ? "󰅃" : "󰅀"; color: root.dim }
              }
            }
          }
        }
      }
    }
  }
}
