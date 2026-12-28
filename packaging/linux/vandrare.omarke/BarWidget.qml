import QtQuick
import Qt5Compat.GraphicalEffects
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Sizing.js" as Sizing

BarWidget {
  id: root
  moduleName: "vandrare.omarke"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight
  property bool popupOpen: false
  property var places: []
  property var preferences: ({})
  readonly property var sizes: Sizing.resolve(preferences, Style.font.baseSize)
  readonly property int actionSize: Math.max(Style.space(22), sizes.toolbar + 6)
  readonly property int rowHeight: Math.max(Style.space(24), sizes.icon + 8,
                                           Math.ceil(Math.max(sizes.sidebar, sizes.footer) * 1.5))
  onSizesChanged: restingHeight = 0

  FileView {
    path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/omarke/settings.json"
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      try {
        const data = JSON.parse(text())
        root.preferences = data || {}
      } catch (e) { root.preferences = {} }
    }
    onLoadFailed: root.preferences = {}
  }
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
  property var capacities: ({})
  property string page: "places"
  property bool moreRecent: false
  property int restingHeight: 0
  function holdHeight() {
    if (!restingHeight) restingHeight = popup.contentHeight
  }
  function togglePage(name) {
    holdHeight()
    page = page === name ? "places" : name
  }
  readonly property var icons: ({
    home: "", downloads: "", documents: "", pictures: "", videos: "",
    music: "", desktop: "", recent: "", drive: "󰋊", network: "",
    favorites: "", tag: "", trash: ""
  })
  readonly property var visibleRows: {
    let out = [], extra = [], section = "", n = 0
    for (let item of places) {
      if (item.section !== undefined) section = item.section
      const group = section === "" ? "tags" : section === "favorites" ? "favorites" : "places"
      if (group !== "places") {
        if (group === page) extra.push(item)
        continue
      }
      if (item.icon === "recent" && ++n > 5 && !moreRecent) continue
      out.push(item)
    }
    return extra.concat(out)
  }
  function sizeText(value) {
    const units = ["B", "KB", "MB", "GB", "TB", "PB"]
    let n = value, index = 0
    while (n >= 1024 && index < units.length - 1) { n /= 1024; index++ }
    return Commons.I18n.formatNumber(n, index ? 1 : 0) + " " + units[index]
  }
  function close() { popupOpen = false }
  function openPath(path) {
    close()
    Quickshell.execDetached([root.app, path])
  }
  onPageChanged: scroll.contentY = 0
  onPopupOpenChanged: {
    if (!popupOpen) return
    places = []
    restingHeight = 0
    page = "places"
    moreRecent = false
    scroll.contentY = 0
    loadPlaces.running = true
    countTrash.running = true
    if (!usage.running) {
      capacities = ({})
      usage.running = true
    }
  }

  Process {
    id: usage
    command: ["python3", root.helper("places.py"), "--capacity"]
    stdout: SplitParser {
      onRead: function(data) {
        try {
          const row = JSON.parse(data)
          if (row.total > 0 && row.free >= 0 && row.free <= row.total)
            root.capacities = Object.assign({}, root.capacities, { [row.path]: row })
        } catch (e) { /* Keep unavailable drives navigable. */ }
      }
    }
  }

  Commons.Translations { id: words; directory: Qt.resolvedUrl("i18n") }

  Process {
    id: loadPlaces
    command: ["python3", root.helper("places.py")]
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
    fontSize: Math.min(barSize - 2, root.progress ? root.sizes.sidebar : root.sizes.toolbar)
    text: !root.progress ? "" : root.progress === "busy" ? "󰔟" : (root.progress.startsWith("paused") ? " " : " ") + Commons.I18n.formatNumber(Number(root.progress.split(" ")[1])) + "%"
    tooltipText: root.statusText || words.t("tip")
    onPressed: function(b) {
      if (b === Qt.RightButton) {
        root.popupOpen = !root.popupOpen
      } else {
        root.close()
        if (b === Qt.MiddleButton) Quickshell.execDetached([root.app, "--new-window"])
        else Quickshell.execDetached(["python3", root.helper("toggle.py")])
      }
    }
  }

  component Label: Text {
    textFormat: Text.PlainText
    font.family: Style.font.family
    font.pixelSize: root.sizes.sidebar
    color: Commons.Color.popups.text
    verticalAlignment: Text.AlignVCenter
    elide: Text.ElideMiddle
    maximumLineCount: 1
  }

  component Action: Rectangle {
    id: action
    required property string glyph
    required property string title
    property bool selected: false
    signal triggered()
    width: root.actionSize
    height: width
    radius: Style.space(4)
    color: hit.containsMouse || selected ? Qt.alpha(Commons.Color.accent, 0.18) : "transparent"
    Accessible.name: title
    Accessible.role: Accessible.Button
    Label {
      anchors.centerIn: parent
      color: action.selected ? Commons.Color.accent : Qt.alpha(Commons.Color.popups.text, 0.65)
      text: action.glyph
      font.pixelSize: root.sizes.toolbar
    }
    MouseArea {
      id: hit
      hoverEnabled: true
      anchors.fill: parent
      cursorShape: Qt.PointingHandCursor
      onClicked: action.triggered()
    }
  }

  component Place: Rectangle {
    id: place
    property string customIcon: ""
    property bool accentIcon: false
    required property string icon
    required property string label
    property string trailing: ""
    signal picked()
    width: parent.width
    height: root.rowHeight
    radius: Style.space(4)
    color: pointer.containsMouse ? Qt.alpha(Commons.Color.accent, 0.14) : "transparent"
    Label {
      id: symbol
      anchors.left: parent.left
      anchors.leftMargin: Style.space(8)
      height: parent.height
      width: root.sizes.icon
      horizontalAlignment: Text.AlignHCenter
      font.pixelSize: root.sizes.icon
      color: Qt.alpha(Commons.Color.popups.text, 0.69)
      text: art.status === Image.Ready ? "" : place.icon
      Image {
        id: art
        anchors.centerIn: parent
        width: parent.width
        height: width
        source: place.customIcon
        asynchronous: true
        fillMode: Image.PreserveAspectFit
        layer.enabled: place.accentIcon
        layer.effect: ColorOverlay { color: Commons.Color.accent }
      }
    }
    Label {
      anchors.left: symbol.right
      anchors.leftMargin: Style.space(8)
      anchors.right: detail.left
      anchors.rightMargin: Style.space(6)
      height: parent.height
      text: place.label
    }
    Label {
      id: detail
      anchors.right: parent.right
      anchors.rightMargin: Style.space(8)
      height: parent.height
      font.pixelSize: root.sizes.footer
      color: Qt.alpha(Commons.Color.popups.text, 0.55)
      text: place.trailing
    }
    MouseArea {
      id: pointer
      anchors.fill: parent
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onClicked: place.picked()
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen && root.places.length > 0
    contentWidth: popup.fittedContentWidth(Math.max(Style.space(300), root.sizes.sidebar * 20, root.sizes.header * 7 + root.actionSize * 4))
    contentHeight: root.restingHeight || popup.fittedContentHeight(column.implicitHeight)
    Flickable {
      id: scroll
      anchors.fill: parent
      contentWidth: width
      contentHeight: column.implicitHeight
      clip: true
      boundsBehavior: Flickable.StopAtBounds
      Column {
        id: column
        width: parent.width
        spacing: Style.space(6)
        Item {
          width: parent.width
          height: Math.max(root.actionSize, Math.ceil(root.sizes.header * 1.5))
          Label {
            id: brand
            text: ""
            font.pixelSize: root.sizes.toolbar
            color: Commons.Color.accent
            height: parent.height
          }
          Label {
            anchors.left: brand.right
            anchors.leftMargin: Style.space(6)
            height: parent.height
            text: "omArke"
            font.pixelSize: root.sizes.header
          }
          Row {
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            Action {
              visible: root.places.some(r => r.section === "favorites")
              title: words.t("favorites")
              glyph: root.icons.favorites
              selected: root.page === "favorites"
              onTriggered: root.togglePage("favorites")
            }
            Action {
              visible: root.places.some(r => !!r.tag)
              title: words.t("tags")
              glyph: root.icons.tag
              selected: root.page === "tags"
              onTriggered: root.togglePage("tags")
            }
            Action {
              glyph: "+"
              title: words.t("new")
              onTriggered: root.openPath("--new-window")
            }
          }
        }
        PanelSeparator { width: parent.width }
        Label {
          width: parent.width
          visible: root.progress !== ""
          text: root.statusText
          color: Commons.Color.accent
        }
        Repeater {
          model: root.visibleRows
          delegate: Column {
            id: line
            required property var modelData
            readonly property bool heading: modelData.section !== undefined
            readonly property bool expand: modelData.section === "recent" && root.places.filter(r => r.icon === "recent").length > 5
            readonly property var usageData: modelData.drive ? root.capacities[modelData.path] : null
            width: column.width
            spacing: Style.space(2)
            Item {
              visible: line.heading
              width: parent.width
              height: sectionLabel.implicitHeight
              PanelSectionHeader {
                id: sectionLabel
                fontSize: root.sizes.sidebar
                width: parent.width - Math.max(Style.space(20), root.sizes.sidebar + 4)
                text: line.heading ? (line.modelData.tag || words.t(line.modelData.section)) : ""
                elide: Text.ElideRight
              }
              Label {
                visible: line.expand
                anchors.right: parent.right
                text: root.moreRecent ? "" : ""
                color: Commons.Color.accent
              }
              MouseArea {
                anchors.fill: parent
                enabled: line.expand
                cursorShape: Qt.PointingHandCursor
                onClicked: { root.holdHeight(); root.moreRecent = !root.moreRecent }
              }
            }
            Place {
              visible: !line.heading
              customIcon: line.modelData.customIcon || ""
              accentIcon: !!line.modelData.accentIcon
              icon: root.icons[line.modelData.icon || line.modelData.key] || ""
              label: line.modelData.key ? words.t(line.modelData.key) : (line.modelData.name || "")
              onPicked: root.openPath(line.modelData.path)
            }
            Item {
              visible: !!line.modelData.drive
              width: parent.width
              height: freeLabel.implicitHeight
              Rectangle {
                anchors.left: parent.left
                anchors.right: freeLabel.left
                anchors.rightMargin: Style.space(6)
                anchors.verticalCenter: parent.verticalCenter
                height: Style.space(3)
                radius: height / 2
                color: Qt.alpha(Commons.Color.popups.text, 0.15)
                Rectangle {
                  height: parent.height
                  radius: parent.radius
                  width: line.usageData ? parent.width * (1 - line.usageData.free / line.usageData.total) : 0
                  color: Commons.Color.accent
                }
              }
              Label {
                id: freeLabel
                anchors.right: parent.right
                text: line.usageData ? words.t("free").arg(root.sizeText(line.usageData.free)) : "—"
                font.pixelSize: root.sizes.footer
                color: Qt.alpha(Commons.Color.popups.text, 0.55)
              }
            }
          }
        }
        PanelSeparator { width: parent.width }
        Item {
          width: parent.width
          height: Math.max(root.rowHeight, root.actionSize)
          Place {
            width: parent.width - emptyAction.width
            label: words.t("trash")
            icon: root.icons.trash
            trailing: root.trashCount < 0 ? "" : Commons.I18n.formatNumber(root.trashCount)
            onPicked: root.openPath("trash:///")
          }
          Action {
            id: emptyAction
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            glyph: ""
            title: words.t("empty")
            onTriggered: {
              root.close()
              confirmTrash.running = true
            }
          }
        }
        Label {
          width: parent.width
          readonly property var disk: root.capacities["/"]
          text: root.icons.drive + "  " + (disk ? words.t("summary").arg(root.sizeText(disk.free)).arg(root.sizeText(disk.total)) : words.t("root"))
          color: Qt.alpha(Commons.Color.popups.text, 0.55)
          font.pixelSize: root.sizes.footer
          MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.openPath("/")
          }
        }
      }
    }
  }
}
