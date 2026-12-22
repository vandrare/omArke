import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "vandrare.omarke"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight
  property bool popupOpen: false
  property var places: []
  readonly property string app: Quickshell.env("HOME") + "/.local/bin/omarke"
  readonly property var bridge: bar && bar.shell && bar.shell.serviceFor ? bar.shell.serviceFor("vandrare.omarke") : null
  readonly property string progress: bridge ? bridge.progress : ""
  readonly property string statusText: {
    if (!progress) return ""
    if (progress === "busy") return words.t("busy")
    const fields = progress.split(" ")
    return words.t(fields[0]).arg(Commons.I18n.formatNumber(Number(fields[1])))
  }
  property int trashCount: -1
  function helper(file) {
    return decodeURIComponent(String(Qt.resolvedUrl(file)).replace(/^file:\/\//, ""))
  }
  function close() { popupOpen = false }

  Commons.Translations { id: words; directory: Qt.resolvedUrl("i18n") }

  Process {
    id: loadPlaces
    command: ["python3", decodeURIComponent(String(Qt.resolvedUrl("places.py")).replace(/^file:\/\//, ""))]
    stdout: StdioCollector {
      onStreamFinished: {
        try { root.places = JSON.parse(text) }
        catch (e) { root.places = [{section:"error"}] }
      }
    }
  }

  Process {
    id: countTrash
    command: ["gio", "info", "-a", "trash::item-count", "trash:///"]
    stdout: StdioCollector {
      onStreamFinished: {
        const match = /trash::item-count:\s*(\d{1,10})/.exec(text)
        root.trashCount = match ? Number(match[1]) : -1
      }
    }
  }
  Process {
    id: confirmTrash
    command: ["omarchy-menu-select", words.t("confirm"), words.t("cancel"), words.t("delete")]
    stdout: StdioCollector {
      onStreamFinished: {
        if (text.trim() === words.t("delete")) emptyTrash.running = true
      }
    }
  }
  Process {
    id: emptyTrash
    command: ["gio", "trash", "--empty"]
    onExited: function(code) {
      if (code !== 0) Quickshell.execDetached(["notify-send", "omArke", words.t("failed")])
      countTrash.running = true
    }
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: !root.progress ? "" : root.progress === "busy" ? "󰔟" : (root.progress.startsWith("paused") ? " " : " ") + Commons.I18n.formatNumber(Number(root.progress.split(" ")[1])) + "%"
    tooltipText: root.statusText || words.t("tip")
    onPressed: function(b) {
      if (b === Qt.RightButton) {
        root.popupOpen = !root.popupOpen
        if (root.popupOpen) { loadPlaces.running = true; countTrash.running = true }
      } else {
        root.close()
        if (b === Qt.MiddleButton) Quickshell.execDetached([root.app, "--new-window"])
        else Quickshell.execDetached(["python3", root.helper("toggle.py")])
      }
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen && root.places.length > 0
    contentWidth: popup.fittedContentWidth(Style.space(360))
    contentHeight: popup.fittedContentHeight(Math.min(Style.space(480), Math.max(Style.space(48), column.implicitHeight)))
    Flickable {
      anchors.fill: parent
      contentWidth: width
      contentHeight: column.implicitHeight
      clip: true
      boundsBehavior: Flickable.StopAtBounds
      Column {
        id: column
        width: parent.width
        Text {
          width: parent.width
          visible: root.progress !== ""
          textFormat: Text.PlainText
          text: root.statusText
          color: Commons.Color.accent
          font.family: Style.font.family
          font.pixelSize: Style.font.body
        }
        Repeater {
          model: root.places
          delegate: Rectangle {
            id: line
            required property var modelData
            readonly property bool heading: modelData.section !== undefined
            width: column.width
            height: Style.space(30)
            radius: Style.space(5)
            color: mouse.containsMouse ? Qt.alpha(Commons.Color.accent, 0.14) : "transparent"
            Text {
              anchors.fill: parent
              anchors.leftMargin: Style.space(8)
              anchors.rightMargin: Style.space(8)
              verticalAlignment: Text.AlignVCenter
              textFormat: Text.PlainText
              text: line.modelData.key === "trash" && root.trashCount >= 0
                ? words.t("trashCount").arg(Commons.I18n.formatNumber(root.trashCount))
                : line.heading ? (line.modelData.tag || words.t(line.modelData.section)) : (line.modelData.key ? words.t(line.modelData.key) : line.modelData.name)
              elide: Text.ElideMiddle
              color: line.heading ? Commons.Color.accent : Commons.Color.popups.text
              font.family: Style.font.family
              font.pixelSize: Style.font.body
              font.bold: line.heading
            }
            MouseArea {
              id: mouse
              anchors.fill: parent
              enabled: !line.heading
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onClicked: {
                root.close()
                if (line.modelData.key === "empty") confirmTrash.running = true
                else Quickshell.execDetached([root.app, line.modelData.path])
              }
            }
          }
        }
      }
    }
  }
}
