import os
import re
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / "web-bans-test" / "repo"
PIN = re.search(r"^\[pin\]\n(?:[^\[\n].*\n?)*", (ROOT / ".gatekeeper/config.toml").read_text(), re.M).group(0)
BANNED = {
    "web/src/look.css": "body { color: red; }\n",
    "web/src/inline.ts": 'export const html = `<p style="color:red">x</p>`;\n',
    "web/src/write.ts": "export function paint(el: HTMLElement): void {\n  el.style.color = \"red\";\n}\n",
    "web/src/inner.ts": "export function fill(el: Element): void {\n  el.innerHTML = \"<b>x</b>\";\n}\n",
    "web/src/make.ts": "export const box = document.createElement(\"div\");\n",
    "web/src/klass.ts": "export function mark(el: Element): void {\n  el.className = \"x\";\n}\n",
    "web/src/react.ts": 'import { createRoot } from "react-dom/client";\nexport { createRoot };\n',
    "web/src/lit.ts": 'import { html } from "lit";\nexport { html };\n',
    "web/package.json": '{ "dependencies": { "@jirathip-dev/blocks": "2.2.0", "vue": "3.5.0" } }\n',
    "packs/example/web/pane.ts": "export function fill(el: Element): void {\n  el.innerHTML = \"x\";\n}\n",
}


def run(*args):
    return subprocess.run(args, cwd=REPO, capture_output=True, text=True)


def arch(files):
    shutil.rmtree(REPO, ignore_errors=True)
    toml = re.sub(r"^generated? = .*\n", "", (ROOT / ".drover/arch.toml").read_text(), flags=re.M)
    for path, text in {**files, ".drover/arch.toml": toml}.items():
        (REPO / path).parent.mkdir(parents=True, exist_ok=True)
        (REPO / path).write_text(text)
    (REPO / ".gatekeeper").mkdir(exist_ok=True)
    (REPO / ".gatekeeper/config.toml").write_text(f'packs = ["core"]\nintegration = "staging"\n\n{PIN}')
    shutil.copy(ROOT / ".gatekeeper/run", REPO / ".gatekeeper/run")
    run("git", "init", "-q")
    run("git", "add", "-A")
    run("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "t")
    return run("sh", ".gatekeeper/run", "check", "--gate", "core/arch")


class WebBans(unittest.TestCase):
    def test_each_banned_pattern_fails_the_arch_gate(self):
        for path, text in BANNED.items():
            with self.subTest(path=path):
                result = arch({path: text})
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn(f"{path}:", result.stdout + result.stderr)

    def test_web_src_as_it_is_passes(self):
        files = {str(p.relative_to(ROOT)): p.read_text() for p in (ROOT / "web/src").rglob("*") if p.is_file()}
        files["web/package.json"] = (ROOT / "web/package.json").read_text()
        result = arch(files)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_design_folder_is_outside_the_ban(self):
        result = arch({"docs/design/x/look.css": "body { color: red; }\n", "docs/design/x/a.html": '<p style="x" class="y">a</p>\n'})
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
