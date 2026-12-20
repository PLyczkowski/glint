"""Prepare isolated temporary showcase folders, Creative Commons photos, and app configs under .tmp/showcase/."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / ".tmp" / "showcase"
DEMO = BASE / "demo"
MEDIA = DEMO / "Media"
GALLERY = MEDIA / "Gallery"
ARCH = MEDIA / "Architecture"
PROJECT = DEMO / "Projects" / "Slate"
APP_ID = "com.shado.shadui-ripgrep"

HEADERS = {
    "User-Agent": "SlateFilesShowcase/1.0 (https://github.com/PLyczkowski/slate-files)"
}

# Curated Wikimedia Commons Featured Pictures (CC BY-SA 3.0/4.0 and CC BY 2.0).
GALLERY_PHOTOS: list[tuple[str, str]] = [
    ("File:01 Calanche Piana.jpg", "Calanche_de_Piana.jpg"),
    ("File:01 Gorges du Tarn Roc des Hourtous.jpg", "Gorges_du_Tarn.jpg"),
    ("File:1 lake louise pano 2019.jpg", "Lake_Louise.jpg"),
    ("File:1 zhangjiajie huangshizhai wulingyuan panorama 2012 (cropped).jpg", "Zhangjiajie_Peaks.jpg"),
    ("File:20090719 Crkva Gospa od Zdravlja Kotor Bay Montenegro.jpg", "Kotor_Bay.jpg"),
    ("File:205kei train in JR Nikko line 02.JPG", "Nikko_Mountains.jpg"),
    ("File:21-224-5054 NNP Synevyr RB 18.jpg", "Synevyr_Autumn.jpg"),
    ("File:80 - Machu Picchu - Juin 2009 - edit.jpg", "Machu_Picchu.jpg"),
    (
        "File:A small loch in the saddle between Beinn an Dothaidh and Beinn Dorain, Scotland 01.jpg",
        "Highland_Loch.jpg",
    ),
    ("File:Aerial image of Alicudi (view from the south).jpg", "Alicudi_Island.jpg"),
    ("File:Aerial image of Stromboli (view from the northeast).jpg", "Stromboli_Volcano.jpg"),
    (
        "File:Afternoon at Tennfjorden, Raftsundet, Hinn\u00f8ya, Norway, 2015 September (02).jpg",
        "Tennfjorden.jpg",
    ),
    ("File:Almsee Nordbucht-4224.jpg", "Almsee_Lake.jpg"),
    ("File:Ansberg Blickrichtung S\u00fcden 120324.jpg", "Ansberg_Ridge.jpg"),
    ("File:2018 01 (Blue) - Chaouen.jpg", "Chefchaouen_Steps.jpg"),
    ("File:Arabs Baths of Alhama de Granada in Andalusia, Spain.jpg", "Alhama_Baths.jpg"),
]

# Extra architecture photos so the Architecture tab is populated too.
ARCH_PHOTOS: list[tuple[str, str]] = [
    ("File:2014 Scar House Reservoir Dam.jpg", "Scar_House_Dam.jpg"),
    ("File:2018 01 (Blue) - Chaouen.jpg", "Chefchaouen_Steps.jpg"),
    ("File:Antwerp Central Station full size.jpg", "Antwerp_Central.jpg"),
    ("File:Arabs Baths of Alhama de Granada in Andalusia, Spain.jpg", "Alhama_Baths.jpg"),
    ("File:Atomium sphere (DSCF1211).jpg", "Atomium_Sphere.jpg"),
]

WINDOW_JSON = {
    "left": 100,
    "top": 60,
    "right": 1676,  # 1576 px outer -> 1560 px clean client area after 8 px DWM border crop
    "bottom": 968,  # 908 px outer -> 900 px clean client area
    "maximized": False,
}


def fetch_thumb_urls(titles: list[str]) -> dict[str, str]:
    """Query Wikimedia Commons for 640 px thumbnail URLs keyed by exact File: title."""
    unique = list(dict.fromkeys(titles))
    params = urllib.parse.urlencode(
        {
            "action": "query",
            "format": "json",
            "titles": "|".join(unique),
            "prop": "imageinfo",
            "iiprop": "url|size",
            "iiurlwidth": "640",
        }
    )
    req = urllib.request.Request(f"https://commons.wikimedia.org/w/api.php?{params}", headers=HEADERS)
    with urllib.request.urlopen(req, timeout=30) as resp:
        data = json.loads(resp.read().decode("utf-8"))

    result: dict[str, str] = {}
    for page in data.get("query", {}).get("pages", {}).values():
        title = page.get("title")
        infos = page.get("imageinfo") or []
        if title and infos:
            url = infos[0].get("thumburl") or infos[0].get("url")
            if url:
                result[title] = url
    return result


def download_photo_set(items: list[tuple[str, str]], dest_dir: Path, urls: dict[str, str], refetch: bool) -> None:
    dest_dir.mkdir(parents=True, exist_ok=True)
    for title, filename in items:
        out = dest_dir / filename
        if not refetch and out.exists() and out.stat().st_size > 10_000:
            continue
        url = urls.get(title)
        if not url:
            raise RuntimeError(f"Wikimedia Commons did not return a download URL for {title!r}")
        print(f"Downloading {dest_dir.name}/{filename}...")
        req = urllib.request.Request(url, headers=HEADERS)
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = resp.read()
        if len(data) < 10_000:
            raise RuntimeError(f"Downloaded image looks too small ({len(data)} bytes): {title!r}")
        out.write_bytes(data)
        time.sleep(0.1)


def prepare_photos(refetch: bool) -> None:
    if refetch and MEDIA.exists():
        shutil.rmtree(MEDIA)
    all_items = GALLERY_PHOTOS + ARCH_PHOTOS
    missing = [
        title
        for title, filename in GALLERY_PHOTOS
        if refetch or not (GALLERY / filename).exists()
    ] + [
        title
        for title, filename in ARCH_PHOTOS
        if refetch or not (ARCH / filename).exists()
    ]
    urls = fetch_thumb_urls(missing) if missing else {}
    download_photo_set(GALLERY_PHOTOS, GALLERY, urls, refetch)
    download_photo_set(ARCH_PHOTOS, ARCH, urls, refetch)
    assert len(all_items) > 0


def prepare_demo_project() -> None:
    if PROJECT.exists():
        shutil.rmtree(PROJECT)
    now = time.time()
    day = 86400

    def write_file(rel: str, size_hint: int, days_ago: float) -> None:
        p = PROJECT / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b" " * size_hint)
        ts = now - days_ago * day
        os.utime(p, (ts, ts))

    folder_specs = [
        ("assets", [("icon.svg", 1800, 14), ("logo.svg", 950, 14), ("banner.png", 185000, 5), ("fonts/inter.woff2", 98000, 32)]),
        (
            "crates",
            [
                ("app/src/main.rs", 4200, 1.2),
                ("app/Cargo.toml", 1100, 8),
                ("core/src/lib.rs", 6800, 0.5),
                ("core/src/fs.rs", 12400, 2.3),
                ("core/src/search.rs", 9500, 3.1),
                ("core/src/archive.rs", 18200, 6.4),
                ("index/src/mft.rs", 15600, 4.0),
                ("index/src/journal.rs", 11200, 4.5),
                ("ui/src/workspace.rs", 14800, 0.2),
                ("ui/src/tabs.rs", 8900, 1.0),
                ("ui/src/theme.rs", 5400, 7.2),
                ("ui/src/preview.rs", 19300, 0.4),
                ("views/src/list.rs", 22100, 1.8),
                ("views/src/grid.rs", 16700, 2.0),
            ],
        ),
        (
            "docs",
            [
                ("architecture.md", 6200, 5.1),
                ("features.md", 8400, 1.4),
                ("keyboard-shortcuts.md", 4100, 9.0),
                ("theming.md", 3800, 3.5),
                ("instant-search.md", 5600, 12.0),
            ],
        ),
        ("locales", [("en.po", 48000, 2.1), ("de.po", 51200, 6.0), ("es.po", 49500, 6.2), ("zh-CN.po", 44100, 8.4)]),
        ("screenshots", [("overview.png", 420000, 2.0), ("dual-pane.png", 380000, 4.2), ("quick-look.png", 510000, 3.7)]),
        ("scripts", [("build.ps1", 3200, 2.5), ("check-imports.mjs", 4700, 11.0), ("package.mjs", 6400, 15.0), ("fetch-tools.mjs", 3900, 18.0)]),
        ("tests", [("navigation.rs", 9400, 1.1), ("tabs.rs", 7800, 2.2), ("search.rs", 11200, 5.0), ("preview.rs", 8600, 0.6)]),
    ]
    for folder, specs in folder_specs:
        for rel, sz, age in specs:
            write_file(f"{folder}/{rel}", sz, age)

    for name, sz, age in [
        ("Cargo.lock", 198000, 3.0),
        ("Cargo.toml", 6200, 3.0),
        ("CONTRIBUTING.md", 4800, 10.0),
        ("LICENSE", 1100, 42.0),
        ("package.json", 900, 16.0),
        ("README.md", 7400, 0.3),
        ("rustfmt.toml", 420, 40.0),
        ("SECURITY.md", 3600, 28.0),
        ("CHANGELOG.md", 14200, 1.0),
        ("theme.default.json", 2400, 4.4),
        ("build.rs", 1800, 19.0),
        ("deny.toml", 1500, 25.0),
    ]:
        write_file(name, sz, age)

    for folder, days in [
        ("assets", 5),
        ("crates", 0.2),
        ("docs", 1.4),
        ("locales", 2.1),
        ("screenshots", 2.0),
        ("scripts", 2.5),
        ("tests", 0.6),
    ]:
        ts = now - days * day
        os.utime(PROJECT / folder, (ts, ts))


def make_state(theme: str) -> dict:
    left_paths = [str(MEDIA), str(GALLERY), str(ARCH)]
    right_paths = [str(PROJECT), str(PROJECT / "crates"), str(PROJECT / "docs"), str(PROJECT / "scripts")]
    return {
        "state": {
            "query": "",
            "path": "",
            "history": [],
            "options": {
                "caseSensitive": False,
                "wholeWord": False,
                "regex": False,
                "documents": False,
                "ocr": False,
            },
            "settings": {
                "theme": theme,
                "backdrop": "solid",
                "accent": "glint",
                "fontSize": "medium",
                "showLineNumbers": True,
                "maxResults": 10000,
                "editorPath": "",
                "startFolder": "home",
                "restoreTabs": True,
                "showHidden": False,
                "foldersFirst": True,
                "groupBy": "none",
                "showPreviewPane": False,
                "folderTree": True,
                "treeFollows": False,
                "perFolderViews": True,
                "listColumns": ["type", "modified", "size", "files"],
                "galleryFolders": [],
                "copyQueue": True,
                "verifyCopies": True,
                "listThumbnails": True,
                "tileSize": "large",
                "confirmDelete": False,
                "quickShortcut": "",
                "sort": {"key": "name", "desc": False},
                "columns": {"type": 112.0, "date": 152.0, "size": 84.0, "files": 64.0},
                "dualSplit": 0.50,
                "showReadme": False,
                "readmeOpen": False,
                "autoUpdate": False,
                "haptics": True,
                "colorLabels": False,
                "showFolderHeader": False,
                "folderPeek": False,
                "folderAnimations": False,
                "horizontalTabs": True,
                "windowsTabIcons": True,
                "rowSpacing": "tight",
                "showSidebar": False,
                "hidePatterns": ["desktop.ini", "thumbs.db", "ehthumbs_vista.db", "*.import", ".*"],
            },
            "mode": "files",
            "pinned": [],
            "savedSearches": [],
            "remotes": [],
            "lastFolder": str(PROJECT),
            "session": {
                "dual": True,
                "activePane": 1,
                "panes": [
                    {
                        "paths": left_paths,
                        "active": 1,
                        "views": ["grid", "grid", "grid"],
                        "pinned": [True, False, False],
                    },
                    {
                        "paths": right_paths,
                        "active": 0,
                        "views": ["list", "list", "list", "list"],
                        "pinned": [True, False, False, False],
                    },
                ],
            },
            "visits": {},
            "notices": {
                "offer-instant-search": "1",
                "whats-new": "0.23.0",
            },
            "folderViews": {
                str(MEDIA).lower(): {"sort": {"key": "name", "desc": False}, "view": "grid", "at": 1797774000000},
                str(GALLERY).lower(): {"sort": {"key": "name", "desc": False}, "view": "grid", "at": 1797774000000},
                str(ARCH).lower(): {"sort": {"key": "name", "desc": False}, "view": "grid", "at": 1797774000000},
                str(PROJECT).lower(): {
                    "columns": ["type", "modified", "size", "files"],
                    "sort": {"key": "name", "desc": False},
                    "view": "list",
                    "at": 1797774000000,
                },
            },
        },
        "version": 0,
    }


def write_configs() -> None:
    for theme in ("dark", "light"):
        roaming = BASE / theme / "roaming" / APP_ID
        local = BASE / theme / "local" / APP_ID
        roaming.mkdir(parents=True, exist_ok=True)
        local.mkdir(parents=True, exist_ok=True)
        (roaming / "state.json").write_text(json.dumps(make_state(theme), indent=2), encoding="utf-8")
        (local / "window.json").write_text(json.dumps(WINDOW_JSON), encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--refetch", action="store_true", help="Re-download curated Wikimedia Commons photos.")
    args = parser.parse_args()

    prepare_photos(args.refetch)
    prepare_demo_project()
    write_configs()
    print(f"Showcase assets and isolated configs ready in {BASE}")


if __name__ == "__main__":
    main()
