#!/usr/bin/env python3
"""Package release binaries for GitHub Releases, npm, PyPI and Homebrew.

Every package is built from the same release archives, so all channels ship identical
binaries. Versions, descriptions and links come from Cargo.toml. Typical flow (see
.github/workflows/release.yml):

    release.py check-tag v1.2.3
    release.py archive --target T --binary target/T/release/combicode --out dist
    release.py checksums --dist dist
    release.py npm     --dist dist --out dist/npm
    release.py wheels  --dist dist --out dist/wheels
    release.py formula --dist dist > combicode.rb
"""

from __future__ import annotations

import argparse
import base64
import csv
import hashlib
import io
import json
import re
import shutil
import stat
import sys
import tarfile
import tomllib
import zipfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NPM_SCOPE = "@aaurelions"
# Homebrew rejects formulae with longer descriptions.
MAX_DESCRIPTION = 79


@dataclass(frozen=True)
class Package:
    """The [package] table of Cargo.toml, the single source of package metadata."""

    name: str
    version: str
    description: str
    author: str
    license: str
    repository: str
    keywords: tuple[str, ...]

    @classmethod
    def load(cls) -> Package:
        with open(ROOT / "Cargo.toml", "rb") as manifest:
            table = tomllib.load(manifest)["package"]
        package = cls(
            name=table["name"],
            version=table["version"],
            description=table["description"],
            author=", ".join(table["authors"]),
            license=table["license"],
            repository=table["repository"],
            keywords=tuple(table["keywords"]),
        )
        if not re.fullmatch(r"\d+\.\d+\.\d+", package.version):
            sys.exit(f"Cargo.toml version {package.version!r} is not MAJOR.MINOR.PATCH")
        if len(package.description) > MAX_DESCRIPTION:
            sys.exit(f"Cargo.toml description is longer than {MAX_DESCRIPTION} characters")
        return package

    @property
    def tag(self) -> str:
        return f"v{self.version}"


PACKAGE = Package.load()


@dataclass(frozen=True)
class PackedFile:
    """A file inside an archive."""

    name: str
    data: bytes
    executable: bool = False

    @property
    def mode(self) -> int:
        return 0o755 if self.executable else 0o644


@dataclass(frozen=True)
class Target:
    triple: str
    npm_os: str
    npm_cpu: str
    wheel_tags: tuple[str, ...]
    brew: tuple[str, str] | None  # (on_macos/on_linux, on_arm/on_intel)

    @property
    def windows(self) -> bool:
        return self.npm_os == "win32"

    @property
    def executable(self) -> str:
        return f"{PACKAGE.name}.exe" if self.windows else PACKAGE.name

    @property
    def archive(self) -> str:
        return f"{PACKAGE.name}-{self.triple}.{'zip' if self.windows else 'tar.gz'}"

    @property
    def npm_dir(self) -> str:
        return f"{PACKAGE.name}-{self.npm_os}-{self.npm_cpu}"

    @property
    def npm_package(self) -> str:
        # Scoped: npm's spam filter rejects new unscoped names that resemble each other.
        return f"{NPM_SCOPE}/{self.npm_dir}"


def _linux_tags(arch: str) -> tuple[str, ...]:
    # The Linux binaries are statically linked with musl, so they run on glibc and musl.
    return (f"manylinux_2_17_{arch}", f"manylinux2014_{arch}", f"musllinux_1_1_{arch}")


TARGETS = (
    Target("x86_64-unknown-linux-musl", "linux", "x64", _linux_tags("x86_64"), ("linux", "intel")),
    Target("aarch64-unknown-linux-musl", "linux", "arm64", _linux_tags("aarch64"), ("linux", "arm")),
    Target("x86_64-apple-darwin", "darwin", "x64", ("macosx_10_12_x86_64",), ("macos", "intel")),
    Target("aarch64-apple-darwin", "darwin", "arm64", ("macosx_11_0_arm64",), ("macos", "arm")),
    Target("x86_64-pc-windows-msvc", "win32", "x64", ("win_amd64",), None),
    Target("aarch64-pc-windows-msvc", "win32", "arm64", ("win_arm64",), None),
)


def find_target(triple: str) -> Target:
    for target in TARGETS:
        if target.triple == triple:
            return target
    sys.exit(f"unsupported target {triple}; expected one of {', '.join(t.triple for t in TARGETS)}")


def available(dist: Path) -> list[tuple[Target, Path]]:
    found = [(t, dist / t.archive) for t in TARGETS if (dist / t.archive).is_file()]
    if not found:
        sys.exit(f"no release archives found in {dist}")
    return found


