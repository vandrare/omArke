"""Run with /usr/bin/python3 -B tools/test_icon_picker.py on Omarchy."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/app/src"))
from icon_picker import decode, mask, save, trace


class IconImport(unittest.TestCase):
    def setUp(self):
        self.icon = decode(b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">'
                           b'<circle cx="32" cy="32" r="20" fill="none" stroke="red" stroke-width="8"/></svg>')
        self.png = self.icon.save_to_bufferv("png", [], [])[1]
        self.src = decode(self.png)

    def test_mask(self):
        data = self.src.get_pixels()
        result = mask(self.src, [42, 50, 80], False).get_pixels()
        self.assertEqual(result[3::4], data[3::4])
        self.assertEqual(result[:3], bytes([42, 50, 80]))
        self.assertEqual(self.src.get_pixels(), data)
        inverse = mask(self.src, [0]*3, True).get_pixels()
        self.assertTrue(all(a+b == 255 for a,b in zip(inverse[3::4], data[3::4])))

    def test_trace_png_preserves_hole(self):
        vector = trace(self.src, [1, 2, 3])
        self.assertNotIn(b"<image", vector)
        self.assertIn(b"<path", vector)
        image = decode(vector)
        alpha = image.get_pixels()[3::4]
        self.assertEqual(alpha[0], 0)
        self.assertEqual(alpha[256*512+256], 0)
        self.assertEqual(alpha[256*512+96], 255)
        with tempfile.TemporaryDirectory() as d:
            directory = Path(d)
            name = save(directory, image, vector)
            self.assertEqual((directory/name).with_suffix(".svg").read_bytes(), vector)
            self.assertEqual(decode((directory/name).read_bytes()).get_pixels(), image.get_pixels())

    def test_empty_trace(self):
        with self.assertRaises(ValueError):
            trace(decode(b'<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"/>'), [0]*3)


if __name__ == "__main__":
    unittest.main()
