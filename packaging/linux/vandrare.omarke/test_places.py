from pathlib import Path
import unittest
from places import rows


class Places(unittest.TestCase):
    def test_names_are_data(self):
        path = '/example/<img src="test"> $(example)'
        items = list(rows('/home/test', {'folder_tags':[{'name':'<b>tag</b>', 'paths':[path,path,'--invalid']}]}, []))
        self.assertEqual(items[-1], {'path':path, 'name':path})
        self.assertEqual(items[-2]['tag'], '<b>tag</b>')
        widget = Path(__file__).with_name('BarWidget.qml').read_text()
        self.assertIn('textFormat: Text.PlainText',widget)
        self.assertIn('execDetached([root.app, line.modelData.path])',widget)
        self.assertIn('tooltipText: root.statusText || words.t("tip")',widget)

    def test_mounts_and_duplicates(self):
        items = list(rows('/home/test', {'recent':['/path','/path']},
            [r'//host/share /mnt/My\040Files cifs rw', '/dev/sdb /run/media/test/USB ext4 rw']))
        self.assertEqual(sum(r.get('path')=='/path' for r in items),1)
        self.assertIn({'section':'drives','tag':''},items)
        self.assertEqual(items[-2],{'section':'network','tag':''})
        self.assertEqual(items[-1]['path'],'/mnt/My Files')


class Toggle(unittest.TestCase):
    def test_only_omarke_and_never_title(self):
        from toggle import choose
        self.assertEqual(choose([{"class":"other","title":"omarke","address":"0x1"}],"0x1",1),[])
        self.assertEqual(choose([{"class":"omarke","address":"bad input"}],"",1),[])

    def test_hide_restore_focus(self):
        from toggle import choose
        w = {"class":"omarke","address":"0x123","workspace":{"id":2,"name":"2"}}
        self.assertIn('special:omarke',choose([w],"0x123",2)[0])
        self.assertIn('focus',choose([w],"0x456",2)[0])
        w["workspace"]={"id":-4,"name":"special:omarke"}
        restore = choose([w],"",5)
        self.assertIn('workspace = "5"',restore[0])
        self.assertIn("focus",restore[1])
