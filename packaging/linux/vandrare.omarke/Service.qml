import QtQuick
import Quickshell
import Quickshell.Io

Item {
  id: root
  property var shell: null
  property var manifest: null
  property var sender: null
  property string progress: ""
  readonly property string runtimeDir: Quickshell.env("XDG_RUNTIME_DIR") || ""
  SocketServer {
    active: root.runtimeDir.startsWith("/")
    path: root.runtimeDir + "/vandrare.omarke.sock"
    handler: Socket {
      id: client
      onConnectedChanged: {
        if (!connected && root.sender === client) {
          root.sender = null
          root.progress = ""
        }
      }
      parser: SplitParser {
        splitMarker: "\n"
        onRead: function(line) {
          if (!/^(busy|(progress|paused) [0-9]{1,2})$/.test(line)) return
          root.sender = client
          root.progress = line
          expiry.restart()
        }
      }
    }
  }
  Timer { id: expiry; interval: 3000; onTriggered: root.progress = "" }
}