def read_binary(target: Target, archive: Path) -> bytes:
    if target.windows:
        with zipfile.ZipFile(archive) as zf:
            return zf.read(target.executable)
    with tarfile.open(archive, "r:gz") as tf:
        member = tf.extractfile(target.executable)
        if member is None:
            sys.exit(f"{archive} does not contain {target.executable}")
        return member.read()


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_zip(destination: Path, files: list[PackedFile]) -> None:
    with zipfile.ZipFile(destination, "w", zipfile.ZIP_DEFLATED) as zf:
        for file in files:
            info = zipfile.ZipInfo(file.name)  # A fixed date keeps archives reproducible.
            info.external_attr = (stat.S_IFREG | file.mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(info, file.data)


def write_tar(destination: Path, files: list[PackedFile]) -> None:
    with tarfile.open(destination, "w:gz") as tf:
        for file in files:
            info = tarfile.TarInfo(file.name)
            info.size = len(file.data)
            info.mode = file.mode
            tf.addfile(info, io.BytesIO(file.data))


def write_json(path: Path, data: dict) -> None:
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def cmd_version(_: argparse.Namespace) -> None:
    print(PACKAGE.version)


def cmd_check_tag(args: argparse.Namespace) -> None:
    if args.tag != PACKAGE.tag:
        sys.exit(f"tag {args.tag} does not match the version in Cargo.toml ({PACKAGE.tag})")


def cmd_archive(args: argparse.Namespace) -> None:
    target = find_target(args.target)
    args.out.mkdir(parents=True, exist_ok=True)
    destination = args.out / target.archive
    files = [
        PackedFile(target.executable, args.binary.read_bytes(), executable=True),
        *(PackedFile(name, (ROOT / name).read_bytes()) for name in ("LICENSE", "README.md")),
    ]
    write = write_zip if target.windows else write_tar
    write(destination, files)
    print(destination)


def cmd_checksums(args: argparse.Namespace) -> None:
    lines = [f"{sha256(archive)}  {archive.name}" for _, archive in available(args.dist)]
    destination = args.dist / "SHA256SUMS"
    destination.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(destination)


def npm_manifest(name: str, description: str) -> dict:
    """The package.json fields that every npm package shares."""
    return {
        "name": name,
        "version": PACKAGE.version,
        "description": description,
        "homepage": f"{PACKAGE.repository}#readme",
        "bugs": f"{PACKAGE.repository}/issues",
        "repository": {"type": "git", "url": f"git+{PACKAGE.repository}.git"},
        "license": PACKAGE.license,
        "author": PACKAGE.author,
    }


def write_npm_platform_package(package: Path, target: Target, binary: bytes) -> None:
    executable = package / "bin" / target.executable
    executable.parent.mkdir(parents=True)
    executable.write_bytes(binary)
    executable.chmod(0o755)
    shutil.copy(ROOT / "LICENSE", package)
    (package / "README.md").write_text(
        f"# {target.npm_package}\n\nThe `{target.triple}` binary of [{PACKAGE.name}]({PACKAGE.repository}). "
        f"Install `{PACKAGE.name}` instead of this package.\n",
        encoding="utf-8",
    )
    manifest = npm_manifest(target.npm_package, f"The {target.triple} binary of {PACKAGE.name}") | {
        "os": [target.npm_os],
        "cpu": [target.npm_cpu],
        "files": [f"bin/{target.executable}"],
        "preferUnplugged": True,
    }
    write_json(package / "package.json", manifest)


def write_npm_main_package(package: Path) -> None:
    shutil.copytree(ROOT / "npm" / PACKAGE.name, package)
    for name in ("LICENSE", "README.md"):
        shutil.copy(ROOT / name, package)
    template = json.loads((package / "package.json").read_text(encoding="utf-8"))
    manifest = npm_manifest(PACKAGE.name, PACKAGE.description) | {
        "keywords": list(PACKAGE.keywords),
        **template,
        "optionalDependencies": {target.npm_package: PACKAGE.version for target in TARGETS},
    }
    write_json(package / "package.json", manifest)


def cmd_npm(args: argparse.Namespace) -> None:
    if args.out.exists():
        shutil.rmtree(args.out)
    for target, archive in available(args.dist):
        package = args.out / target.npm_dir
        write_npm_platform_package(package, target, read_binary(target, archive))
        print(package)
    main_package = args.out / PACKAGE.name
    write_npm_main_package(main_package)
    print(main_package)


def wheel_metadata() -> str:
    headers = [
        "Metadata-Version: 2.4",
        f"Name: {PACKAGE.name}",
        f"Version: {PACKAGE.version}",
        f"Summary: {PACKAGE.description}",
        f"Author: {PACKAGE.author}",
        f"License-Expression: {PACKAGE.license}",
        "License-File: LICENSE",
        f"Project-URL: Homepage, {PACKAGE.repository}",
        f"Project-URL: Issues, {PACKAGE.repository}/issues",
        f"Keywords: {','.join(PACKAGE.keywords)}",
        "Classifier: Environment :: Console",
        "Classifier: Topic :: Software Development",
        "Description-Content-Type: text/markdown",
    ]
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    return "\n".join([*headers, "", readme])


def wheel_record(files: list[PackedFile], name: str) -> PackedFile:
    """The RECORD file, which lists every file of the wheel including itself."""
    record = io.StringIO()
    writer = csv.writer(record, lineterminator="\n")
    for file in files:
        digest = base64.urlsafe_b64encode(hashlib.sha256(file.data).digest()).rstrip(b"=").decode()
        writer.writerow([file.name, f"sha256={digest}", len(file.data)])
    writer.writerow([name, "", ""])
    return PackedFile(name, record.getvalue().encode())


def cmd_wheels(args: argparse.Namespace) -> None:
    args.out.mkdir(parents=True, exist_ok=True)
    metadata = wheel_metadata().encode()
    license_text = (ROOT / "LICENSE").read_bytes()
    stem = f"{PACKAGE.name}-{PACKAGE.version}"
    dist_info = f"{stem}.dist-info"
    for target, archive in available(args.dist):
        wheel = [
            "Wheel-Version: 1.0",
            f"Generator: {PACKAGE.name} release.py",
            "Root-Is-Purelib: false",
            *(f"Tag: py3-none-{tag}" for tag in target.wheel_tags),
        ]
        binary = read_binary(target, archive)
        files = [
            PackedFile(f"{stem}.data/scripts/{target.executable}", binary, executable=True),
            PackedFile(f"{dist_info}/METADATA", metadata),
            PackedFile(f"{dist_info}/WHEEL", "\n".join([*wheel, ""]).encode()),
            PackedFile(f"{dist_info}/licenses/LICENSE", license_text),
        ]
        files.append(wheel_record(files, f"{dist_info}/RECORD"))
        destination = args.out / f"{stem}-py3-none-{'.'.join(target.wheel_tags)}.whl"
        write_zip(destination, files)
        print(destination)


def cmd_formula(args: argparse.Namespace) -> None:
    blocks: dict[str, list[str]] = {"macos": [], "linux": []}
    for target, archive in available(args.dist):
        if target.brew is None:
            continue
        system, cpu = target.brew
        url = f"{PACKAGE.repository}/releases/download/{PACKAGE.tag}/{target.archive}"
        blocks[system].append(f'    on_{cpu} do\n      url "{url}"\n      sha256 "{sha256(archive)}"\n    end')
    sections = "\n\n".join(
        f"  on_{system} do\n" + "\n".join(entries) + "\n  end" for system, entries in blocks.items() if entries
    )
    print(
        f'''class {PACKAGE.name.capitalize()} < Formula
  desc "{PACKAGE.description}"
  homepage "{PACKAGE.repository}"
  version "{PACKAGE.version}"
  license "{PACKAGE.license}"

{sections}

  def install
    bin.install "{PACKAGE.name}"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/{PACKAGE.name} --version")
  end
end'''
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)

    commands.add_parser("version", help="print the version from Cargo.toml").set_defaults(run=cmd_version)

    check_tag = commands.add_parser("check-tag", help="fail unless a release tag matches Cargo.toml")
    check_tag.add_argument("tag")
    check_tag.set_defaults(run=cmd_check_tag)

    archive = commands.add_parser("archive", help="create the release archive for one target")
    archive.add_argument("--target", required=True)
    archive.add_argument("--binary", type=Path, required=True)
    archive.add_argument("--out", type=Path, required=True)
    archive.set_defaults(run=cmd_archive)

    for name, run, help_text in [
        ("npm", cmd_npm, "create the npm packages"),
        ("wheels", cmd_wheels, "create the Python wheels"),
    ]:
        command = commands.add_parser(name, help=help_text)
        command.add_argument("--dist", type=Path, required=True, help="directory with release archives")
        command.add_argument("--out", type=Path, required=True)
        command.set_defaults(run=run)

    for name, run, help_text in [
        ("formula", cmd_formula, "print the Homebrew formula"),
        ("checksums", cmd_checksums, "write SHA256SUMS for the release archives"),
    ]:
        command = commands.add_parser(name, help=help_text)
        command.add_argument("--dist", type=Path, required=True, help="directory with release archives")
        command.set_defaults(run=run)

    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
