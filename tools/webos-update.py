"""Prepare the Native Homebrew catalog from an immutable, already published ARM package."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

APP = "com.nuvionative.app"
REPO = "gabrielsilvagabi07-bot/nuvio-Native"
RAW = "https://raw.githubusercontent.com/" + REPO


def generate(commit, version, output):
    if not re.fullmatch("[a-f0-9]{40}", commit) or not re.fullmatch(r"(0|[1-9]\d*)(\.(0|[1-9]\d*)){2}", version):
        raise ValueError("Expected the full Git commit and a stable x.y.z version")
    name = f"{APP}_{version}_arm.ipk"
    url = f"{RAW}/{commit}/{name}"
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / name
        subprocess.run(["curl", "--proto", "=https", "-fsSL", "--max-time", "120", url, "-o", path], check=True)
        for field, expected in (("Package", APP), ("Architecture", "arm"), ("Version", version)):
            if subprocess.check_output(["dpkg-deb", "-f", path, field], text=True).strip() != expected:
                raise ValueError(f"Incorrect IPK {field}")
        with path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        size = path.stat().st_size
    manifest = dict(id=APP, title="Nuvio Native", version=version, type="native",
                    appDescription="Nuvio Native para LG webOS", rootRequired=False,
                    sourceUrl=f"https://github.com/{REPO}/tree/source/{version}",
                    iconUri=f"{RAW}/webos-updates/icon.png", ipkUrl=url,
                    ipkHash={"sha256": digest}, ipkSize=size)
    package = dict(id=APP, title=manifest["title"], iconUri=manifest["iconUri"],
                   manifestUrl=f"{RAW}/webos-updates/manifest.json", manifest=manifest,
                   shortDescription=manifest["appDescription"], category="video")
    output.mkdir(exist_ok=True, parents=True)
    for filename, content in (("manifest", manifest), ("apps", dict(packages=[package]))):
        (output / (filename + ".json")).write_text(json.dumps(content, indent=2) + "\n")
    (output / "icon.png").write_bytes((Path(__file__).resolve().parents[1] / "pkg/icon.png").read_bytes())


if __name__ == "__main__":
    generate(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
