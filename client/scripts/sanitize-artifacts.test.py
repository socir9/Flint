import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile
spec = importlib.util.spec_from_file_location(
    "sanitizer", Path(__file__).with_name("sanitize-artifacts.py")
)
if spec is None or spec.loader is None:
    raise ImportError("Could not load the artifact sanitizer test module")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
class ExportTests(unittest.TestCase):
 def test_profiles_and_secrets_are_not_exported(self):
  with tempfile.TemporaryDirectory() as folder:
   root=Path(folder);(root/"client-A-user-data").mkdir();(root/"client-A-user-data"/"cookies.json").write_text('{"cookie":"private"}')
   (root/"client-A-console.log").write_text("Bearer abc Orbit synthetic account password")
   with zipfile.ZipFile(root/"client-A-trace.zip","w") as z:
    z.writestr("test.trace",json.dumps({"type":"before","params":{"value":"secret typed value"},"password":"private"}))
    z.writestr("resources/response-body",'{"token":"private"}')
   module.export(root,root/"public")
   self.assertFalse((root/"public/client-A-user-data").exists())
   self.assertNotIn("abc",(root/"public/client-A-console.log").read_text())
   with zipfile.ZipFile(root/"public/client-A-trace.zip") as z:
    self.assertEqual(z.namelist(),["test.trace"]);self.assertNotIn("private",z.read("test.trace").decode());self.assertNotIn("secret typed",z.read("test.trace").decode())
 def test_output_must_stay_in_run(self):
  with tempfile.TemporaryDirectory() as root:
   with self.assertRaises(ValueError): module.export(root,Path(root)/"elsewhere")
if __name__=="__main__":unittest.main()
