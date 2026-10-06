import importlib.util,json,hashlib,tempfile,unittest,zipfile
from pathlib import Path
spec=importlib.util.spec_from_file_location("repack",Path(__file__).with_name("repack-signed-windows.py"));module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
class RepackTests(unittest.TestCase):
    def test_windows_path_aliases_and_reserved_devices_are_rejected(self):
        for name in ["LICENSE.", "NOTICE ", "NUL.txt", "licenses/AUX", "bad:stream", "COM1.log", "/absolute", "licenses//NOTICE"]:
            with self.subTest(name=name):self.assertFalse(module.valid_path(name))
        self.assertTrue(module.valid_path("licenses/pkg-1.2.3/NOTICE.txt"))
    def fixture(self,root,extra=None):
        files={"orbitchat.exe":b"MZold-client","orbitchat-update.exe":b"MZold-helper","LICENSE":b"license"}
        entries=[{"path":n,"size":len(d),"sha256":hashlib.sha256(d).hexdigest(),"executable":n.endswith(".exe")} for n,d in files.items()]
        files["native-install.json"]=json.dumps({"schema":1,"name":"OrbitChat","runtime":"Rust","version":"0.1.0","files":entries}).encode()
        archive=root/"unsigned.zip"
        with zipfile.ZipFile(archive,"w") as z:
            for n,d in files.items():z.writestr(n,d)
            if extra:z.writestr(extra,b"bad")
        signed=root/"signed";signed.mkdir();(signed/"orbitchat.exe").write_bytes(b"MZsigned-client-certificate");(signed/"orbitchat-update.exe").write_bytes(b"MZsigned-helper-certificate")
        return archive,signed
    def test_only_signed_executables_change_and_inventory_tracks_actual_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);unsigned,signed=self.fixture(root);out=root/"final.zip";module.repack(unsigned,signed,out)
            with zipfile.ZipFile(out) as z:
                self.assertEqual(z.read("LICENSE"),b"license")
                inv=json.loads(z.read("native-install.json"))
                self.assertNotIn("native-install.json",[i["path"] for i in inv["files"]])
                for i in inv["files"]:
                    data=z.read(i["path"]);self.assertEqual(i["size"],len(data));self.assertEqual(i["sha256"],hashlib.sha256(data).hexdigest())
            before=out.read_bytes()
            with self.assertRaises(ValueError):module.repack(unsigned,signed,out)
            self.assertEqual(out.read_bytes(),before)
    def test_traversal_case_duplicates_and_unowned_files_are_rejected(self):
        for extra in ["../escape", "OrbitChat.exe", "unowned.txt", "C:/escape", "lib\\escape", "LICENSE.", "NUL.txt", "licenses/AUX", "licenses/NOTICE "]:
            with self.subTest(extra=extra),tempfile.TemporaryDirectory() as temp:
                root=Path(temp);unsigned,signed=self.fixture(root,extra)
                with self.assertRaises(ValueError):module.repack(unsigned,signed,root/"final.zip")
    def test_unexpected_signed_files_are_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);unsigned,signed=self.fixture(root)
            (signed/"unexpected.dll").write_bytes(b"replacement")
            with self.assertRaises(ValueError):module.repack(unsigned,signed,root/"final.zip")
    def test_missing_original_executable_is_rejected_before_writing(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);unsigned,signed=self.fixture(root)
            with zipfile.ZipFile(unsigned) as z:files={n:z.read(n) for n in z.namelist()}
            del files["orbitchat-update.exe"]
            inventory=json.loads(files["native-install.json"])
            inventory["files"]=[i for i in inventory["files"] if i["path"]!="orbitchat-update.exe"]
            files["native-install.json"]=json.dumps(inventory).encode()
            with zipfile.ZipFile(unsigned,"w") as z:
                for n,d in files.items():z.writestr(n,d)
            output=root/"final.zip"
            with self.assertRaises(ValueError):module.repack(unsigned,signed,output)
            self.assertFalse(output.exists())
    def test_malformed_inventory_and_stale_unsigned_hash_are_rejected(self):
        for mutation in ["hash", "size", "executable", "version", "schema"]:
            with self.subTest(mutation=mutation),tempfile.TemporaryDirectory() as temp:
                root=Path(temp);unsigned,signed=self.fixture(root)
                with zipfile.ZipFile(unsigned) as z:files={n:z.read(n) for n in z.namelist()}
                inventory=json.loads(files["native-install.json"])
                if mutation=="hash":inventory["files"][0]["sha256"]="0"*64
                if mutation=="size":inventory["files"][0]["size"]=True
                if mutation=="executable":inventory["files"][0]["executable"]="false"
                if mutation=="version":inventory["version"]=""
                if mutation=="schema":inventory["schema"]=True
                files["native-install.json"]=json.dumps(inventory).encode()
                with zipfile.ZipFile(unsigned,"w") as z:
                    for n,d in files.items():z.writestr(n,d)
                with self.assertRaises(ValueError):module.repack(unsigned,signed,root/"final.zip")
if __name__=="__main__":unittest.main()
