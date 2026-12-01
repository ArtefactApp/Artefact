import sys
import tempfile
import unittest
from pathlib import Path

# Allow running this test both from the repository root and with unittest discovery.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import apply as i18n_apply


class ApplyTranslationsTest(unittest.TestCase):
    def test_resource_directory_points_to_this_repository(self):
        expected = Path(__file__).resolve().parents[2] / "android/app/src/main/res"
        self.assertEqual(expected, i18n_apply.RES)

    def test_android_string_escaping(self):
        self.assertEqual("A &amp; B \\'quote\\' \\"word\\"", i18n_apply.esc("A & B 'quote' \"word\""))
        self.assertEqual("\\@reference", i18n_apply.esc("@reference"))
        self.assertEqual("\\?reference", i18n_apply.esc("?reference"))

    def test_apply_adds_strings_and_plural_resources(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            translations = root / "translations.py"
            translations.write_text(
                "T = {'vi': {'hello': 'Xin chào & bạn', 'count': {'one': '%d mục', 'other': '%d mục'}}}\n",
                encoding="utf-8",
            )
            original = i18n_apply.RES
            i18n_apply.RES = root / "res"
            try:
                i18n_apply.apply(str(translations), replace=False)
                output = (root / "res/values-vi/strings.xml").read_text(encoding="utf-8")
                self.assertIn('<string name="hello">Xin chào &amp; bạn</string>', output)
                self.assertIn('<plurals name="count">', output)
                i18n_apply.apply(str(translations), replace=False)
                self.assertEqual(1, output.count('name="hello"'))
            finally:
                i18n_apply.RES = original


if __name__ == "__main__":
    unittest.main()
